//! Topic naming and parsing for chat rooms and DMs.

use platform_topics::prefix;

use crate::room::{Room, RoomKind};
use crate::values::RoomId;
use crate::ChatError;

/// Event name browsers listen for on a conversation private topic.
pub const EVENT_NAME: &str = "message";

/// Event name pushed on a recipient's personal user channel for a new DM line.
pub const USER_EVENT_DM: &str = "chat_dm";

impl Room {
    pub fn private_topic(&self) -> String {
        self.topic("private")
    }

    pub fn presence_topic(&self) -> String {
        self.topic("presence")
    }

    fn topic(&self, class: &str) -> String {
        if self.is_dm() {
            format!("{}dm:{}", prefix(class), self.pair_key().unwrap_or_default())
        } else {
            format!("{}chat:{}", prefix(class), self.id())
        }
    }
}

/// Validated `ws-common` topic referencing a chat room or DM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTopic {
    raw: String,
    target: TopicTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopicTarget {
    Room(RoomId),
    DmPair(String),
}

impl ChatTopic {
    pub fn parse(raw: &str) -> Result<Self, ChatError> {
        for class in ["private", "presence"] {
            let chat_prefix = format!("{}chat:", prefix(class));
            if let Some(rest) = raw.strip_prefix(&chat_prefix) {
                let id = RoomId::parse(rest).map_err(|_| ChatError::ForbiddenTopic)?;
                return Ok(Self {
                    raw: raw.to_string(),
                    target: TopicTarget::Room(id),
                });
            }
            let dm_prefix = format!("{}dm:", prefix(class));
            if let Some(rest) = raw.strip_prefix(&dm_prefix) {
                if rest.is_empty() || rest.contains(':') {
                    return Err(ChatError::ForbiddenTopic);
                }
                return Ok(Self {
                    raw: raw.to_string(),
                    target: TopicTarget::DmPair(rest.to_string()),
                });
            }
        }
        Err(ChatError::ForbiddenTopic)
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn kind(&self) -> RoomKind {
        match &self.target {
            TopicTarget::Room(_) => RoomKind::Room,
            TopicTarget::DmPair(_) => RoomKind::Dm,
        }
    }

    pub fn target(&self) -> &TopicTarget {
        &self.target
    }
}
