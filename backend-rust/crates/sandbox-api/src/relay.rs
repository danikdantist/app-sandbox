use std::sync::Arc;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use module_relay::{RelayError, RelayModule};
use sandbox_proto::connect::sandbox::relay::v1::Relay;
use sandbox_proto::proto::sandbox::relay::v1::{AskPeerRequest, AskPeerResponse};

use crate::auth::AuthGuard;
use crate::errors;

pub struct RelayHandler {
    auth: AuthGuard,
    module: Arc<RelayModule>,
}

impl RelayHandler {
    pub fn new(auth: AuthGuard, module: Arc<RelayModule>) -> Self {
        Self { auth, module }
    }
}

impl Relay for RelayHandler {
    async fn ask_peer<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, AskPeerRequest>,
    ) -> ServiceResult<AskPeerResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let answer = self
            .module
            .ask_peer(&call.bearer_token)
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
