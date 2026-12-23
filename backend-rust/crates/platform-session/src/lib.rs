//! Browser session identifier bound into ws-common topic tickets.

use std::fmt;

/// Returned when a request carries an empty or whitespace-only session id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("session id is required")]
pub struct SessionIdError;

/// Validated browser session identifier.
///
/// Only [`SessionId::parse`] constructs one, so a topic ticket is never bound to an empty string.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionId(String);

impl SessionId {
    /// Keeps the raw id as sent by the client, rejecting empty or whitespace-only values.
    pub fn parse(raw: impl Into<String>) -> Result<Self, SessionIdError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SessionIdError);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_preserves_valid_id() {
        let id = SessionId::parse("sess-123").expect("valid");
        assert_eq!(id.as_str(), "sess-123");
    }

    #[test]
    fn parse_rejects_empty_and_whitespace() {
        assert_eq!(SessionId::parse(""), Err(SessionIdError));
        assert_eq!(SessionId::parse("   \t\n "), Err(SessionIdError));
    }
}
