//! Pure domain module exercising `ws-common`: Echo, EchoMany, and the presence lab ticket.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, FixedOffset, Local};
use dim_auth::UserId;
use platform_session::SessionId;

/// Presence topic for everyone currently viewing `/ws-common`.
pub const LAB_TOPIC: &str = "presence:sandbox:wscommon:lab";

/// Event name on the user channel browsers listen for.
pub const EVENT_NAME: &str = "echo";

pub type ClockFn = Arc<dyn Fn() -> DateTime<FixedOffset> + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum WsCommonError {
    #[error("bad input: {0}")]
    BadInput(String),
    #[error("ws-common unavailable: {0}")]
    Unavailable(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Echo payload pushed to one user or broadcast to many.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Echo {
    pub text: String,
    pub via: String,
    pub sent_at: DateTime<FixedOffset>,
}

/// Signed topic ticket returned to the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedTicket {
    pub ticket: Vec<u8>,
    pub exp_unix: i64,
}

/// Port delivering echo events to one user or to a list of users.
#[async_trait]
pub trait Pusher: Send + Sync + 'static {
    async fn send_echo(&self, user_id: &UserId, echo: Echo) -> Result<bool, WsCommonError>;
    async fn broadcast_echo(
        &self,
        user_ids: &[UserId],
        echo: Echo,
    ) -> Result<u32, WsCommonError>;
}

/// Port signing ws-common topic tickets.
pub trait TicketIssuer: Send + Sync + 'static {
    fn issue(&self, session_id: &SessionId, topic: &str) -> Result<IssuedTicket, WsCommonError>;
}

pub struct WsCommonModule {
    pusher: Arc<dyn Pusher>,
    issuer: Arc<dyn TicketIssuer>,
    via: String,
    now: ClockFn,
}

impl WsCommonModule {
    pub fn new(
        pusher: Arc<dyn Pusher>,
        issuer: Arc<dyn TicketIssuer>,
        via: impl Into<String>,
        now: Option<ClockFn>,
    ) -> Self {
        let mut via = via.into();
        if via.trim().is_empty() {
            via = "Rust".to_string();
        }
        let now = now.unwrap_or_else(|| Arc::new(|| Local::now().fixed_offset()));
        debug_assert!(LAB_TOPIC.starts_with(&platform_topics::prefix("presence")));
        Self {
            pusher,
            issuer,
            via,
            now,
        }
    }

    pub async fn echo(&self, user_id: &UserId) -> Result<bool, WsCommonError> {
        let at = (self.now)();
        let text = format!("Эхо через {} ({})", self.via, at.format("%H:%M:%S"));
        self.pusher
            .send_echo(
                user_id,
                Echo {
                    text,
                    via: self.via.clone(),
                    sent_at: at,
                },
            )
            .await
    }

    /// Broadcasts an echo to the listed users. Every raw user id is validated before anything is sent.
    pub async fn echo_many(&self, raw_user_ids: &[String]) -> Result<u32, WsCommonError> {
        if raw_user_ids.is_empty() {
            return Ok(0);
        }
        let mut user_ids = Vec::with_capacity(raw_user_ids.len());
        for raw in raw_user_ids {
            let id = UserId::parse(raw).map_err(|e| WsCommonError::BadInput(e.to_string()))?;
            user_ids.push(id);
        }
        let at = (self.now)();
        let text = format!(
            "Эхо всем на странице через {} ({})",
            self.via,
            at.format("%H:%M:%S")
        );
        self.pusher
            .broadcast_echo(
                &user_ids,
                Echo {
                    text,
                    via: self.via.clone(),
                    sent_at: at,
                },
            )
            .await
    }

    pub fn authorize_lab(&self, raw_session: &str) -> Result<IssuedTicket, WsCommonError> {
        let sid =
            SessionId::parse(raw_session).map_err(|e| WsCommonError::BadInput(e.to_string()))?;
        self.issuer.issue(&sid, LAB_TOPIC)
    }
}
