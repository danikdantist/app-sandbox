//! Postgres implementation of [`module_chat::ChatStore`] over the shared `sandbox` database.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use dim_auth::UserId;
use module_chat::{
    Body, ChatError, ChatStore, Cursor, Members, Message, MessageId, Nickname, Room, RoomId,
    RoomKind, Title,
};
use sqlx::{PgPool, Row};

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

        let mut members = Vec::with_capacity(rows.len());
        for row in rows {
            let raw: String = row.get("user_id");
            members.push(parse_stored_user(&raw)?);
        }
        Ok(Members::new(members))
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

        rows.into_iter()
            .map(|row| decode_room(&row, Members::default()))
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

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let raw_members: Vec<String> = row.get("members");
            let mut members = Vec::with_capacity(raw_members.len());
            for m in raw_members {
                members.push(parse_stored_user(&m)?);
            }
            out.push(decode_room(&row, Members::new(members))?);
        }
        Ok(out)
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
        let limit = if limit == 0 { 50i64 } else { limit as i64 };
        let rows = if let Some(before_id) = before.before() {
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
            .fetch_all(&self.pool)
            .await
            .map_err(store_err)?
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
            .fetch_all(&self.pool)
            .await
            .map_err(store_err)?
        };

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id: String = row.get("id");
            let room: String = row.get("room_id");
            let author: String = row.get("author_id");
            let body: String = row.get("body");
            let created_at: DateTime<Utc> = row.get("created_at");
            out.push(Message::new(
                MessageId::from_stored(id),
                RoomId::from_stored(room),
                parse_stored_user(&author)?,
                Body::from_stored(body),
                created_at,
            ));
        }
        out.reverse();
        Ok(out)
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
            out.insert(parse_stored_user(&uid)?, Nickname::from_stored(nick));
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

fn decode_room(row: &sqlx::postgres::PgRow, members: Members) -> Result<Room, ChatError> {
    let id: String = row.get("id");
    let kind_raw: String = row.get("kind");
    let title_raw: String = row.get("title");
    let pair_key_raw: String = row.get("pair_key");
    let created_by: String = row.get("created_by");
    let created_at: DateTime<Utc> = row.get("created_at");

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
        parse_stored_user(&created_by)?,
        created_at,
        members,
    ))
}

fn parse_stored_user(raw: &str) -> Result<UserId, ChatError> {
    UserId::parse(raw).map_err(|e| ChatError::Store(Box::new(e)))
}

fn store_err(err: sqlx::Error) -> ChatError {
    ChatError::Store(Box::new(err))
}
