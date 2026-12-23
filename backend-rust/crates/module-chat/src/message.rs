//! Stored chat message and one-off DM notification notice.

use chrono::{DateTime, Utc};
use dim_auth::UserId;

use crate::values::{Body, MessageId, Nickname, RoomId};

/// One stored chat message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    id: MessageId,
    room_id: RoomId,
    author_id: UserId,
    body: Body,
    created_at: DateTime<Utc>,
}

impl Message {
    pub fn new(
        id: MessageId,
        room_id: RoomId,
        author_id: UserId,
        body: Body,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            room_id,
            author_id,
            body,
            created_at,
        }
    }

    pub fn id(&self) -> &MessageId {
        &self.id
    }

    pub fn room_id(&self) -> &RoomId {
        &self.room_id
    }

    pub fn author_id(&self) -> &UserId {
        &self.author_id
    }

    pub fn body(&self) -> &Body {
        &self.body
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    /// Cuts the body to at most `max_chars` Unicode scalar values, appending `…` when truncated.
    pub fn preview(&self, max_chars: usize) -> String {
        let mut chars = self.body.as_str().chars();
        let head: String = chars.by_ref().take(max_chars).collect();
        if chars.next().is_some() {
            format!("{head}…")
        } else {
            head
        }
    }
}

/// One-off notification pushed to the recipient of a new DM line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmNotice {
    pub room_id: RoomId,
    pub from_user_id: UserId,
    pub display_name: Nickname,
    pub preview: String,
    pub sent_at: DateTime<Utc>,
}
