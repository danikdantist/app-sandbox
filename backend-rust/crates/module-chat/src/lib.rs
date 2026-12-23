//! Pure chat domain module: open rooms, 1:1 DMs, history, nicknames, and topic tickets.

pub mod memory_store;
pub mod message;
pub mod ports;
pub mod profile;
pub mod room;
pub mod topics;
pub mod values;

use std::collections::HashSet;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use dim_auth::UserId;
use platform_session::SessionId;
use uuid::Uuid;

pub use memory_store::MemoryChatStore;
pub use message::{DmNotice, Message};
pub use ports::{BoxError, ChatError, ChatStore, DmNotifier, IssuedTicket, LinePublisher, TicketIssuer};
pub use profile::Profile;
pub use room::{Members, Room, RoomKind};
pub use topics::{ChatTopic, TopicTarget, EVENT_NAME, USER_EVENT_DM};
pub use values::{Body, Cursor, MessageId, Nickname, RoomId, Title};

const MAX_PROFILE_LOOKUP: usize = 100;
const DM_PREVIEW_MAX_CHARS: usize = 120;

pub type ClockFn = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;
pub type IdGenFn = Arc<dyn Fn() -> String + Send + Sync>;

pub struct ChatModule {
    store: Arc<dyn ChatStore>,
    issuer: Arc<dyn TicketIssuer>,
    publisher: Arc<dyn LinePublisher>,
    notifier: Option<Arc<dyn DmNotifier>>,
    now: ClockFn,
    new_id: IdGenFn,
}

impl ChatModule {
    pub fn new(
        store: Arc<dyn ChatStore>,
        issuer: Arc<dyn TicketIssuer>,
        publisher: Arc<dyn LinePublisher>,
        notifier: Option<Arc<dyn DmNotifier>>,
        now: Option<ClockFn>,
        new_id: Option<IdGenFn>,
    ) -> Self {
        Self {
            store,
            issuer,
            publisher,
            notifier,
            now: now.unwrap_or_else(|| Arc::new(Utc::now)),
            new_id: new_id.unwrap_or_else(|| Arc::new(|| Uuid::new_v4().to_string())),
        }
    }

    pub async fn list_rooms(&self) -> Result<Vec<Room>, ChatError> {
        self.store.list_rooms().await
    }

    pub async fn create_room(
        &self,
        user_id: &UserId,
        raw_title: &str,
    ) -> Result<Room, ChatError> {
        let title = Title::parse(raw_title)?;
        let id = RoomId::parse(&(self.new_id)())?;
        let room = Room::new_room(id, title, user_id.clone(), (self.now)());
        self.store.create_room(&room).await?;
        Ok(room)
    }

    pub async fn list_dms(&self, user_id: &UserId) -> Result<Vec<Room>, ChatError> {
        self.store.list_dms(user_id).await
    }

    pub async fn open_dm(
        &self,
        user_id: &UserId,
        raw_other_user_id: &str,
    ) -> Result<Room, ChatError> {
        let other = UserId::parse(raw_other_user_id)
            .map_err(|_| ChatError::BadInput("other user".into()))?;
        let id = RoomId::parse(&(self.new_id)())?;
        let candidate = Room::new_dm(id, user_id.clone(), other, (self.now)())?;
        let pair_key = candidate.pair_key().expect("dm always has pair_key");

        match self.store.find_dm_by_pair(pair_key).await {
            Ok(existing) => return Ok(existing),
            Err(ChatError::NotFound) => {}
            Err(err) => return Err(err),
        }

        if let Err(create_err) = self.store.create_dm(&candidate).await {
            // Race: another tab or backend created the same pair concurrently.
            if let Ok(existing) = self.store.find_dm_by_pair(pair_key).await {
                return Ok(existing);
            }
            return Err(create_err);
        }
        Ok(candidate)
    }

    pub async fn authorize_topic(
        &self,
        user_id: &UserId,
        raw_topic: &str,
        raw_session: &str,
    ) -> Result<IssuedTicket, ChatError> {
        let topic = ChatTopic::parse(raw_topic)?;
        let sid = SessionId::parse(raw_session)
            .map_err(|e| ChatError::BadInput(e.to_string()))?;

        let room = match self.load_conversation(&topic).await {
            Ok(room) => room,
            Err(ChatError::NotFound) => return Err(ChatError::ForbiddenTopic),
            Err(err) => return Err(err),
        };

        if !room.admits(topic.kind()) || !room.open_to(user_id) {
            return Err(ChatError::ForbiddenTopic);
        }
        self.issuer.issue(&sid, topic.as_str())
    }

