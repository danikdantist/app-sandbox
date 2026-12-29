//! The sign-in boundary of the API: handlers learn who is calling and nothing about how the caller proved it.

use std::sync::Arc;

use async_trait::async_trait;
use connectrpc::{ConnectError, ErrorCode, RequestContext};
use dim_auth::{AuthError, Principal};
use http::HeaderMap;

/// Answers who sent a request. How the request proves it is known only to the implementation, which the composition
/// root chooses.
#[async_trait]
pub trait Authenticator: Send + Sync + 'static {
    async fn authenticate(&self, headers: &HeaderMap) -> Result<Principal, AuthError>;
}

/// Lets an RPC through only when the authenticator names its caller.
#[derive(Clone)]
pub struct AuthGuard {
    authenticator: Arc<dyn Authenticator>,
}

impl AuthGuard {
    pub fn new(authenticator: Arc<dyn Authenticator>) -> Self {
        Self { authenticator }
    }

    /// Returns the caller of the request in `ctx`.
    ///
    /// An unreachable SSO produces [`ErrorCode::Unavailable`], any other refusal [`ErrorCode::Unauthenticated`].
    /// The cause goes to the log only.
    pub async fn authenticate(&self, ctx: &RequestContext) -> Result<Principal, ConnectError> {
        self.authenticator
            .authenticate(ctx.headers())
            .await
            .map_err(|error| {
                if error.is_temporary() {
                    tracing::warn!(%error, "cannot authenticate");
                    ConnectError::new(
                        ErrorCode::Unavailable,
                        "authentication service is unavailable",
                    )
                } else {
                    tracing::debug!(%error, "request refused");
                    ConnectError::new(ErrorCode::Unauthenticated, "authentication failed")
                }
            })
    }
}
