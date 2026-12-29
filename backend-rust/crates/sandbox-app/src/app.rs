//! Composition root wiring all platform primitives, adapters, and domain modules together.

use std::net::SocketAddr;
use std::sync::Arc;

use adapter_chat_pg::PostgresChatStore;
use adapter_peer::PeerClient;
use adapter_push::{Pusher, TicketSigner};
use axum::Router as AxumRouter;
use dim_auth::{AppId, HttpJwksSource, JwksCache, TokenVerifier};
use dim_fast::{
    load_pem_files, CertHashesFn, DevCertSet, FastServer, ServerOptions as FastServerOptions,
};
use dim_ws::{TopicTicketIssuer, WsPushClient};
use module_chat::ChatModule;
use module_draw::{snapshot_budget, DrawModule, Room as DrawRoom};
use module_hello::HelloModule;
use module_notify::NotifyModule;
use module_relay::RelayModule;
use module_room::RoomModule;
use module_wscommon::WsCommonModule;
use platform_delegation::Link;
use sandbox_api::{BearerAuthenticator, FastTokenAuthenticator};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::config::Config;
use crate::server::{build_router, serve_h2c, ReadyCheck, RelayOptions, ServerOptions};

/// Application identifier shared with `ws-common`.
pub const APP_ID: &str = "app-sandbox";

