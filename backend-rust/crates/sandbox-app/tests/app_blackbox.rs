//! The other tests build their own verifier. This one runs the application as `main` does, so it notices when the
//! composition root accepts tokens it should not.

mod support;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use buffa::Message;
use connectrpc::client::{ClientConfig, HttpClient};
use connectrpc::ErrorCode;
use dim_auth::JwksSource;
use dim_fast::proto::dim::fast::v1::{AuthRequest, AuthResponse, AuthStatus};
use dim_fast::PROTOCOL_VERSION;
use futures_util::{SinkExt, StreamExt};
use sandbox_app::{App, Config};
use sandbox_proto::connect::sandbox::hello::v1::HelloClient;
use sandbox_proto::proto::sandbox::hello::v1::GreetRequest;
use serde_json::json;
use sqlx::{Connection, PgConnection};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use support::{bearer_options, mint_jwt, FakeSso, ISSUER};

#[tokio::test]
async fn the_running_sandbox_accepts_only_its_own_tokens_when_db_configured() {
    let Ok(admin_url) = std::env::var("SANDBOX_TEST_DATABASE_URL") else {
        return;
    };
    let name = format!("sandbox_test_root_{}", std::process::id());
    let mut database_url = reqwest::Url::parse(&admin_url).unwrap();
    database_url.set_path(&name);
    let mut admin = PgConnection::connect(&admin_url).await.unwrap();
    sqlx::query(&format!("CREATE DATABASE {name}")).execute(&mut admin).await.unwrap();

    // In its own task, so that a failed assertion also drops the database.
    let local = tokio::task::LocalSet::new();
    let check = local.spawn_local(verify_running_sandbox(database_url.to_string()));
    let result = local.run_until(check).await;
    sqlx::query(&format!("DROP DATABASE {name} WITH (FORCE)")).execute(&mut admin).await.unwrap();
    result.unwrap();
}

async fn verify_running_sandbox(database_url: String) {
    let sso = FakeSso::new();
    let key = sso.publish("k1", 21);
    let jwks_url = serve_jwks(&sso).await;
    let address = {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        free.local_addr().unwrap().to_string()
    };
    let cfg = Config::from_lookup(|name| {
        let value = match name {
            "SANDBOX_LISTEN" => &address,
            "SSO_ISSUER" => ISSUER,
            "SSO_JWKS_URL" => &jwks_url,
            "WS_COMMON_GRPC_URL" => "http://127.0.0.1:1",
            "WS_TOPIC_HMAC_SECRET" => "secret",
            "SANDBOX_DATABASE_URL" => &database_url,
            "SANDBOX_WT_LISTEN" => "",
            _ => return None,
        };
        Some(value.to_owned())
    })
    .unwrap();
    let app = App::build(cfg).await.unwrap();
    let (stop, stopped) = watch::channel(false);
    let running = tokio::task::spawn_local(app.run(stopped));
    while tokio::net::TcpStream::connect(&address).await.is_err() {
        assert!(!running.is_finished(), "the sandbox stopped");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let hello = HelloClient::new(
        HttpClient::plaintext(),
        ClientConfig::new(format!("http://{address}").parse().unwrap()),
    );
    let expires = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64 + 60;
    for (case, audience, client_id, accepted) in [
        ("own token", "api://app-sandbox", "app-sandbox", true),
        ("another client", "api://app-sandbox", "app-other", false),
        ("another audience", "api://ws", "app-sandbox", false),
    ] {
        let token = mint_jwt("k1", &key, ISSUER, audience, client_id, "alice", expires);
        let answer = hello
            .greet_with_options(GreetRequest::default(), bearer_options(&format!("Bearer {token}")))
            .await;
        let refusal = answer.err().map(|error| error.code);
        assert_eq!(refusal, (!accepted).then_some(ErrorCode::Unauthenticated), "API: {case}");

        let status = board_status(&format!("ws://{address}/draw/ws"), &token).await;
        let wanted = if accepted {
            AuthStatus::AUTH_STATUS_OK
        } else {
            AuthStatus::AUTH_STATUS_UNAUTHENTICATED
        };
        assert_eq!(status, Some(wanted), "drawing board: {case}");
    }

    stop.send(true).unwrap();
    running.await.unwrap().unwrap();
}

/// Publishes the keys of the fake SSO over HTTP and returns the address of the key set.
async fn serve_jwks(sso: &FakeSso) -> String {
    let keys: Vec<_> = sso
        .fetch()
        .await
        .unwrap()
        .into_iter()
        .map(|k| json!({ "kid": k.kid, "kty": k.kty, "crv": k.crv, "x": k.x, "y": k.y, "alg": k.alg, "use": k.key_use }))
        .collect();
    let body = json!({ "keys": keys }).to_string();
    let router = axum::Router::new().route("/jwks", axum::routing::get(move || async move { body }));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (keep_running, stopped) = watch::channel(false);
    tokio::spawn(async move {
        let _keep_running = keep_running;
        sandbox_app::serve_h2c(listener, router, stopped).await
    });
    format!("http://{address}/jwks")
}

/// Signs in to the drawing board over its WebSocket and returns the answer.
async fn board_status(url: &str, token: &str) -> Option<AuthStatus> {
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let request = AuthRequest {
        protocol_version: PROTOCOL_VERSION,
        credentials: token.as_bytes().to_vec(),
        ..Default::default()
    };
    let mut frame = vec![0x00];
    frame.extend(request.encode_to_vec());
    socket.send(WsMessage::Binary(frame.into())).await.unwrap();
    let answer = tokio::time::timeout(Duration::from_secs(5), socket.next()).await.unwrap().unwrap().unwrap();
    AuthResponse::decode_from_slice(&answer.into_data()[1..]).unwrap().status.as_known()
}
