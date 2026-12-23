//! Pure domain value objects of the chat module. Every raw input is validated once on entry.

use std::fmt;

use uuid::Uuid;

use crate::ChatError;

const MAX_NICKNAME_CHARS: usize = 32;

/// Canonical lowercase UUID string identifying a room or DM.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RoomId(String);

impl RoomId {
    pub fn parse(raw: &str) -> Result<Self, ChatError> {
        let parsed =
            Uuid::parse_str(raw).map_err(|_| ChatError::BadInput("room id is not a uuid".into()))?;
        Ok(Self(parsed.to_string()))
    }

    /// Reconstructs a room id from trusted storage.
    pub fn from_stored(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RoomId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Canonical lowercase UUID string identifying a chat message.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MessageId(String);

impl MessageId {
    pub fn parse(raw: &str) -> Result<Self, ChatError> {
        let parsed = Uuid::parse_str(raw)
            .map_err(|_| ChatError::BadInput("message id is not a uuid".into()))?;
        Ok(Self(parsed.to_string()))
    }

    pub fn from_stored(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MessageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// History page cursor: either starts at the newest message or strictly before one message id.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cursor {
    before: Option<MessageId>,
}

impl Cursor {
    pub fn from_newest() -> Self {
        Self { before: None }
    }

    pub fn parse(raw: &str) -> Result<Self, ChatError> {
        if raw.trim().is_empty() {
            return Ok(Self::from_newest());
        }
        Ok(Self {
            before: Some(MessageId::parse(raw)?),
        })
    }

    pub fn before(&self) -> Option<&MessageId> {
        self.before.as_ref()
    }
}

/// Trimmed non-empty title of an open room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title(String);

impl Title {
    pub fn parse(raw: &str) -> Result<Self, ChatError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ChatError::BadInput("empty title".into()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn from_stored(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Trimmed non-empty body of a chat message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body(String);

impl Body {
    pub fn parse(raw: &str) -> Result<Self, ChatError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ChatError::BadInput("empty body".into()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn from_stored(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Validated chat nickname (1..=32 allowed Unicode characters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nickname(String);

impl Nickname {
    pub fn parse(raw: &str) -> Result<Self, ChatError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ChatError::BadInput("empty nickname".into()));
        }
        if trimmed.chars().count() > MAX_NICKNAME_CHARS {
            return Err(ChatError::BadInput(format!(
                "nickname is longer than {MAX_NICKNAME_CHARS} characters"
            )));
        }
        if !trimmed.chars().all(allowed_nickname_char) {
            return Err(ChatError::BadInput(
                "nickname has a forbidden character".into(),
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn from_stored(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn allowed_nickname_char(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric() || matches!(c, ' ' | '_' | '-' | '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickname_validation_matches_go_rules() {
        assert_eq!(Nickname::parse("  Алиса_1-2.3 ").unwrap().as_str(), "Алиса_1-2.3");
        assert!(matches!(Nickname::parse("   "), Err(ChatError::BadInput(_))));
        assert!(matches!(
            Nickname::parse(&"а".repeat(33)),
            Err(ChatError::BadInput(_))
        ));
        assert!(Nickname::parse(&"а".repeat(32)).is_ok());
        assert!(matches!(
            Nickname::parse("bad@nick"),
            Err(ChatError::BadInput(_))
        ));
    }

    #[test]
    fn parses_canonical_uuid_and_cursor() {
        let upper = "550E8400-E29B-41D4-A716-446655440000";
        assert_eq!(
            RoomId::parse(upper).unwrap().as_str(),
            "550e8400-e29b-41d4-a716-446655440000"
        );
        assert!(Cursor::parse("  ").unwrap().before().is_none());
        assert!(Cursor::parse(upper).unwrap().before().is_some());
        assert!(matches!(Cursor::parse("not-a-uuid"), Err(ChatError::BadInput(_))));
    }
}
