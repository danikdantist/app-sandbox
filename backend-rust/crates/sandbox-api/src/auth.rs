//! Bearer JWT verification for Connect and gRPC handlers.

use std::sync::Arc;

use async_trait::async_trait;
use connectrpc::{ConnectError, ErrorCode, RequestContext};
use dim_auth::{AuthError, Principal, TokenVerifier, UserId};
use http::header::AUTHORIZATION;

/// Narrow verification port so handlers and tests do not depend on a concrete JWKS transport.
#[async_trait]
pub trait TokenVerifierPort: Send + Sync + 'static {
    async fn verify(&self, raw_token: &str) -> Result<Principal, AuthError>;
}

#[async_trait]
impl TokenVerifierPort for TokenVerifier {
    async fn verify(&self, raw_token: &str) -> Result<Principal, AuthError> {
        self.verify(raw_token).await
    }
}

/// Verified caller extracted from the `Authorization: Bearer …` header.
#[derive(Debug, Clone)]
pub struct AuthenticatedCall {
    pub user_id: UserId,
    pub bearer_token: String,
}

/// Verifies every incoming RPC against the configured SSO verifier.
#[derive(Clone)]
pub struct AuthGuard {
    verifier: Arc<dyn TokenVerifierPort>,
}

impl AuthGuard {
    pub fn new(verifier: Arc<dyn TokenVerifierPort>) -> Self {
        Self { verifier }
    }

    /// Extracts and verifies the bearer token from `ctx`.
    ///
    /// Invalid or missing tokens produce [`ErrorCode::Unauthenticated`]; transient JWKS failures
    /// produce [`ErrorCode::Unavailable`].
    pub async fn authenticate(
        &self,
        ctx: &RequestContext,
    ) -> Result<AuthenticatedCall, ConnectError> {
        let header = ctx
            .headers()
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let token = parse_bearer(header)
            .ok_or_else(|| ConnectError::new(ErrorCode::Unauthenticated, "missing bearer token"))?;
        match self.verifier.verify(token).await {
            Ok(principal) => Ok(AuthenticatedCall {
                user_id: principal.user().clone(),
                bearer_token: token.to_string(),
            }),
            Err(err) if err.is_temporary() => {
                tracing::warn!(error = %err, "sso keys unavailable");
                Err(ConnectError::new(
                    ErrorCode::Unavailable,
                    "authentication service is unavailable",
                ))
            }
            Err(_) => Err(ConnectError::new(
                ErrorCode::Unauthenticated,
                "invalid access token",
            )),
        }
    }
}

/// Parses `Authorization: Bearer <token>` matching the scheme case-insensitively.
fn parse_bearer(header: &str) -> Option<&str> {
    let mut parts = header.splitn(2, ' ');
    let scheme = parts.next()?;
    let token = parts.next()?.trim();
    if scheme.eq_ignore_ascii_case("bearer") && !token.is_empty() {
        Some(token)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bearer_case_insensitively() {
        assert_eq!(parse_bearer("Bearer abc.def.ghi"), Some("abc.def.ghi"));
        assert_eq!(parse_bearer("bearer  tok "), Some("tok"));
        assert_eq!(parse_bearer("Basic abc"), None);
        assert_eq!(parse_bearer("Bearer "), None);
        assert_eq!(parse_bearer(""), None);
    }
}