    async fn load_conversation(&self, topic: &ChatTopic) -> Result<Room, ChatError> {
        match topic.target() {
            TopicTarget::DmPair(pair_key) => self.store.find_dm_by_pair(pair_key).await,
            TopicTarget::Room(room_id) => self.store.get_room(room_id).await,
        }
    }

    pub async fn list_messages(
        &self,
        user_id: &UserId,
        raw_room_id: &str,
        raw_before_id: &str,
        limit: u32,
    ) -> Result<Vec<Message>, ChatError> {
        let room_id = RoomId::parse(raw_room_id)?;
        let before = Cursor::parse(raw_before_id)?;
        self.require_access(user_id, &room_id).await?;
        let limit = if limit == 0 || limit > 100 {
            50
        } else {
            limit as usize
        };
        self.store.list_messages(&room_id, &before, limit).await
    }

    pub async fn get_profile(&self, user_id: &UserId) -> Result<Profile, ChatError> {
        let nicknames = self.store.nicknames(std::slice::from_ref(user_id)).await?;
        Ok(Profile::new(
            user_id.clone(),
            nicknames.get(user_id).cloned(),
        ))
    }

    pub async fn profiles(&self, raw_user_ids: &[String]) -> Result<Vec<Profile>, ChatError> {
        let ids = distinct_user_ids(raw_user_ids);
        if ids.len() > MAX_PROFILE_LOOKUP {
            return Err(ChatError::BadInput(format!(
                "at most {MAX_PROFILE_LOOKUP} user ids"
            )));
        }
        let nicknames = self.store.nicknames(&ids).await?;
        let out = ids
            .into_iter()
            .map(|id| {
                let nick = nicknames.get(&id).cloned();
                Profile::new(id, nick)
            })
            .collect();
        Ok(out)
    }

    pub async fn set_nickname(
        &self,
        user_id: &UserId,
        raw_nickname: &str,
    ) -> Result<Profile, ChatError> {
        let nickname = Nickname::parse(raw_nickname)?;
        self.store.set_nickname(user_id, &nickname).await?;
        Ok(Profile::new(user_id.clone(), Some(nickname)))
    }

    /// Stores a line under the caller's nickname and publishes it on the room topic.
    ///
    /// If publishing fails after storage succeeds, returns `Ok((msg, false))` so clients do not
    /// retry and create duplicates.
    pub async fn send_message(
        &self,
        user_id: &UserId,
        raw_room_id: &str,
        raw_body: &str,
    ) -> Result<(Message, bool), ChatError> {
        let room_id = RoomId::parse(raw_room_id)?;
        let body = Body::parse(raw_body)?;
        let room = self.require_access(user_id, &room_id).await?;
        let profile = self.get_profile(user_id).await?;
        let Some(author_nick) = profile.nickname().cloned() else {
            return Err(ChatError::NicknameRequired);
        };

        let msg_id = MessageId::parse(&(self.new_id)())?;
        let msg = Message::new(msg_id, room.id().clone(), user_id.clone(), body, (self.now)());
        self.store.insert_message(&msg).await?;

        let delivered = match self.publisher.publish_line(&room, &msg).await {
            Ok(delivered) => delivered,
            Err(err) => {
                tracing::warn!(
                    room = %room.id(),
                    message = %msg.id(),
                    error = %err,
                    "chat publish failed after store"
                );
                return Ok((msg, false));
            }
        };

        if room.is_dm()
            && let Some(notifier) = &self.notifier
        {
            let notice = DmNotice {
                room_id: room.id().clone(),
                from_user_id: msg.author_id().clone(),
                display_name: author_nick,
                preview: msg.preview(DM_PREVIEW_MAX_CHARS),
                sent_at: msg.created_at(),
            };
            for member in room.recipients_except(msg.author_id()) {
                if let Err(err) = notifier.notify_dm(&member, notice.clone()).await {
                    tracing::warn!(
                        room = %room.id(),
                        message = %msg.id(),
                        error = %err,
                        "chat dm notice failed"
                    );
                }
            }
        }

        Ok((msg, delivered))
    }

    async fn require_access(&self, user_id: &UserId, room_id: &RoomId) -> Result<Room, ChatError> {
        let room = self.store.get_room(room_id).await?;
        if !room.open_to(user_id) {
            return Err(ChatError::Forbidden);
        }
        Ok(room)
    }
}

fn distinct_user_ids(raw: &[String]) -> Vec<UserId> {
    let mut seen = HashSet::with_capacity(raw.len());
    let mut out = Vec::with_capacity(raw.len());
    for s in raw {
        if let Ok(id) = UserId::parse(s)
            && seen.insert(id.clone())
        {
            out.push(id);
        }
    }
    out
}
