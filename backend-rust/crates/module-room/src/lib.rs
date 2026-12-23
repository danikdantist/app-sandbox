//! Pure domain module that authorizes demo room topics and publishes notices into them.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, FixedOffset, Local};
use platform_session::SessionId;

/// Private demo room topic.
pub const DEMO_TOPIC: &str = "private:sandbox:demo:room";

/// Presence demo room topic.
pub const PRESENCE_TOPIC: &str = "presence:sandbox:demo:room";

/// Public demo lobby topic (no ticket required).
pub const PUBLIC_LOBBY: &str = "public:sandbox:demo:lobby";

/// Event name browsers listen for on demo topics.
pub const EVENT_NAME: &str = "room";

pub type ClockFn = Arc<dyn Fn() -> DateTime<FixedOffset> + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum RoomError {
    #[error("topic is not allowed")]
    ForbiddenTopic,
    #[error("bad input: {0}")]
    BadInput(String),
    #[error("room backend failed: {0}")]
    Unavailable(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Demo topic owned by this module. Only [`DemoTopic::parse`] constructs one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoTopic(&'static str);

impl DemoTopic {
    pub fn parse(raw: &str) -> Result<Self, RoomError> {
        // Guard that our constants stay aligned with platform_topics::NAMESPACE.
        debug_assert!(DEMO_TOPIC.starts_with(&platform_topics::prefix("private")));
        match raw {
            DEMO_TOPIC => Ok(Self(DEMO_TOPIC)),
            PRESENCE_TOPIC => Ok(Self(PRESENCE_TOPIC)),
            _ => Err(RoomError::ForbiddenTopic),
        }
    }

    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

/// Signed topic ticket returned to the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedTicket {
    pub ticket: Vec<u8>,
    pub exp_unix: i64,
}

/// Short message published into a demo topic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub sent_at: DateTime<FixedOffset>,
}

/// Port signing ws-common topic tickets.
pub trait TicketIssuer: Send + Sync + 'static {
    fn issue(&self, session_id: &SessionId, topic: &str) -> Result<IssuedTicket, RoomError>;
}

/// Port delivering a notice to one topic.
#[async_trait]
pub trait Publisher: Send + Sync + 'static {
    async fn publish_notice(&self, topic: &str, notice: Notice) -> Result<bool, RoomError>;
}

pub struct RoomModule {
    issuer: Arc<dyn TicketIssuer>,
    publisher: Arc<dyn Publisher>,
    now: ClockFn,
}

impl RoomModule {
    pub fn new(
        issuer: Arc<dyn TicketIssuer>,
        publisher: Arc<dyn Publisher>,
        now: Option<ClockFn>,
    ) -> Self {
        let now = now.unwrap_or_else(|| Arc::new(|| Local::now().fixed_offset()));
        Self {
            issuer,
            publisher,
            now,
        }
    }

    /// Validates the topic and session id once and issues a signed ticket.
    pub fn authorize_topic(
        &self,
        raw_topic: &str,
        raw_session: &str,
    ) -> Result<IssuedTicket, RoomError> {
        let topic = DemoTopic::parse(raw_topic)?;
        let sid = SessionId::parse(raw_session).map_err(|e| RoomError::BadInput(e.to_string()))?;
        self.issuer.issue(&sid, topic.as_str())
    }

    pub async fn publish_demo(&self) -> Result<bool, RoomError> {
        self.publish(DEMO_TOPIC).await
    }

    pub async fn publish_lobby(&self) -> Result<bool, RoomError> {
        self.publish(PUBLIC_LOBBY).await
    }

    async fn publish(&self, topic: &str) -> Result<bool, RoomError> {
        let at = (self.now)();
        let text = format!("Сообщение в комнату ({})", at.format("%H:%M:%S"));
        self.publisher
            .publish_notice(topic, Notice { text, sent_at: at })
            .await
    }
}
