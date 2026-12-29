//! Shared test harness for blackbox tests against the HTTP/Connect/gRPC surface of `sandbox-app`.
#![allow(dead_code)]

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adapter_push::{BoxError, PushTransport};
use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use chrono::{DateTime, FixedOffset, TimeZone};
use connectrpc::client::{CallOptions, ClientConfig, HttpClient};
use dim_auth::{AppId, BoxFuture, Jwk, JwksCache, JwksSource, SourceError, TokenVerifier};
use dim_ws::Envelope;
use http::header::{HeaderValue, AUTHORIZATION};
use http::Uri;
use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use platform_delegation::Link;
use sandbox_api::BearerAuthenticator;
use sandbox_app::{build_router, serve_h2c, ServerOptions};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::watch;

pub const ISSUER: &str = "https://sso.test";
pub const AUDIENCE: &str = "api://app-sandbox";
pub const CLIENT_ID: &str = "app-sandbox";

pub fn fixed_now() -> DateTime<FixedOffset> {
    FixedOffset::east_opt(0)
        .unwrap()
        .with_ymd_and_hms(2026, 11, 26, 10, 0, 7)
        .unwrap()
}

/// In-memory SSO publishing ES256 JWKS keys and minting signed access tokens.
pub struct FakeSso {
    keys: Mutex<HashMap<String, SigningKey>>,
    fail: Mutex<bool>,
}

impl FakeSso {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            keys: Mutex::new(HashMap::new()),
            fail: Mutex::new(false),
        })
    }

    pub fn publish(self: &Arc<Self>, kid: &str, seed: u8) -> SigningKey {
        let mut raw = [0u8; 32];
        raw[31] = seed.max(1);
        let key = SigningKey::from_bytes(&raw.into()).expect("valid p256 key");
        self.keys.lock().unwrap().insert(kid.to_string(), key.clone());
        key
    }

    pub fn set_unavailable(&self, unavailable: bool) {
        *self.fail.lock().unwrap() = unavailable;
    }

    /// The same policy as in the composition root. The one the root really uses is covered by `app_blackbox.rs`.
    pub fn verifier(self: &Arc<Self>) -> Arc<TokenVerifier> {
        let source: Arc<dyn JwksSource> = Arc::clone(self) as Arc<dyn JwksSource>;
        let cache = Arc::new(JwksCache::new(source, Duration::ZERO));
        Arc::new(
            TokenVerifier::new(ISSUER.to_string(), AUDIENCE.to_string(), cache)
                .allow_clients([AppId::parse(CLIENT_ID).unwrap()]),
        )
    }

    /// The relay tests link the authenticator to a peer with [`FakeSso::linked_authenticator`].
    pub fn authenticator(self: &Arc<Self>) -> Arc<BearerAuthenticator> {
        self.linked_authenticator(Link::new())
    }

    pub fn linked_authenticator(self: &Arc<Self>, peers: Link) -> Arc<BearerAuthenticator> {
        Arc::new(BearerAuthenticator::new(self.verifier(), peers))
    }

    pub fn token(&self, kid: &str, key: &SigningKey, sub: &str) -> String {
        self.token_valid_for(kid, key, sub, 300)
    }

    /// A token that expires `seconds` from now (JWT `exp` has a resolution of one second).
    pub fn token_valid_for(&self, kid: &str, key: &SigningKey, sub: &str, seconds: i64) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        mint_jwt(kid, key, ISSUER, AUDIENCE, CLIENT_ID, sub, now + seconds)
    }
}

impl JwksSource for FakeSso {
    fn fetch(&self) -> BoxFuture<'_, Result<Vec<Jwk>, SourceError>> {
        Box::pin(async move {
            if *self.fail.lock().unwrap() {
                return Err(SourceError("sso offline".into()));
            }
            let guard = self.keys.lock().unwrap();
            let mut jwks = Vec::new();
            for (kid, key) in guard.iter() {
                let point = key.verifying_key().to_sec1_point(false);
                jwks.push(Jwk {
                    kid: kid.clone(),
                    kty: "EC".into(),
                    crv: "P-256".into(),
                    x: URL_SAFE_NO_PAD.encode(point.x().unwrap()),
                    y: URL_SAFE_NO_PAD.encode(point.y().unwrap()),
                    alg: "ES256".into(),
                    key_use: "sig".into(),
                });
            }
            Ok(jwks)
        })
    }
}

