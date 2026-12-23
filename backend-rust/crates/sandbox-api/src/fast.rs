//! Fast transport (`dim-fast`) authentication and authenticated `FastService.GetEndpoints`.

use std::sync::Arc;

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use dim_fast::connect::dim::fast::v1::FastService;
use dim_fast::proto::dim::fast::v1::{GetEndpointsRequest, GetEndpointsResponse};
use dim_fast::{Authenticated, Authenticator, BoxFuture, EndpointsService};

use crate::auth::{AuthGuard, TokenVerifierPort};

/// Authenticates WebSocket/WebTransport clients from raw bearer JWT bytes sent in `AuthRequest` or `Reauth`.
/// The connection lives until the token expires.
pub struct FastTokenAuthenticator {
    verifier: Arc<dyn TokenVerifierPort>,
}

impl FastTokenAuthenticator {
    pub fn new(verifier: Arc<dyn TokenVerifierPort>) -> Self {
        Self { verifier }
    }
}

impl Authenticator for FastTokenAuthenticator {
    fn authenticate<'a>(&'a self, credentials: &'a [u8]) -> BoxFuture<'a, Result<Authenticated, String>> {
        Box::pin(async move {
            let raw = std::str::from_utf8(credentials)
                .map_err(|_| "invalid credentials encoding".to_string())?
                .trim();
            if raw.is_empty() {
                return Err("missing token".to_string());
            }
            let principal = self
                .verifier
                .verify(raw)
                .await
                .map_err(|_| "invalid access token".to_string())?;
            Ok(Authenticated {
                subject: principal.user().as_str().to_string(),
                expires_at: principal.expires_at(),
            })
        })
    }
}

/// Wraps `dim-fast`'s `EndpointsService` with bearer JWT authentication.
pub struct FastEndpointsHandler {
    auth: AuthGuard,
    inner: Arc<EndpointsService>,
}

impl FastEndpointsHandler {
    pub fn new(auth: AuthGuard, inner: Arc<EndpointsService>) -> Self {
        Self { auth, inner }
    }
}

impl FastService for FastEndpointsHandler {
    async fn get_endpoints<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, GetEndpointsRequest>,
    ) -> ServiceResult<GetEndpointsResponse> {
        self.auth.authenticate(&ctx).await?;
        self.inner.get_endpoints(ctx, request).await
    }
}
