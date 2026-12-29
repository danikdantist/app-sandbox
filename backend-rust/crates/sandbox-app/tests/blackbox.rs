mod support;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adapter_peer::PeerClient;
use adapter_push::{Pusher, TicketSigner};
use connectrpc::client::CallOptions;
use connectrpc::ErrorCode;
use dim_auth::{AuthError, UserId};
use dim_ws::{unpack, TopicTicketIssuer};
use module_hello::HelloModule;
use module_notify::NotifyModule;
use module_relay::RelayModule;
use module_room::{RoomModule, DEMO_TOPIC, PRESENCE_TOPIC, PUBLIC_LOBBY};
use module_wscommon::{WsCommonModule, LAB_TOPIC};
use platform_delegation::Link;
use sandbox_app::{ReadyCheck, RelayOptions, ServerOptions};
use sandbox_proto::connect::sandbox::hello::v1::HelloClient;
use sandbox_proto::connect::sandbox::notify::v1::NotifyClient;
use sandbox_proto::connect::sandbox::relay::v1::RelayClient;
use sandbox_proto::connect::sandbox::room::v1::RoomClient;
use sandbox_proto::connect::sandbox::wscommon::v1::WsCommonClient;
use sandbox_proto::proto::sandbox::hello::v1::GreetRequest;
use sandbox_proto::proto::sandbox::notify::v1::{SendToastRequest, Toast as ProtoToast};
use sandbox_proto::proto::sandbox::relay::v1::AskPeerRequest;
use sandbox_proto::proto::sandbox::room::v1::{AuthorizeTopicRequest, PublishDemoRequest};
use sandbox_proto::proto::sandbox::wscommon::v1::{
    AuthorizeLabRequest, EchoEvent as ProtoEchoEvent, EchoManyRequest, EchoRequest,
};

use support::{bearer_options, fixed_now, mint_jwt, FakePush, FakeSso, PushCall, TestServer, AUDIENCE, CLIENT_ID, ISSUER};

#[tokio::test]
async fn hello_accepts_valid_token_and_picks_up_rotated_key() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 1);
    let hello = Arc::new(HelloModule::new("Rust", Some(Arc::new(fixed_now))).unwrap());
    let srv = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: Some(hello),
        relay: None,
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: None,
    })
    .await;

    let client = HelloClient::new(srv.http_client(), srv.client_config());
    let tok1 = sso.token("k1", &k1, "user-1");
    let resp = client
        .greet_with_options(GreetRequest::default(), bearer_options(&format!("Bearer {tok1}")))
        .await
        .expect("greet ok");
    assert_eq!(resp.view().message, "Привет, я Rust, сейчас 10:00:07");

    // Key rotation: publish k2 and immediately verify a token signed by k2.
    let k2 = sso.publish("k2", 2);
    let tok2 = sso.token("k2", &k2, "user-1");
    let resp2 = client
        .greet_with_options(GreetRequest::default(), bearer_options(&format!("Bearer {tok2}")))
        .await
        .expect("greet after key rotation ok");
    assert_eq!(resp2.view().message, "Привет, я Rust, сейчас 10:00:07");
}

