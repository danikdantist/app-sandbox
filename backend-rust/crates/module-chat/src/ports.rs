//! Explicit ports (traits) and domain error types of the chat module.

use std::collections::HashMap;
use std::error::Error as StdError;

use async_trait::async_trait;
use dim_auth::UserId;
use platform_session::SessionId;

use crate::message::{DmNotice, Message};
use crate::room::Room;
use crate::values::{Cursor, Nickname, RoomId};

pub type BoxError = Box<dyn StdError + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("topic is not allowed")]
    ForbiddenTopic,
    #[error("not found")]
    NotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("bad input: {0}")]
    BadInput(String),
    #[error("nickname required")]
    NicknameRequired,
    #[error("chat store failure: {0}")]
    Store(#[source] BoxError),
    #[error("chat dependency failure: {0}")]
    External(#[source] BoxError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedTicket {
    pub ticket: Vec<u8>,
    pub exp_unix: i64,
}

/// Persistence port for chat rooms, DMs, messages, and nicknames.
#[async_trait]
pub trait ChatStore: Send + Sync + 'static {
    async fn list_rooms(&self) -> Result<Vec<Room>, ChatError>;
    async fn create_room(&self, room: &Room) -> Result<(), ChatError>;
    async fn list_dms(&self, user_id: &UserId) -> Result<Vec<Room>, ChatError>;
    async fn find_dm_by_pair(&self, pair_key: &str) -> Result<Room, ChatError>;
    async fn create_dm(&self, room: &Room) -> Result<(), ChatError>;
    async fn get_room(&self, id: &RoomId) -> Result<Room, ChatError>;
    async fn insert_message(&self, msg: &Message) -> Result<(), ChatError>;
    async fn list_messages(
        &self,
        room_id: &RoomId,
        before: &Cursor,
        limit: usize,
    ) -> Result<Vec<Message>, ChatError>;
    async fn nicknames(&self, user_ids: &[UserId]) -> Result<HashMap<UserId, Nickname>, ChatError>;
    async fn set_nickname(&self, user_id: &UserId, nickname: &Nickname) -> Result<(), ChatError>;
}

/// Port signing ws-common topic tickets.
pub trait TicketIssuer: Send + Sync + 'static {
    fn issue(&self, session_id: &SessionId, topic: &str) -> Result<IssuedTicket, ChatError>;
}

/// Port publishing a newly stored message to its room topic.
#[async_trait]
pub trait LinePublisher: Send + Sync + 'static {
    async fn publish_line(&self, room: &Room, msg: &Message) -> Result<bool, BoxError>;
}

/// Optional port sending DM toast notifications to other participants.
#[async_trait]
pub trait DmNotifier: Send + Sync + 'static {
    async fn notify_dm(&self, user_id: &UserId, notice: DmNotice) -> Result<bool, BoxError>;
}