pub fn mint_jwt(
    kid: &str,
    key: &SigningKey,
    issuer: &str,
    audience: &str,
    client_id: &str,
    sub: &str,
    exp: i64,
) -> String {
    let header = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&json!({ "alg": "ES256", "typ": "JWT", "kid": kid })).unwrap(),
    );
    let claims = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&json!({
            "iss": issuer,
            "aud": [audience],
            "sub": sub,
            "client_id": client_id,
            "exp": exp,
            "iat": exp - 300,
        }))
        .unwrap(),
    );
    let signing_input = format!("{header}.{claims}");
    let sig: Signature = key.sign(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(sig.to_bytes());
    format!("{signing_input}.{sig_b64}")
}

/// Recorded push event delivered via [`FakePush`].
#[derive(Debug, Clone)]
pub enum PushCall {
    ToUser {
        user_id: String,
        event: String,
        envelope: Envelope,
    },
    ToTopic {
        topic: String,
        event: String,
        envelope: Envelope,
    },
    Broadcast {
        user_ids: Vec<String>,
        event: String,
        envelope: Envelope,
    },
}

#[derive(Default)]
pub struct FakePush {
    pub calls: Mutex<Vec<PushCall>>,
    pub fail: Mutex<bool>,
}

impl FakePush {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn calls(&self) -> Vec<PushCall> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl PushTransport for FakePush {
    async fn send_to_user(
        &self,
        user_id: &str,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<bool, BoxError> {
        if *self.fail.lock().unwrap() {
            return Err("ws-common down".into());
        }
        self.calls.lock().unwrap().push(PushCall::ToUser {
            user_id: user_id.to_string(),
            event: event_name.to_string(),
            envelope,
        });
        Ok(true)
    }

    async fn publish_to_topic(
        &self,
        topic: &str,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<bool, BoxError> {
        if *self.fail.lock().unwrap() {
            return Err("ws-common down".into());
        }
        self.calls.lock().unwrap().push(PushCall::ToTopic {
            topic: topic.to_string(),
            event: event_name.to_string(),
            envelope,
        });
        Ok(true)
    }

    async fn broadcast(
        &self,
        user_ids: Vec<String>,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<u32, BoxError> {
        if *self.fail.lock().unwrap() {
            return Err("ws-common down".into());
        }
        let count = user_ids.len() as u32;
        self.calls.lock().unwrap().push(PushCall::Broadcast {
            user_ids,
            event: event_name.to_string(),
            envelope,
        });
        Ok(count)
    }
}

/// Running test HTTP/h2c server bound on an ephemeral loopback port.
pub struct TestServer {
    pub addr: SocketAddr,
    pub base_url: String,
    shutdown_tx: watch::Sender<bool>,
}

impl TestServer {
    pub async fn start(opts: ServerOptions) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router = build_router(opts);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        tokio::spawn(async move {
            let _ = serve_h2c(listener, router, shutdown_rx).await;
        });
        Self {
            addr,
            base_url: format!("http://{addr}"),
            shutdown_tx,
        }
    }

    pub fn client_config(&self) -> ClientConfig {
        let uri: Uri = self.base_url.parse().unwrap();
        ClientConfig::new(uri)
    }

    pub fn http_client(&self) -> HttpClient {
        HttpClient::plaintext()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
    }
}

pub fn bearer_options(header_value: &str) -> CallOptions {
    let mut opts = CallOptions::default();
    if !header_value.is_empty() {
        opts = opts.with_header(AUTHORIZATION, HeaderValue::from_str(header_value).unwrap());
    }
    opts
}
