//! Axum + ConnectRPC + h2c + WebSocket server assembly.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router as AxumRouter;
use connectrpc::{ConnectRpcService, Router as ConnectRouter};
use dim_fast::FastServer;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as AutoConnBuilder;
use hyper_util::service::TowerToHyperService;
use module_chat::ChatModule;
use module_hello::HelloModule;
use module_notify::NotifyModule;
use module_relay::RelayModule;
use module_room::RoomModule;
use module_wscommon::WsCommonModule;
use sandbox_api::{
    AuthGuard, Authenticator, CallerTokenSource, ChatHandler, FastEndpointsHandler, HelloHandler,
    NotifyHandler, RelayHandler, RoomHandler, WsCommonHandler,
};
use tokio::net::TcpListener;
use tokio::sync::watch;

/// Async readiness probe executed by `/readyz`.
pub type ReadyCheck =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send + Sync>;

const READY_TIMEOUT: Duration = Duration::from_secs(2);

/// The relay module and the source of the original access token, which the relay alone needs.
pub struct RelayOptions {
    pub module: Arc<RelayModule>,
    pub tokens: Arc<dyn CallerTokenSource>,
}

/// Ready modules and authenticator mounted into the HTTP router.
pub struct ServerOptions {
    pub authenticator: Arc<dyn Authenticator>,
    pub hello: Option<Arc<HelloModule>>,
    pub relay: Option<RelayOptions>,
    pub notify: Option<Arc<NotifyModule>>,
    pub room: Option<Arc<RoomModule>>,
    pub wscommon: Option<Arc<WsCommonModule>>,
    pub chat: Option<Arc<ChatModule>>,
    pub fast: Option<Arc<FastServer>>,
    pub ready: Option<ReadyCheck>,
}

impl ServerOptions {
    pub fn with_authenticator(authenticator: Arc<dyn Authenticator>) -> Self {
        Self {
            authenticator,
            hello: None,
            relay: None,
            notify: None,
            room: None,
            wscommon: None,
            chat: None,
            fast: None,
            ready: None,
        }
    }
}

/// Builds the HTTP router exposing `/healthz`, `/readyz`, `/draw/ws`, and all mounted Connect/gRPC
/// services both at the root (for Caddy `handle_path /api/rust/*` and direct gRPC peers) and under `/api`.
pub fn build_router(opts: ServerOptions) -> AxumRouter {
    let auth = AuthGuard::new(opts.authenticator);
    let mut rpc = ConnectRouter::new();

    if let Some(hello) = opts.hello {
        rpc = rpc.add_service(Arc::new(HelloHandler::new(auth.clone(), hello)));
    }
    if let Some(relay) = opts.relay {
        rpc = rpc.add_service(Arc::new(RelayHandler::new(
            auth.clone(),
            relay.module,
            relay.tokens,
        )));
    }
    if let Some(notify) = opts.notify {
        rpc = rpc.add_service(Arc::new(NotifyHandler::new(auth.clone(), notify)));
    }
    if let Some(room) = opts.room {
        rpc = rpc.add_service(Arc::new(RoomHandler::new(auth.clone(), room)));
    }
    if let Some(wscommon) = opts.wscommon {
        rpc = rpc.add_service(Arc::new(WsCommonHandler::new(auth.clone(), wscommon)));
    }
    if let Some(chat) = opts.chat {
        rpc = rpc.add_service(Arc::new(ChatHandler::new(auth.clone(), chat)));
    }
    if let Some(fast) = &opts.fast {
        rpc = rpc.add_service(Arc::new(FastEndpointsHandler::new(
            auth,
            fast.endpoints_service(),
        )));
    }

    let connect_svc = ConnectRpcService::new(rpc);
    let ready = opts.ready;

    let mut router = AxumRouter::new()
        .route("/healthz", get(|| async { StatusCode::OK }))
        .route(
            "/readyz",
            get(move || {
                let ready = ready.clone();
                async move { readyz(ready).await }
            }),
        );

    if let Some(fast) = opts.fast {
        let fast_root = Arc::clone(&fast);
        let fast_api = fast;
        router = router
            .route(
                "/draw/ws",
                get(move |headers: HeaderMap, ws: WebSocketUpgrade| async move {
                    fast_root.handle_ws_upgrade(&headers, ws)
                }),
            )
            .route(
                "/api/draw/ws",
                get(move |headers: HeaderMap, ws: WebSocketUpgrade| async move {
                    fast_api.handle_ws_upgrade(&headers, ws)
                }),
            );
    }

    router
        .nest_service("/api", connect_svc.clone())
        .fallback_service(connect_svc)
}

async fn readyz(check: Option<ReadyCheck>) -> impl IntoResponse {
    let Some(check) = check else {
        return (StatusCode::OK, "");
    };
    match tokio::time::timeout(READY_TIMEOUT, check()).await {
        Ok(Ok(())) => (StatusCode::OK, ""),
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "readiness check failed");
            (StatusCode::SERVICE_UNAVAILABLE, "not ready")
        }
        Err(_) => {
            tracing::warn!("readiness check timed out");
            (StatusCode::SERVICE_UNAVAILABLE, "not ready")
        }
    }
}

/// Serves an [`AxumRouter`] over both HTTP/1.1 (including WebSocket upgrades) and unencrypted
/// HTTP/2 (h2c) until `shutdown` becomes `true`.
pub async fn serve_h2c(
    listener: TcpListener,
    router: AxumRouter,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), std::io::Error> {
    let builder = Arc::new(AutoConnBuilder::new(TokioExecutor::new()));
    loop {
        tokio::select! {
            changed = wait_true(&mut shutdown) => {
                if changed {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (stream, _addr) = match accepted {
                    Ok(pair) => pair,
                    Err(err) => {
                        tracing::warn!(error = %err, "tcp accept error");
                        continue;
                    }
                };
                let _ = stream.set_nodelay(true);
                let builder = Arc::clone(&builder);
                let service = TowerToHyperService::new(router.clone());
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    if let Err(err) = builder.serve_connection_with_upgrades(io, service).await {
                        tracing::debug!(error = %err, "http connection closed");
                    }
                });
            }
        }
    }
    Ok(())
}

async fn wait_true(rx: &mut watch::Receiver<bool>) -> bool {
    if *rx.borrow() {
        return true;
    }
    while rx.changed().await.is_ok() {
        if *rx.borrow() {
            return true;
        }
    }
    true
}