#[tokio::test]
async fn hello_rejects_bad_tokens_and_reports_sso_unavailable() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 1);
    let other_key = p256::ecdsa::SigningKey::from_bytes(&[7u8; 32].into()).unwrap();
    let hello = Arc::new(HelloModule::new("Rust", Some(Arc::new(fixed_now))).unwrap());
    let srv = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: Some(hello),
        relay: None,
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: None,
    })
    .await;

    let client = HelloClient::new(srv.http_client(), srv.client_config());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    let bad_headers = [
        ("missing", String::new()),
        ("not bearer", "Basic abc".into()),
        ("empty bearer", "Bearer ".into()),
        ("garbage", "Bearer not.a.jwt".into()),
        (
            "wrong audience",
            format!("Bearer {}", mint_jwt("k1", &k1, ISSUER, "api://other", CLIENT_ID, "u1", now + 60)),
        ),
        (
            "wrong client",
            format!("Bearer {}", mint_jwt("k1", &k1, ISSUER, AUDIENCE, "app-other", "u1", now + 60)),
        ),
        (
            "wrong issuer",
            format!("Bearer {}", mint_jwt("k1", &k1, "https://evil.test", AUDIENCE, CLIENT_ID, "u1", now + 60)),
        ),
        (
            "expired",
            format!("Bearer {}", mint_jwt("k1", &k1, ISSUER, AUDIENCE, CLIENT_ID, "u1", now - 60)),
        ),
        (
            "unknown kid",
            format!("Bearer {}", mint_jwt("missing", &k1, ISSUER, AUDIENCE, CLIENT_ID, "u1", now + 60)),
        ),
        (
            "forged signature",
            format!("Bearer {}", mint_jwt("k1", &other_key, ISSUER, AUDIENCE, CLIENT_ID, "u1", now + 60)),
        ),
    ];

    for (name, header) in bad_headers {
        let err = client
            .greet_with_options(GreetRequest::default(), bearer_options(&header))
            .await
            .expect_err(name);
        assert_eq!(err.code, ErrorCode::Unauthenticated, "case {name}");
        assert_eq!(err.message.as_deref(), Some("authentication failed"), "case {name}");
    }

    // When SSO becomes unreachable for an unknown kid, the API answers Unavailable.
    let sso_down = FakeSso::new();
    let down_key = sso_down.publish("k1", 3);
    let valid_token = sso_down.token("k1", &down_key, "user-1");
    sso_down.set_unavailable(true);

    let srv_down = TestServer::start(ServerOptions {
        authenticator: sso_down.authenticator(),
        hello: Some(Arc::new(HelloModule::new("Rust", None).unwrap())),
        relay: None,
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: None,
    })
    .await;
    let down_client = HelloClient::new(srv_down.http_client(), srv_down.client_config());
    let err = down_client
        .greet_with_options(
            GreetRequest::default(),
            bearer_options(&format!("Bearer {valid_token}")),
        )
        .await
        .expect_err("sso unavailable");
    assert_eq!(err.code, ErrorCode::Unavailable);
    assert_eq!(err.message.as_deref(), Some("authentication service is unavailable"));
}

#[tokio::test]
async fn relay_calls_peer_over_h2c_grpc_and_forwards_token() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 5);
    let token = sso.token("k1", &k1, "alice");

    // Simulated sibling Go backend serving Hello.Greet over h2c gRPC.
    let peer_srv = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: Some(Arc::new(HelloModule::new("Go", Some(Arc::new(fixed_now))).unwrap())),
        relay: None,
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: None,
    })
    .await;

    let peers = Link::new();
    let peer_client = Arc::new(PeerClient::new(&peer_srv.base_url, peers.clone()).unwrap());
    let relay = Arc::new(RelayModule::new("Rust", "Go", peer_client).unwrap());
    let srv = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: None,
        relay: Some(RelayOptions { module: relay, callers: sso.linked_authenticator(peers) }),
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: None,
    })
    .await;

    let client = RelayClient::new(srv.http_client(), srv.client_config());
    let resp = client
        .ask_peer_with_options(
            AskPeerRequest::default(),
            bearer_options(&format!("Bearer {token}")),
        )
        .await
        .expect("ask_peer ok");
    assert_eq!(resp.view().peer_message, "Привет, я Go, сейчас 10:00:07");
    assert_eq!(
        resp.view().message,
        "Привет, я Rust, который попросил Go: Привет, я Go, сейчас 10:00:07"
    );

    // Disabled peer returns Unavailable.
    let no_peer = Arc::new(PeerClient::new("", Link::new()).unwrap());
    let relay_no_peer = Arc::new(RelayModule::new("Rust", "Go", no_peer).unwrap());
    let srv_no_peer = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: None,
        relay: Some(RelayOptions { module: relay_no_peer, callers: sso.authenticator() }),
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: None,
    })
    .await;
    let client_no_peer = RelayClient::new(srv_no_peer.http_client(), srv_no_peer.client_config());
    let err = client_no_peer
        .ask_peer_with_options(
            AskPeerRequest::default(),
            bearer_options(&format!("Bearer {token}")),
        )
        .await
        .expect_err("peer missing");
    assert_eq!(err.code, ErrorCode::Unavailable);
}

