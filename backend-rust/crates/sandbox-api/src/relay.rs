use std::sync::Arc;

use connectrpc::{
    ConnectError, ErrorCode, RequestContext, Response, ServiceRequest, ServiceResult,
};
use http::HeaderMap;
use module_relay::{RelayError, RelayModule};
use platform_delegation::Caller;
use sandbox_proto::connect::sandbox::relay::v1::Relay;
use sandbox_proto::proto::sandbox::relay::v1::{AskPeerRequest, AskPeerResponse};

use crate::auth::AuthGuard;
use crate::errors;

/// Names the caller of an authenticated request in a form that the peer adapter can act on behalf of. Only the relay
/// needs it.
pub trait CallerSource: Send + Sync + 'static {
    fn caller(&self, headers: &HeaderMap) -> Option<Caller>;
}

pub struct RelayHandler {
    auth: AuthGuard,
    module: Arc<RelayModule>,
    callers: Arc<dyn CallerSource>,
}

impl RelayHandler {
    pub fn new(
        auth: AuthGuard,
        module: Arc<RelayModule>,
        callers: Arc<dyn CallerSource>,
    ) -> Self {
        Self {
            auth,
            module,
            callers,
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
        let caller = self.callers.caller(ctx.headers()).ok_or_else(|| {
            ConnectError::new(ErrorCode::Unauthenticated, "no caller to act for")
        })?;
        let answer = self
            .module
            .ask_peer(&caller)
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
