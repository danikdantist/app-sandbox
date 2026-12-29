//! Pure domain module that asks the sibling backend for its greeting over an internal port.

use std::sync::Arc;

use async_trait::async_trait;
use platform_delegation::Caller;

#[derive(Debug, thiserror::Error)]
pub enum RelayConfigError {
    #[error("relay: self backend name is required")]
    EmptySelf,
    #[error("relay: peer backend name is required")]
    EmptyPeer,
}

#[derive(Debug, thiserror::Error)]
pub enum RelayError {
    #[error("peer backend is unavailable")]
    PeerUnavailable(#[source] Option<Box<dyn std::error::Error + Send + Sync>>),
}

/// Port to ask the sibling backend for its greeting on behalf of the caller.
#[async_trait]
pub trait PeerGreeter: Send + Sync + 'static {
    async fn greet_peer(&self, caller: &Caller) -> Result<String, RelayError>;
}

/// Combined greeting produced by [`RelayModule::ask_peer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub message: String,
    pub peer_message: String,
}

pub struct RelayModule {
    self_name: String,
    peer_name: String,
    greeter: Arc<dyn PeerGreeter>,
}

impl RelayModule {
    pub fn new(
        self_name: impl Into<String>,
        peer_name: impl Into<String>,
        greeter: Arc<dyn PeerGreeter>,
    ) -> Result<Self, RelayConfigError> {
        let self_name = self_name.into();
        let peer_name = peer_name.into();
        if self_name.trim().is_empty() {
            return Err(RelayConfigError::EmptySelf);
        }
        if peer_name.trim().is_empty() {
            return Err(RelayConfigError::EmptyPeer);
        }
        Ok(Self {
            self_name,
            peer_name,
            greeter,
        })
    }

    /// Calls the sibling backend and wraps its greeting in a combined response.
    pub async fn ask_peer(&self, caller: &Caller) -> Result<Answer, RelayError> {
        let peer_message = self.greeter.greet_peer(caller).await?;
        let message = format!(
            "Привет, я {}, который попросил {}: {}",
            self.self_name, self.peer_name, peer_message
        );
        Ok(Answer {
            message,
            peer_message,
        })
    }
}