#[tokio::test]
async fn notify_room_and_wscommon_endpoints() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 9);
    let token = sso.token("k1", &k1, "alice");
    let auth_header = format!("Bearer {token}");

    let push = FakePush::new();
    let pusher = Arc::new(Pusher::new(push.clone()));
    let issuer = TopicTicketIssuer::new("app-sandbox", b"super-secret", Duration::from_secs(60));
    let signer = Arc::new(TicketSigner::new(issuer.clone()));

    let notify = Arc::new(NotifyModule::new(pusher.clone(), Some(Arc::new(fixed_now))));
    let room = Arc::new(RoomModule::new(
        signer.clone(),
        pusher.clone(),
        Some(Arc::new(fixed_now)),
    ));
    let wscommon = Arc::new(WsCommonModule::new(
        pusher,
        signer,
        "Rust",
        Some(Arc::new(fixed_now)),
    ));

    let srv = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: None,
        relay: None,
        notify: Some(notify),
        room: Some(room),
        wscommon: Some(wscommon),
        chat: None,
        fast: None,
        ready: None,
    })
    .await;

    // 1. Notify.SendToast
    let notify_client = NotifyClient::new(srv.http_client(), srv.client_config());
    let resp = notify_client
        .send_toast_with_options(SendToastRequest::default(), bearer_options(&auth_header))
        .await
        .expect("send_toast ok");
    assert!(resp.view().delivered);

    // 2. Room.AuthorizeTopic + PublishDemo + PublishLobby
    let room_client = RoomClient::new(srv.http_client(), srv.client_config());
    let auth_resp = room_client
        .authorize_topic_with_options(
            AuthorizeTopicRequest {
                topic: DEMO_TOPIC.to_string(),
                session_id: "sess-1".to_string(),
                ..Default::default()
            },
            bearer_options(&auth_header),
        )
        .await
        .expect("authorize demo");
    issuer
        .verify(auth_resp.view().ticket, "sess-1", DEMO_TOPIC)
        .expect("ticket verifies");

    let auth_presence = room_client
        .authorize_topic_with_options(
            AuthorizeTopicRequest {
                topic: PRESENCE_TOPIC.to_string(),
                session_id: "sess-1".to_string(),
                ..Default::default()
            },
            bearer_options(&auth_header),
        )
        .await
        .expect("authorize presence");
    issuer
        .verify(auth_presence.view().ticket, "sess-1", PRESENCE_TOPIC)
        .expect("presence ticket verifies");

    let err = room_client
        .authorize_topic_with_options(
            AuthorizeTopicRequest {
                topic: "private:sandbox:other".to_string(),
                session_id: "sess-1".to_string(),
                ..Default::default()
            },
            bearer_options(&auth_header),
        )
        .await
        .expect_err("forbidden topic");
    assert_eq!(err.code, ErrorCode::PermissionDenied);

    let err = room_client
        .authorize_topic_with_options(
            AuthorizeTopicRequest {
                topic: DEMO_TOPIC.to_string(),
                session_id: "   ".to_string(),
                ..Default::default()
            },
            bearer_options(&auth_header),
        )
        .await
        .expect_err("blank session");
    assert_eq!(err.code, ErrorCode::InvalidArgument);

    room_client
        .publish_demo_with_options(PublishDemoRequest::default(), bearer_options(&auth_header))
        .await
        .expect("publish_demo");
    room_client
        .publish_lobby_with_options(PublishDemoRequest::default(), bearer_options(&auth_header))
        .await
        .expect("publish_lobby");

    // 3. WsCommon.Echo + EchoMany + AuthorizeLab
    let wsc_client = WsCommonClient::new(srv.http_client(), srv.client_config());
    let echo_resp = wsc_client
        .echo_with_options(EchoRequest::default(), bearer_options(&auth_header))
        .await
        .expect("echo");
    assert!(echo_resp.view().delivered);

    let many_resp = wsc_client
        .echo_many_with_options(
            EchoManyRequest {
                user_ids: vec!["alice".into(), "bob".into()],
                ..Default::default()
            },
            bearer_options(&auth_header),
        )
        .await
        .expect("echo_many");
    assert_eq!(many_resp.view().delivered_users, 2);

    // Blank user_id in EchoMany refuses the whole request without sending.
    let before = push.calls().len();
    let err = wsc_client
        .echo_many_with_options(
            EchoManyRequest {
                user_ids: vec!["alice".into(), "  ".into()],
                ..Default::default()
            },
            bearer_options(&auth_header),
        )
        .await
        .expect_err("blank user_id");
    assert_eq!(err.code, ErrorCode::InvalidArgument);
    assert_eq!(push.calls().len(), before);

    let lab_resp = wsc_client
        .authorize_lab_with_options(
            AuthorizeLabRequest {
                session_id: "sess-2".to_string(),
                ..Default::default()
            },
            bearer_options(&auth_header),
        )
        .await
        .expect("authorize_lab");
    issuer
        .verify(lab_resp.view().ticket, "sess-2", LAB_TOPIC)
        .expect("lab ticket verifies");

    // Inspect recorded push payloads.
    let calls = push.calls();
    assert_eq!(calls.len(), 5);
    match &calls[0] {
        PushCall::ToUser {
            user_id,
            event,
            envelope,
        } => {
            assert_eq!(user_id, "alice");
            assert_eq!(event, "notify");
            let toast: ProtoToast = unpack("sandbox.notify.v1.Toast", envelope).unwrap();
            assert_eq!(toast.text, "Привет, я пришёл из WS (10:00:07)");
        }
        other => panic!("unexpected call[0]: {other:?}"),
    }
    match &calls[1] {
        PushCall::ToTopic { topic, event, .. } => {
            assert_eq!(topic, DEMO_TOPIC);
            assert_eq!(event, "room");
        }
        other => panic!("unexpected call[1]: {other:?}"),
    }
    match &calls[2] {
        PushCall::ToTopic { topic, event, .. } => {
            assert_eq!(topic, PUBLIC_LOBBY);
            assert_eq!(event, "room");
        }
        other => panic!("unexpected call[2]: {other:?}"),
    }
    match &calls[3] {
        PushCall::ToUser {
            user_id,
            event,
            envelope,
        } => {
            assert_eq!(user_id, "alice");
            assert_eq!(event, "echo");
            let echo: ProtoEchoEvent = unpack("sandbox.wscommon.v1.EchoEvent", envelope).unwrap();
            assert_eq!(echo.via, "Rust");
            assert_eq!(echo.text, "Эхо через Rust (10:00:07)");
        }
        other => panic!("unexpected call[3]: {other:?}"),
    }
    match &calls[4] {
        PushCall::Broadcast {
            user_ids,
            event,
            envelope,
        } => {
            assert_eq!(user_ids, &vec!["alice".to_string(), "bob".to_string()]);
            assert_eq!(event, "echo");
            let echo: ProtoEchoEvent = unpack("sandbox.wscommon.v1.EchoEvent", envelope).unwrap();
            assert_eq!(echo.via, "Rust");
            assert_eq!(echo.text, "Эхо всем на странице через Rust (10:00:07)");
        }
        other => panic!("unexpected call[4]: {other:?}"),
    }
}

