//! Postgres implementation of [`module_chat::ChatStore`] over the shared `sandbox` database.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use dim_auth::{IdError, UserId};
use module_chat::{
    Body, ChatError, ChatStore, Cursor, Members, Message, MessageId, Nickname, Room, RoomId,
    RoomKind, Title,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

/// How many rows are read at a time once damaged messages have left a page short. A small page would otherwise take one
/// query for each of them.
const DAMAGED_BLOCK: usize = 100;

/// Production [`ChatStore`] backed by PostgreSQL (`chat_rooms`, `chat_dm_members`,
/// `chat_messages`, `chat_nicknames`).
#[derive(Clone)]
pub struct PostgresChatStore {
    pool: PgPool,
}

impl PostgresChatStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn dm_members(&self, room_id: &RoomId) -> Result<Members, ChatError> {
        let rows = sqlx::query(
            "SELECT user_id FROM chat_dm_members WHERE room_id = $1::uuid ORDER BY user_id",
        )
        .bind(room_id.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(store_err)?;

        parse_members(room_id.as_str(), rows.iter().map(|row| row.get("user_id")))
    }

    /// Reads up to `limit` message rows, newest first, that are older than the cursor.
    async fn messages_before(
        &self,
        room_id: &RoomId,
        before: &Cursor,
        limit: usize,
    ) -> Result<Vec<PgRow>, ChatError> {
        let limit = limit as i64;
        let query = if let Some(before_id) = before.before() {
            sqlx::query(
                "SELECT m.id::text, m.room_id::text, m.author_id, m.body, m.created_at
                 FROM chat_messages m
                 INNER JOIN chat_messages b ON b.id = $2::uuid AND b.room_id = $1::uuid
                 WHERE m.room_id = $1::uuid
                   AND (m.created_at, m.id) < (b.created_at, b.id)
                 ORDER BY m.created_at DESC, m.id DESC
                 LIMIT $3",
            )
            .bind(room_id.as_str())
            .bind(before_id.as_str())
            .bind(limit)
        } else {
            sqlx::query(
                "SELECT id::text, room_id::text, author_id, body, created_at
                 FROM chat_messages
                 WHERE room_id = $1::uuid
                 ORDER BY created_at DESC, id DESC
                 LIMIT $2",
            )
            .bind(room_id.as_str())
            .bind(limit)
        };
        query.fetch_all(&self.pool).await.map_err(store_err)
    }
}

#[async_trait]
impl ChatStore for PostgresChatStore {
    async fn list_rooms(&self) -> Result<Vec<Room>, ChatError> {
        let rows = sqlx::query(
            "SELECT id::text, kind, coalesce(title, '') AS title, coalesce(pair_key, '') AS pair_key,
                    created_by, created_at
             FROM chat_rooms
             WHERE kind = 'room'
             ORDER BY created_at ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(store_err)?;

        let mut damaged = DamagedRows::default();
        rows.iter()
            .filter_map(|row| damaged.skip(decode_room(row, Members::default())).transpose())
            .collect()
    }

    async fn create_room(&self, room: &Room) -> Result<(), ChatError> {
        sqlx::query(
            "INSERT INTO chat_rooms (id, kind, title, pair_key, created_by, created_at)
             VALUES ($1::uuid, 'room', $2, NULL, $3, $4)",
        )
        .bind(room.id().as_str())
        .bind(room.title().map(Title::as_str).unwrap_or_default())
        .bind(room.created_by().as_str())
        .bind(room.created_at())
        .execute(&self.pool)
        .await
        .map_err(store_err)?;
        Ok(())
    }

    async fn list_dms(&self, user_id: &UserId) -> Result<Vec<Room>, ChatError> {
        let rows = sqlx::query(
            "SELECT r.id::text, r.kind, coalesce(r.title, '') AS title,
                    coalesce(r.pair_key, '') AS pair_key, r.created_by, r.created_at,
                    array_agg(m.user_id ORDER BY m.user_id) AS members
             FROM chat_rooms r
             INNER JOIN chat_dm_members mine ON mine.room_id = r.id AND mine.user_id = $1
             INNER JOIN chat_dm_members m ON m.room_id = r.id
             WHERE r.kind = 'dm'
             GROUP BY r.id
             ORDER BY r.created_at ASC",
        )
        .bind(user_id.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(store_err)?;

        let mut damaged = DamagedRows::default();
        rows.iter()
            .filter_map(|row| {
                let room = parse_members(row.get("id"), row.get::<Vec<String>, _>("members"))
                    .and_then(|members| decode_room(row, members));
                damaged.skip(room).transpose()
            })
            .collect()
    }

    async fn find_dm_by_pair(&self, pair_key: &str) -> Result<Room, ChatError> {
        let row = sqlx::query(
            "SELECT id::text, kind, coalesce(title, '') AS title, coalesce(pair_key, '') AS pair_key,
                    created_by, created_at
             FROM chat_rooms
             WHERE kind = 'dm' AND pair_key = $1",
        )
        .bind(pair_key)
        .fetch_optional(&self.pool)
        .await
        .map_err(store_err)?;

        let Some(row) = row else {
            return Err(ChatError::NotFound);
        };
        let room = decode_room(&row, Members::default())?;
        let members = self.dm_members(room.id()).await?;
        Ok(room.with_members(members))
    }

    async fn create_dm(&self, room: &Room) -> Result<(), ChatError> {
        let mut tx = self.pool.begin().await.map_err(store_err)?;
        sqlx::query(
            "INSERT INTO chat_rooms (id, kind, title, pair_key, created_by, created_at)
             VALUES ($1::uuid, 'dm', NULL, $2, $3, $4)",
        )
        .bind(room.id().as_str())
        .bind(room.pair_key().unwrap_or_default())
        .bind(room.created_by().as_str())
        .bind(room.created_at())
        .execute(&mut *tx)
        .await
        .map_err(store_err)?;

        for uid in room.members().as_slice() {
            sqlx::query("INSERT INTO chat_dm_members (room_id, user_id) VALUES ($1::uuid, $2)")
                .bind(room.id().as_str())
                .bind(uid.as_str())
                .execute(&mut *tx)
                .await
                .map_err(store_err)?;
        }
        tx.commit().await.map_err(store_err)?;
        Ok(())
    }

    async fn get_room(&self, id: &RoomId) -> Result<Room, ChatError> {
        let row = sqlx::query(
            "SELECT id::text, kind, coalesce(title, '') AS title, coalesce(pair_key, '') AS pair_key,
                    created_by, created_at
             FROM chat_rooms
             WHERE id = $1::uuid",
        )
        .bind(id.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(store_err)?;

        let Some(row) = row else {
            return Err(ChatError::NotFound);
        };
        let room = decode_room(&row, Members::default())?;
        if room.is_dm() {
            let members = self.dm_members(room.id()).await?;
            return Ok(room.with_members(members));
        }
        Ok(room)
    }

    async fn insert_message(&self, msg: &Message) -> Result<(), ChatError> {
        sqlx::query(
            "INSERT INTO chat_messages (id, room_id, author_id, body, created_at)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5)",
        )
        .bind(msg.id().as_str())
        .bind(msg.room_id().as_str())
        .bind(msg.author_id().as_str())
        .bind(msg.body().as_str())
        .bind(msg.created_at())
        .execute(&self.pool)
        .await
        .map_err(store_err)?;
        Ok(())
    }

    async fn list_messages(
        &self,
        room_id: &RoomId,
        before: &Cursor,
        limit: usize,
    ) -> Result<Vec<Message>, ChatError> {
        let limit = if limit == 0 { 50 } else { limit };
        // Damaged messages do not count towards the page: a short or empty page would look like the end of the history.
        let mut newest_first = Vec::with_capacity(limit);
        let mut before = before.clone();
        let mut block = limit;
        let mut damaged = DamagedRows::default();
        loop {
            let rows = self.messages_before(room_id, &before, block).await?;
            for row in &rows {
                if newest_first.len() < limit {
                    newest_first.extend(damaged.skip(decode_message(row))?);
                }
            }
            match rows.last() {
                Some(oldest) if rows.len() == block && newest_first.len() < limit => {
                    before = Cursor::parse(oldest.get("id"))?;
                    block = limit.max(DAMAGED_BLOCK);
                }
                _ => break,
            }
        }
        newest_first.reverse();
        Ok(newest_first)
    }

    async fn nicknames(&self, user_ids: &[UserId]) -> Result<HashMap<UserId, Nickname>, ChatError> {
        if user_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let raw_ids: Vec<&str> = user_ids.iter().map(UserId::as_str).collect();
        let rows = sqlx::query(
            "SELECT user_id, nickname FROM chat_nicknames WHERE user_id = ANY($1)",
        )
        .bind(&raw_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(store_err)?;

        let mut out = HashMap::with_capacity(rows.len());
        for row in rows {
            let uid: String = row.get("user_id");
            let nick: String = row.get("nickname");
            out.insert(parse_stored_user(&uid).map_err(|e| ChatError::Store(e.into()))?, Nickname::from_stored(nick));
        }
        Ok(out)
    }

    async fn set_nickname(&self, user_id: &UserId, nickname: &Nickname) -> Result<(), ChatError> {
        sqlx::query(
            "INSERT INTO chat_nicknames (user_id, nickname, updated_at)
             VALUES ($1, $2, now())
             ON CONFLICT (user_id) DO UPDATE SET nickname = EXCLUDED.nickname, updated_at = EXCLUDED.updated_at",
        )
        .bind(user_id.as_str())
        .bind(nickname.as_str())
        .execute(&self.pool)
        .await
        .map_err(store_err)?;
        Ok(())
    }
}

fn decode_room(row: &PgRow, members: Members) -> Result<Room, ChatError> {
    let id: String = row.get("id");
    let kind_raw: String = row.get("kind");
    let title_raw: String = row.get("title");
    let pair_key_raw: String = row.get("pair_key");
    let created_by: String = row.get("created_by");
    let created_at: DateTime<Utc> = row.get("created_at");

    let created_by = parse_stored_user(&created_by)
        .map_err(|cause| DamagedRow::new("chat_rooms", &id, cause))?;
    let kind = RoomKind::parse_stored(&kind_raw)?;
    let title = if title_raw.is_empty() {
        None
    } else {
        Some(Title::from_stored(title_raw))
    };
    let pair_key = if pair_key_raw.is_empty() {
        None
    } else {
        Some(pair_key_raw)
    };
    Ok(Room::restore(
        RoomId::from_stored(id),
        kind,
        title,
        pair_key,
        created_by,
        created_at,
        members,
    ))
}

fn decode_message(row: &PgRow) -> Result<Message, ChatError> {
    let id: String = row.get("id");
    let author = parse_stored_user(row.get("author_id"))
        .map_err(|cause| DamagedRow::new("chat_messages", &id, cause))?;
    Ok(Message::new(
        MessageId::from_stored(id),
        RoomId::from_stored(row.get::<String, _>("room_id")),
        author,
        Body::from_stored(row.get::<String, _>("body")),
        row.get("created_at"),
    ))
}

/// One damaged member makes the whole DM damaged: without knowing both sides nobody may read it.
fn parse_members(
    room_id: &str,
    raw: impl IntoIterator<Item = String>,
) -> Result<Members, ChatError> {
    raw.into_iter()
        .map(|stored| parse_stored_user(&stored))
        .collect::<Result<Vec<_>, _>>()
        .map(Members::new)
        .map_err(|cause| DamagedRow::new("chat_dm_members", room_id, cause).into())
}

/// A stored row whose user id is not valid. A list leaves the row out, so it does not take the other rows with it.
/// A read of that one row fails.
#[derive(Debug, thiserror::Error)]
#[error("damaged row {row} in {table}: {cause}")]
struct DamagedRow {
    table: &'static str,
    row: String,
    /// Names the problem, never the stored value.
    cause: StoredUserError,
}

impl DamagedRow {
    fn new(table: &'static str, row: &str, cause: StoredUserError) -> Self {
        Self { table, row: row.to_owned(), cause }
    }
}

impl From<DamagedRow> for ChatError {
    fn from(damaged: DamagedRow) -> Self {
        ChatError::Store(Box::new(damaged))
    }
}

/// The damaged rows that one call leaves out. One warning about all of them is logged when the call ends.
#[derive(Default)]
struct DamagedRows {
    count: usize,
    /// The first few, described without the stored values.
    some: Vec<String>,
}

impl DamagedRows {
    /// Turns a damaged row into `None` and remembers it. Other failures stay failures.
    fn skip<T>(&mut self, decoded: Result<T, ChatError>) -> Result<Option<T>, ChatError> {
        match decoded {
            Ok(value) => Ok(Some(value)),
            Err(ChatError::Store(error)) if error.is::<DamagedRow>() => {
                self.count += 1;
                if self.some.len() < 5 {
                    self.some.push(error.to_string());
                }
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}

impl Drop for DamagedRows {
    fn drop(&mut self) {
        if self.count > 0 {
            tracing::warn!(count = self.count, some = ?self.some, "damaged rows left out");
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum StoredUserError {
    #[error(transparent)]
    Invalid(#[from] IdError),
    #[error("user id has surrounding spaces")]
    Padded,
}

/// Reads a user id from the database. Only the exact form that was written is valid: `" alice "` is not alice, and
/// must not give alice access.
fn parse_stored_user(stored: &str) -> Result<UserId, StoredUserError> {
    let id = UserId::parse(stored)?;
    if id.as_str() != stored {
        return Err(StoredUserError::Padded);
    }
    Ok(id)
}

fn store_err(err: sqlx::Error) -> ChatError {
    ChatError::Store(Box::new(err))
}
