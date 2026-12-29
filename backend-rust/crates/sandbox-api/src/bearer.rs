//! Authentication of requests that carry an SSO access token in the `Authorization` header.

use std::sync::Arc;

use async_trait::async_trait;
use dim_auth::{AuthError, TokenVerifier, UserId};
use http::header::AUTHORIZATION;
use http::HeaderMap;
use platform_delegation::{Caller, Link};

use crate::auth::Authenticator;
use crate::relay::CallerSource;

/// The [`Authenticator`] for requests with `Authorization: Bearer <access token>`.
///
/// It seals the tokens it passes on with `peers`.
pub struct BearerAuthenticator {
    verifier: Arc<TokenVerifier>,
    peers: Link,
}

impl BearerAuthenticator {
    pub fn new(verifier: Arc<TokenVerifier>, peers: Link) -> Self {
        Self { verifier, peers }
    }
}

#[async_trait]
impl Authenticator for BearerAuthenticator {
    async fn authenticate(&self, headers: &HeaderMap) -> Result<UserId, AuthError> {
        let token = bearer_token(headers).ok_or(AuthError::Malformed)?;
        let principal = self.verifier.verify(token).await?;
        Ok(principal.user().clone())
    }
}

impl CallerSource for BearerAuthenticator {
    fn caller(&self, headers: &HeaderMap) -> Option<Caller> {
        Some(self.peers.seal(bearer_token(headers)?))
    }
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    parse_bearer(headers.get(AUTHORIZATION)?.to_str().ok()?)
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