/// Signs a request in with the name of the user in a header, without keys or tokens.
struct UserHeader;

#[async_trait::async_trait]
impl sandbox_api::Authenticator for UserHeader {
    async fn authenticate(&self, headers: &http::HeaderMap) -> Result<UserId, AuthError> {
        let name = headers.get("x-test-user").and_then(|name| name.to_str().ok());
        UserId::parse(name.unwrap_or_default()).map_err(|_| AuthError::Malformed)
    }
}

/// The handlers know only the `Authenticator`, so any way to sign in works.
#[tokio::test]
async fn handlers_work_with_any_authenticator() {
    let push = FakePush::new();
    let mut opts = ServerOptions::with_authenticator(Arc::new(UserHeader));
    opts.notify = Some(Arc::new(NotifyModule::new(Arc::new(Pusher::new(push.clone())), None)));
    let srv = TestServer::start(opts).await;
    let client = NotifyClient::new(srv.http_client(), srv.client_config());

    let as_alice = CallOptions::default().with_header("x-test-user", "alice");
    client.send_toast_with_options(SendToastRequest::default(), as_alice).await.expect("signed in");
    let calls = push.calls();
    assert!(matches!(&calls[..], [PushCall::ToUser { user_id, .. }] if user_id == "alice"), "{calls:?}");

    let err = client.send_toast(SendToastRequest::default()).await.expect_err("nobody signed in");
    assert_eq!(err.code, ErrorCode::Unauthenticated);
    assert_eq!(err.message.as_deref(), Some("authentication failed"));
}

#[tokio::test]
async fn healthz_and_readyz_probes() {
    let sso = FakeSso::new();
    let failing: ReadyCheck = Arc::new(|| Box::pin(async { Err("db down".to_string()) }));
    let srv = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: None,
        relay: None,
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: Some(failing),
    })
    .await;

    let http = reqwest::Client::new();
    let h = http
        .get(format!("{}/healthz", srv.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(h.status(), 200);

    let r = http
        .get(format!("{}/readyz", srv.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 503);

    let ok_ready: ReadyCheck = Arc::new(|| Box::pin(async { Ok(()) }));
    let srv_ok = TestServer::start(ServerOptions {
        authenticator: sso.authenticator(),
        hello: None,
        relay: None,
        notify: None,
        room: None,
        wscommon: None,
        chat: None,
        fast: None,
        ready: Some(ok_ready),
    })
    .await;
    let r_ok = http
        .get(format!("{}/readyz", srv_ok.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(r_ok.status(), 200);
}
