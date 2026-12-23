//! Adapter calling the sibling backend's `sandbox.hello.v1.Hello/Greet` over internal gRPC (h2c).

use std::time::Duration;

use async_trait::async_trait;
use connectrpc::client::{CallOptions, ClientConfig, HttpClient};
use connectrpc::Protocol;
use http::header::{HeaderValue, AUTHORIZATION};
use http::Uri;
use module_relay::{PeerGreeter, RelayError};
use sandbox_proto::connect::sandbox::hello::v1::HelloClient;
use sandbox_proto::proto::sandbox::hello::v1::GreetRequest;

const PEER_TIMEOUT: Duration = Duration::from_secs(3);

/// gRPC over h2c client targeting the sibling backend.
pub struct PeerClient {
    inner: Option<HelloClient<HttpClient>>,
}

impl PeerClient {
    /// Builds a client for `base_url`. An empty `base_url` disables peer calls and yields
    /// [`RelayError::PeerUnavailable`] on every call.
    pub fn new(base_url: &str) -> Result<Self, String> {
        let trimmed = base_url.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Ok(Self { inner: None });
        }
        let uri: Uri = trimmed
            .parse()
            .map_err(|e| format!("invalid peer url {trimmed:?}: {e}"))?;
        let http = HttpClient::plaintext_http2_only();
        let cfg = ClientConfig::new(uri).with_protocol(Protocol::Grpc);
        Ok(Self {
            inner: Some(HelloClient::new(http, cfg)),
        })
    }
}

#[async_trait]
impl PeerGreeter for PeerClient {
    async fn greet_peer(&self, bearer_token: &str) -> Result<String, RelayError> {
        let Some(client) = &self.inner else {
            return Err(RelayError::PeerUnavailable(None));
        };
        let mut options = CallOptions::default().with_timeout(PEER_TIMEOUT);
        if !bearer_token.is_empty() {
            let header = format!("Bearer {bearer_token}");
            if let Ok(val) = HeaderValue::from_str(&header) {
                options = options.with_header(AUTHORIZATION, val);
            }
        }
        let resp = client
            .greet_with_options(GreetRequest::default(), options)
            .await
            .map_err(|e| RelayError::PeerUnavailable(Some(Box::new(e))))?;
        Ok(resp.view().message.to_string())
    }
}
