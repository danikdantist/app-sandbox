use std::sync::Arc;

use connectrpc::{
    ConnectError, ErrorCode, RequestContext, Response, ServiceRequest, ServiceResult,
};
use http::HeaderMap;
use module_relay::{RelayError, RelayModule};
use sandbox_proto::connect::sandbox::relay::v1::Relay;
use sandbox_proto::proto::sandbox::relay::v1::{AskPeerRequest, AskPeerResponse};

use crate::auth::AuthGuard;
use crate::errors;

/// Finds the original access token in the headers of an authenticated request. Only the relay needs it, to call the
/// sibling backend on behalf of the user.
pub trait CallerTokenSource: Send + Sync + 'static {
    fn caller_token<'a>(&self, headers: &'a HeaderMap) -> Option<&'a str>;
}

pub struct RelayHandler {
    auth: AuthGuard,
    module: Arc<RelayModule>,
    tokens: Arc<dyn CallerTokenSource>,
}

impl RelayHandler {
    pub fn new(
        auth: AuthGuard,
        module: Arc<RelayModule>,
        tokens: Arc<dyn CallerTokenSource>,
    ) -> Self {
        Self {
            auth,
            module,
            tokens,
        }
    }
}

impl Relay for RelayHandler {
    async fn ask_peer<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, AskPeerRequest>,
    ) -> ServiceResult<AskPeerResponse> {
        self.auth.authenticate(&ctx).await?;
        let token = self.tokens.caller_token(ctx.headers()).ok_or_else(|| {
            ConnectError::new(ErrorCode::Unauthenticated, "no token to forward")
        })?;
        let answer = self
            .module
            .ask_peer(token)
            .await
            .map_err(|err| match err {
                RelayError::PeerUnavailable(_) => {
                    errors::unavailable("relay ask peer", err, "peer backend is unavailable")
                }
            })?;
        Ok(Response::new(AskPeerResponse {
            message: answer.message,
            peer_message: answer.peer_message,
            ..Default::default()
        }))
    }
}