const DRAW_WT_PATH: &str = "/draw/wt";

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("invalid jwks url: {0}")]
    Jwks(String),
    #[error("database: {0}")]
    Database(#[from] platform_db::DbError),
    #[error("ws-common client: {0}")]
    WsClient(String),
    #[error("peer client: {0}")]
    PeerClient(String),
    #[error("fast transport: {0}")]
    Fast(String),
    #[error("module init: {0}")]
    Module(String),
    #[error("bind {addr}: {source}")]
    Bind {
        addr: String,
        #[source]
        source: std::io::Error,
    },
    #[error("server error: {0}")]
    Serve(#[from] std::io::Error),
}

pub struct App {
    listen: String,
    wt_listen: Option<SocketAddr>,
    wt_public_url: String,
    wt_tls: Option<dim_fast::rustls::ServerConfig>,
    fast_server: Arc<FastServer>,
    pool: PgPool,
    router: AxumRouter,
}

impl App {
    /// Builds all dependencies, runs database migrations, and wires the HTTP + WebTransport servers.
    pub async fn build(cfg: Config) -> Result<Self, AppError> {
        let jwks_source = Arc::new(
            HttpJwksSource::new(&cfg.jwks_url).map_err(|e| AppError::Jwks(e.to_string()))?,
        );
        let jwks_cache = Arc::new(JwksCache::new(jwks_source, cfg.jwks_min_refresh()));
        if let Err(err) = jwks_cache.warm().await {
            tracing::warn!(error = %err, "initial jwks fetch failed; will retry on first request");
        }
        // The API is closed to other applications: a token must be meant for this backend and issued to this app.
        let app_id = AppId::parse(APP_ID).map_err(|e| AppError::Module(e.to_string()))?;
        let verifier = Arc::new(
            TokenVerifier::new(cfg.issuer.clone(), cfg.audience.clone(), jwks_cache)
                .allow_clients([app_id]),
        );
        // Only the two ends of the relay get this link: the sign-in and the peer client.
        let peers = Link::new();
        let authenticator = Arc::new(BearerAuthenticator::new(verifier.clone(), peers.clone()));

        let pool = platform_db::open(&cfg.database_url).await?;

        let ws_client = Arc::new(
            WsPushClient::new(&cfg.push_url, APP_ID)
                .map_err(|e| AppError::WsClient(e.to_string()))?,
        );
        let pusher = Arc::new(Pusher::new(ws_client));

        let ticket_issuer = TopicTicketIssuer::new(
            APP_ID,
            cfg.topic_secret.as_bytes(),
            std::time::Duration::ZERO,
        );
        let ticket_signer = Arc::new(TicketSigner::new(ticket_issuer));

        let peer_client =
            Arc::new(PeerClient::new(&cfg.peer_url, peers).map_err(AppError::PeerClient)?);

        let hello = Arc::new(
            HelloModule::new("Rust", None).map_err(|e| AppError::Module(e.to_string()))?,
        );
        let relay = Arc::new(
            RelayModule::new("Rust", "Go", peer_client)
                .map_err(|e| AppError::Module(e.to_string()))?,
        );
        let notify = Arc::new(NotifyModule::new(pusher.clone(), None));
        let room = Arc::new(RoomModule::new(ticket_signer.clone(), pusher.clone(), None));
        let wscommon = Arc::new(WsCommonModule::new(
            pusher.clone(),
            ticket_signer.clone(),
            "Rust",
            None,
        ));
        let chat_store = Arc::new(PostgresChatStore::new(pool.clone()));
        let chat = Arc::new(ChatModule::new(
            chat_store,
            ticket_signer,
            pusher.clone(),
            Some(pusher),
            None,
            None,
        ));

        // Drawing board on the fast transport (WebTransport + WebSocket).
        let board = Arc::new(DrawModule::new(Arc::new(DrawRoom::new(snapshot_budget(
            cfg.fast.max_outbound_reliable,
        )))));
        let (wt_tls, cert_hashes) = build_webtransport_tls(
            &cfg.wt_cert_file,
            &cfg.wt_key_file,
            &cfg.fast.public_webtransport_url,
        )?;
        let wt_listen = if cfg.wt_listen.is_empty() || wt_tls.is_none() {
            None
        } else {
            let addr: SocketAddr = cfg
                .wt_listen
                .parse()
                .map_err(|e| AppError::Fast(format!("invalid SANDBOX_WT_LISTEN: {e}")))?;
            Some(addr)
        };

        let fast_server = FastServer::new(
            cfg.fast.clone(),
            FastServerOptions {
                authenticator: Arc::new(FastTokenAuthenticator::new(verifier)),
                on_connect: adapter_fast::serve_draw(board),
                certificate_hashes: cert_hashes,
                now: None,
            },
        )
        .map_err(|e| AppError::Fast(e.to_string()))?;

        let ready_pool = pool.clone();
        let ready: ReadyCheck = Arc::new(move || {
            let pool = ready_pool.clone();
            Box::pin(async move { platform_db::ping(&pool).await.map_err(|e| e.to_string()) })
        });

        let router = build_router(ServerOptions {
            authenticator: authenticator.clone(),
            hello: Some(hello),
            relay: Some(RelayOptions {
                module: relay,
                callers: authenticator,
            }),
            notify: Some(notify),
            room: Some(room),
            wscommon: Some(wscommon),
            chat: Some(chat),
            fast: Some(Arc::clone(&fast_server)),
            ready: Some(ready),
        });

        Ok(Self {
            listen: cfg.listen,
            wt_listen,
            wt_public_url: cfg.fast.public_webtransport_url,
            wt_tls,
            fast_server,
            pool,
            router,
        })
    }

    /// Runs the HTTP/h2c server (and optional WebTransport UDP listener) until `shutdown` signals `true`.
    pub async fn run(self, shutdown: watch::Receiver<bool>) -> Result<(), AppError> {
        let listener = TcpListener::bind(&self.listen)
            .await
            .map_err(|source| AppError::Bind {
                addr: self.listen.clone(),
                source,
            })?;
        tracing::info!(addr = %self.listen, "sandbox-rust listening");

        let wt_task = match (self.wt_listen, self.wt_tls) {
            (Some(addr), Some(tls_cfg)) => {
                let fast = Arc::clone(&self.fast_server);
                let wt_shutdown = shutdown.clone();
                let public_url = self.wt_public_url.clone();
                Some(tokio::spawn(async move {
                    tracing::info!(
                        addr = %addr,
                        public_url = %public_url,
                        "sandbox-rust webtransport listening"
                    );
                    if let Err(err) = fast
                        .serve_webtransport(addr, tls_cfg, DRAW_WT_PATH.to_string(), wt_shutdown)
                        .await
                    {
                        tracing::error!(error = %err, "webtransport exited with error");
                    }
                }))
            }
            _ => None,
        };

        let res = serve_h2c(listener, self.router, shutdown).await;
        self.fast_server.close();
        if let Some(task) = wt_task {
            let _ = task.await;
        }
        self.pool.close().await;
        res?;
        Ok(())
    }
}

fn build_webtransport_tls(
    cert_file: &str,
    key_file: &str,
    public_url: &str,
) -> Result<(Option<dim_fast::rustls::ServerConfig>, Option<CertHashesFn>), AppError> {
    if public_url.trim().is_empty() {
        return Ok((None, None));
    }
    if !cert_file.is_empty() || !key_file.is_empty() {
        let cfg =
            load_pem_files(cert_file, key_file).map_err(|e| AppError::Fast(e.to_string()))?;
        return Ok((Some(cfg), None));
    }
    let mut hosts = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    if let Ok(uri) = public_url.parse::<http::Uri>()
        && let Some(host) = uri.host()
        && !hosts.iter().any(|h| h == host)
    {
        hosts.push(host.to_string());
    }
    let set = DevCertSet::new(None, hosts).map_err(|e| AppError::Fast(e.to_string()))?;
    let tls_cfg = set
        .rustls_server_config()
        .map_err(|e| AppError::Fast(e.to_string()))?;
    let hashes: CertHashesFn = Arc::new(move || set.hashes());
    Ok((Some(tls_cfg), Some(hashes)))
}
