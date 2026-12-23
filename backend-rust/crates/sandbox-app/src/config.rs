//! Environment configuration of the Rust sandbox process.
//!
//! Every required variable is checked once at startup, and every error names the missing variable.

use std::env;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Config {
    /// HTTP address for Connect API, internal gRPC (h2c), and WebSocket carrier.
    pub listen: String,
    /// Public https origin of the SSO; tokens must match it.
    pub issuer: String,
    /// JWKS endpoint URL.
    pub jwks_url: String,
    /// Expected JWT audience.
    pub audience: String,
    /// Internal gRPC address of `ws-common`.
    pub push_url: String,
    /// Internal gRPC address of the sibling backend (`backend-go`). Empty disables relay.
    pub peer_url: String,
    /// Topic ticket HMAC secret shared with `ws-common`.
    pub topic_secret: String,
    /// Postgres URL of the shared `sandbox` database.
    pub database_url: String,
    /// UDP address for WebTransport; empty disables WebTransport.
    pub wt_listen: String,
    /// Optional production TLS cert/key files for WebTransport; empty uses rotating dev cert.
    pub wt_cert_file: String,
    pub wt_key_file: String,
    /// Fast transport configuration (defaults applied).
    pub fast: dim_fast::Config,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("SSO_ISSUER is required: the public https origin of the SSO")]
    MissingIssuer,
    #[error("WS_COMMON_GRPC_URL is required: the internal gRPC address of ws-common")]
    MissingPushUrl,
    #[error("WS_TOPIC_HMAC_SECRET is required: the topic ticket secret shared with ws-common for this app")]
    MissingTopicSecret,
    #[error("SANDBOX_DATABASE_URL is required: Postgres URL for the sandbox database")]
    MissingDatabaseUrl,
}

impl Config {
    /// Reads the process environment.
    pub fn load() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    /// Reads configuration through a testable lookup seam.
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let get = |key: &str| lookup(key).unwrap_or_default();
        let get_or = |key: &str, fallback: &str| {
            let v = get(key);
            if v.is_empty() {
                fallback.to_string()
            } else {
                v
            }
        };

        let issuer = get("SSO_ISSUER").trim_end_matches('/').to_string();
        if issuer.is_empty() {
            return Err(ConfigError::MissingIssuer);
        }
        let push_url = get("WS_COMMON_GRPC_URL");
        if push_url.is_empty() {
            return Err(ConfigError::MissingPushUrl);
        }
        let topic_secret = get("WS_TOPIC_HMAC_SECRET");
        if topic_secret.is_empty() {
            return Err(ConfigError::MissingTopicSecret);
        }
        let database_url = get("SANDBOX_DATABASE_URL");
        if database_url.is_empty() {
            return Err(ConfigError::MissingDatabaseUrl);
        }

        let jwks_url = get_or("SSO_JWKS_URL", &format!("{issuer}/.well-known/jwks.json"));

        // Explicit empty string disables WebTransport (UDP); unset defaults to 127.0.0.1:8103.
        let wt_listen = match lookup("SANDBOX_WT_LISTEN") {
            Some(v) => v,
            None => "127.0.0.1:8103".to_string(),
        };

        let fast = dim_fast::Config {
            public_websocket_url: get("SANDBOX_WS_PUBLIC_URL"),
            public_webtransport_url: get("SANDBOX_WT_PUBLIC_URL"),
            ..dim_fast::Config::default()
        };

        Ok(Self {
            listen: get_or("SANDBOX_LISTEN", "127.0.0.1:8102"),
            issuer,
            jwks_url,
            audience: get_or("SANDBOX_AUDIENCE", "api://app-sandbox"),
            push_url,
            peer_url: get("PEER_GRPC_URL"),
            topic_secret,
            database_url,
            wt_listen,
            wt_cert_file: get("SANDBOX_WT_CERT_FILE"),
            wt_key_file: get("SANDBOX_WT_KEY_FILE"),
            fast,
        })
    }

    pub fn jwks_min_refresh(&self) -> Duration {
        Duration::from_secs(30)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn base_env() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            ("SSO_ISSUER", "https://sso.localhost/"),
            ("WS_COMMON_GRPC_URL", "http://127.0.0.1:8090"),
            ("WS_TOPIC_HMAC_SECRET", "secret"),
            ("SANDBOX_DATABASE_URL", "postgres://sandbox:sandbox@127.0.0.1:5432/sandbox"),
        ])
    }

    #[test]
    fn loads_defaults_and_trims_issuer() {
        let env = base_env();
        let cfg = Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())).unwrap();
        assert_eq!(cfg.listen, "127.0.0.1:8102");
        assert_eq!(cfg.wt_listen, "127.0.0.1:8103");
        assert_eq!(cfg.issuer, "https://sso.localhost");
        assert_eq!(cfg.jwks_url, "https://sso.localhost/.well-known/jwks.json");
        assert_eq!(cfg.audience, "api://app-sandbox");
    }

    #[test]
    fn explicit_empty_wt_listen_disables_webtransport() {
        let mut env = base_env();
        env.insert("SANDBOX_WT_LISTEN", "");
        let cfg = Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())).unwrap();
        assert_eq!(cfg.wt_listen, "");
    }

    #[test]
    fn rejects_missing_required_vars() {
        for (missing, expected) in [
            ("SSO_ISSUER", ConfigError::MissingIssuer),
            ("WS_COMMON_GRPC_URL", ConfigError::MissingPushUrl),
            ("WS_TOPIC_HMAC_SECRET", ConfigError::MissingTopicSecret),
            ("SANDBOX_DATABASE_URL", ConfigError::MissingDatabaseUrl),
        ] {
            let mut env = base_env();
            env.remove(missing);
            let err = Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())).unwrap_err();
            assert_eq!(err, expected);
        }
    }
}
