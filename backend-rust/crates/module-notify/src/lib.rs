//! Pure domain module that builds and pushes toast notifications to a user's open tabs.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, FixedOffset, Local};
use dim_auth::UserId;

/// Event name browsers subscribe to for toast notifications.
pub const EVENT_NAME: &str = "notify";

pub type ClockFn = Arc<dyn Fn() -> DateTime<FixedOffset> + Send + Sync>;

/// Toast payload delivered to one user's open sockets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub text: String,
    pub sent_at: DateTime<FixedOffset>,
}

#[derive(Debug, thiserror::Error)]
#[error("delivery failed: {0}")]
pub struct NotifyError(#[source] pub Box<dyn std::error::Error + Send + Sync>);

/// Port that delivers a toast to one user's open sockets.
#[async_trait]
pub trait Toaster: Send + Sync + 'static {
    async fn send_toast(&self, user_id: &UserId, toast: Toast) -> Result<bool, NotifyError>;
}

pub struct NotifyModule {
    toaster: Arc<dyn Toaster>,
    now: ClockFn,
}

impl NotifyModule {
    pub fn new(toaster: Arc<dyn Toaster>, now: Option<ClockFn>) -> Self {
        let now = now.unwrap_or_else(|| Arc::new(|| Local::now().fixed_offset()));
        Self { toaster, now }
    }

    /// Pushes a toast with the current wall time to `user_id`.
    pub async fn send_toast(&self, user_id: &UserId) -> Result<bool, NotifyError> {
        let at = (self.now)();
        let text = format!("Привет, я пришёл из WS ({})", at.format("%H:%M:%S"));
        self.toaster
            .send_toast(user_id, Toast { text, sent_at: at })
            .await
    }
}
