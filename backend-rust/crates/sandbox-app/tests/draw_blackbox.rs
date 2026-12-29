mod support;

use std::net::UdpSocket;
use std::sync::Arc;
use std::time::Duration;

use buffa::Message;
use connectrpc::ErrorCode;
use dim_fast::connect::dim::fast::v1::FastServiceClient;
use dim_fast::proto::dim::fast::v1::{
    AuthRequest, AuthResponse, AuthStatus, Envelope, GetEndpointsRequest, Ping, Pong, Reauth,
};
use dim_fast::{any_full_name, pack_any, Config as FastConfig, DevCertSet, FastServer, ServerOptions as FastOptions, PROTOCOL_VERSION};
use futures_util::{SinkExt, StreamExt};
use module_draw::{snapshot_budget, DrawModule, Room as DrawRoom};
use sandbox_api::FastTokenAuthenticator;
use sandbox_app::ServerOptions;
use sandbox_proto::proto::sandbox::draw::v1::{
    CommitStrokeCmd, JoinCmd, OnlineEvt, SnapshotEvt, StrokeCommittedEvt,
};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use wtransport::tls::Sha256Digest;

use support::{bearer_options, FakeSso, TestServer};

fn make_stroke(status: u8, id: u16, x: u16, y: u16) -> Vec<u8> {
    let mut raw = vec![0u8; 15];
    raw[0] = status;
    raw[1..3].copy_from_slice(&id.to_le_bytes());
    raw[5] = 4;
    raw[6] = 255;
    raw[9..11].copy_from_slice(&1u16.to_le_bytes());
    raw[11..13].copy_from_slice(&x.to_le_bytes());
    raw[13..15].copy_from_slice(&y.to_le_bytes());
    raw
}

fn ws_reliable_frame(payload: &[u8]) -> WsMessage {
    let mut buf = Vec::with_capacity(1 + payload.len());
    buf.push(0x00);
    buf.extend_from_slice(payload);
    WsMessage::Binary(buf.into())
}

fn ws_fast_frame(payload: &[u8]) -> WsMessage {
    let mut buf = Vec::with_capacity(1 + payload.len());
    buf.push(0x01);
    buf.extend_from_slice(payload);
    WsMessage::Binary(buf.into())
}

async fn ws_read_frame(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
) -> (u8, Vec<u8>) {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(3), ws.next())
            .await
            .expect("ws read timeout")
            .expect("ws stream open")
            .expect("ws ok");
        if let WsMessage::Binary(data) = msg {
            assert!(!data.is_empty());
            return (data[0], data[1..].to_vec());
        }
    }
}

async fn ws_connect_and_auth(ws_url: &str, token: &str) -> tokio_tungstenite::WebSocketStream<
    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
> {
    let (mut ws, _) = tokio_tungstenite::connect_async(ws_url).await.expect("ws connect");
    let auth = AuthRequest {
        protocol_version: PROTOCOL_VERSION,
        credentials: token.as_bytes().to_vec(),
        ..Default::default()
    };
    ws.send(ws_reliable_frame(&auth.encode_to_vec()))
        .await
        .expect("send auth");
    let (lane, body) = ws_read_frame(&mut ws).await;
    assert_eq!(lane, 0x00);
    let resp = AuthResponse::decode_from_slice(&body).expect("decode AuthResponse");
    assert_eq!(resp.status.as_known(), Some(AuthStatus::AUTH_STATUS_OK));
    ws
}

fn write_uvarint(buf: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        buf.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
    buf.push(v as u8);
}

async fn read_wt_frame(stream: &mut wtransport::RecvStream) -> Vec<u8> {
    let mut len: u64 = 0;
    let mut shift = 0u32;
    loop {
        let mut b = [0u8; 1];
        stream.read_exact(&mut b).await.expect("read varint");
        len |= ((b[0] & 0x7f) as u64) << shift;
        if b[0] & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    let mut payload = vec![0u8; len as usize];
    stream.read_exact(&mut payload).await.expect("read frame");
    payload
}

#[tokio::test]
async fn draw_board_works_over_websocket_and_webtransport_with_cert_pinning() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 19);
    let alice_tok = sso.token("k1", &k1, "alice");
    let bob_tok = sso.token("k1", &k1, "bob");

    let udp = UdpSocket::bind("127.0.0.1:0").expect("bind udp");
    let wt_addr = udp.local_addr().unwrap();
    let wt_url = format!("https://127.0.0.1:{}/draw/wt", wt_addr.port());

    let dev_certs = DevCertSet::new(None, vec!["127.0.0.1".into(), "localhost".into()]).unwrap();
    let tls_cfg = dev_certs.rustls_server_config().unwrap();
    let hashes_certs = Arc::clone(&dev_certs);

    let fast_cfg = FastConfig {
        public_websocket_url: "wss://sandbox.test/api/rust/draw/ws".into(),
        public_webtransport_url: wt_url.clone(),
        ..FastConfig::default()
    };
    let board = Arc::new(DrawModule::new(Arc::new(DrawRoom::new(snapshot_budget(
        fast_cfg.max_outbound_reliable,
    )))));
    let fast_server = FastServer::new(
        fast_cfg,
        FastOptions {
            authenticator: Arc::new(FastTokenAuthenticator::new(sso.verifier())),
            on_connect: adapter_fast::serve_draw(board),
            certificate_hashes: Some(Arc::new(move || hashes_certs.hashes())),
            now: None,
        },
    )
    .unwrap();

    let (wt_stop_tx, wt_stop_rx) = watch::channel(false);
    let wt_fast = Arc::clone(&fast_server);
    let wt_handle = tokio::spawn(async move {
        let _ = wt_fast
            .serve_webtransport_socket(udp, tls_cfg, "/draw/wt".into(), wt_stop_rx)
            .await;
    });

    let mut opts = ServerOptions::with_authenticator(sso.authenticator());
    opts.fast = Some(Arc::clone(&fast_server));
    let srv = TestServer::start(opts).await;

    // 1. GetEndpoints requires authentication and exposes URLs + dev_cert_sha256.
    let ep_client = FastServiceClient::new(srv.http_client(), srv.client_config());
    let unauth = ep_client
        .get_endpoints(GetEndpointsRequest::default())
        .await
        .expect_err("unauthenticated");
    assert_eq!(unauth.code, ErrorCode::Unauthenticated);

    let endpoints = ep_client
        .get_endpoints_with_options(
            GetEndpointsRequest::default(),
            bearer_options(&format!("Bearer {alice_tok}")),
        )
        .await
        .expect("get endpoints ok")
        .into_owned();
    assert_eq!(endpoints.websocket_url, "wss://sandbox.test/api/rust/draw/ws");
    assert_eq!(endpoints.webtransport_url, wt_url);
    assert_eq!(endpoints.dev_cert_sha256.len(), 2);
    assert_eq!(endpoints.dev_cert_sha256[0].len(), 32);

    // 2. Player A connects over WebSocket, sends Ping -> Pong, joins, and commits a stroke.
    let ws_url = format!("ws://{}/draw/ws", srv.addr);
    let mut ws_a = ws_connect_and_auth(&ws_url, &alice_tok).await;

    let ping_env = Envelope {
        request_id: 1,
        payload: Some(pack_any(&Ping::default())).into(),
        ..Default::default()
    };
    ws_a.send(ws_reliable_frame(&ping_env.encode_to_vec()))
        .await
        .unwrap();
    let (_, raw_pong) = ws_read_frame(&mut ws_a).await;
    let pong_env = Envelope::decode_from_slice(&raw_pong).unwrap();
    assert_eq!(pong_env.in_reply_to, 1);
    assert_eq!(any_full_name(&pong_env.payload), "dim.fast.v1.Pong");
    let _pong = Pong::decode_from_slice(&pong_env.payload.value).unwrap();

    let join_env = Envelope {
        request_id: 2,
        payload: Some(pack_any(&JoinCmd::default())).into(),
        ..Default::default()
    };
    ws_a.send(ws_reliable_frame(&join_env.encode_to_vec()))
        .await
        .unwrap();
    let (_, raw_snap) = ws_read_frame(&mut ws_a).await;
    let snap_env = Envelope::decode_from_slice(&raw_snap).unwrap();
    assert_eq!(snap_env.in_reply_to, 2);
    let snap_a = SnapshotEvt::decode_from_slice(&snap_env.payload.value).unwrap();
    assert_eq!(snap_a.online, 1);
    assert!(snap_a.strokes.is_empty());

    let full_stroke = make_stroke(3, 7, 100, 200);
    let commit_env = Envelope {
        request_id: 3,
        payload: Some(pack_any(&CommitStrokeCmd {
            stroke: full_stroke.clone(),
            ..Default::default()
        }))
        .into(),
        ..Default::default()
    };
    ws_a.send(ws_reliable_frame(&commit_env.encode_to_vec()))
        .await
        .unwrap();
    let (_, raw_commit) = ws_read_frame(&mut ws_a).await;
    let commit_reply = Envelope::decode_from_slice(&raw_commit).unwrap();
    assert_eq!(commit_reply.in_reply_to, 3);
    let committed = StrokeCommittedEvt::decode_from_slice(&commit_reply.payload.value).unwrap();
    assert_eq!(committed.player_id, snap_a.player_id);
    assert_eq!(committed.stroke, full_stroke);

    // 3. Player B connects over WebTransport pinning the SHA-256 hash from GetEndpoints!
    let mut hash_bytes = [0u8; 32];
    hash_bytes.copy_from_slice(&endpoints.dev_cert_sha256[0]);
    let wt_client_cfg = wtransport::ClientConfig::builder()
        .with_bind_default()
        .with_server_certificate_hashes([Sha256Digest::new(hash_bytes)])
        .build();
    let wt_endpoint = wtransport::Endpoint::client(wt_client_cfg).expect("wt client");
    let wt_conn = wt_endpoint.connect(&wt_url).await.expect("wt connect");

    let mut wt_send = wt_conn.open_uni().await.unwrap().await.unwrap();
    let mut auth_frame = Vec::new();
    let auth_bytes = AuthRequest {
        protocol_version: PROTOCOL_VERSION,
        credentials: bob_tok.as_bytes().to_vec(),
        ..Default::default()
    }
    .encode_to_vec();
    write_uvarint(&mut auth_frame, auth_bytes.len() as u64);
    auth_frame.extend_from_slice(&auth_bytes);
    wt_send.write_all(&auth_frame).await.unwrap();

    let mut wt_recv = wt_conn.accept_uni().await.unwrap();
    let auth_resp_bytes = read_wt_frame(&mut wt_recv).await;
    let auth_resp = AuthResponse::decode_from_slice(&auth_resp_bytes).unwrap();
    assert_eq!(auth_resp.status.as_known(), Some(AuthStatus::AUTH_STATUS_OK));

    // Player B joins over WebTransport and receives the snapshot with Player A's committed stroke.
    let join_b = Envelope {
        request_id: 10,
        payload: Some(pack_any(&JoinCmd::default())).into(),
        ..Default::default()
    }
    .encode_to_vec();
    let mut join_frame = Vec::new();
    write_uvarint(&mut join_frame, join_b.len() as u64);
    join_frame.extend_from_slice(&join_b);
    wt_send.write_all(&join_frame).await.unwrap();

    let snap_b_raw = read_wt_frame(&mut wt_recv).await;
    let snap_b_env = Envelope::decode_from_slice(&snap_b_raw).unwrap();
    assert_eq!(snap_b_env.in_reply_to, 10);
    let snap_b = SnapshotEvt::decode_from_slice(&snap_b_env.payload.value).unwrap();
    assert_eq!(snap_b.online, 2);
    assert_eq!(snap_b.strokes, vec![full_stroke]);

    // Player A receives OnlineEvt(2) on WebSocket.
    let (_, raw_online) = ws_read_frame(&mut ws_a).await;
    let online_env = Envelope::decode_from_slice(&raw_online).unwrap();
    let online_evt = OnlineEvt::decode_from_slice(&online_env.payload.value).unwrap();
    assert_eq!(online_evt.count, 2);

    // Player A sends a fast-lane draft stroke over WS; Player B receives it as a WebTransport datagram!
    let draft = make_stroke(1, 9, 50, 60);
    ws_a.send(ws_fast_frame(&draft)).await.unwrap();
    let dgram = tokio::time::timeout(Duration::from_secs(3), wt_conn.receive_datagram())
        .await
        .expect("wt datagram timeout")
        .expect("wt datagram ok");
    let relayed_player = u16::from_le_bytes([dgram[0], dgram[1]]);
    assert_eq!(relayed_player, snap_a.player_id as u16);
    assert_eq!(&dgram[2..], draft.as_slice());

    let _ = wt_stop_tx.send(true);
    fast_server.close();
    let _ = tokio::time::timeout(Duration::from_secs(2), wt_handle).await;
}

/// The socket lives as long as its token: a fresh token sent in time keeps it, and without one it closes.
#[tokio::test]
async fn draw_socket_ends_with_its_token_unless_renewed() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 19);

    let fast_cfg = FastConfig {
        public_websocket_url: "wss://sandbox.test/api/rust/draw/ws".into(),
        ..FastConfig::default()
    };
    let board = Arc::new(DrawModule::new(Arc::new(DrawRoom::new(snapshot_budget(
        fast_cfg.max_outbound_reliable,
    )))));
    let fast_server = FastServer::new(
        fast_cfg,
        FastOptions {
            authenticator: Arc::new(FastTokenAuthenticator::new(sso.verifier())),
            on_connect: adapter_fast::serve_draw(board),
            certificate_hashes: None,
            now: None,
        },
    )
    .unwrap();
    let mut opts = ServerOptions::with_authenticator(sso.authenticator());
    opts.fast = Some(Arc::clone(&fast_server));
    let srv = TestServer::start(opts).await;
    let ws_url = format!("ws://{}/draw/ws", srv.addr);

    let mut renewed = ws_connect_and_auth(&ws_url, &sso.token_valid_for("k1", &k1, "alice", 2)).await;
    let reauth = Envelope {
        request_id: 0,
        payload: Some(pack_any(&Reauth {
            credentials: sso.token("k1", &k1, "alice").into_bytes(),
            ..Default::default()
        }))
        .into(),
        ..Default::default()
    };
    renewed
        .send(ws_reliable_frame(&reauth.encode_to_vec()))
        .await
        .unwrap();

    let mut expiring = ws_connect_and_auth(&ws_url, &sso.token_valid_for("k1", &k1, "bob", 2)).await;

    // Past the expiry of the first tokens (at most two seconds).
    tokio::time::sleep(Duration::from_millis(3000)).await;

    let closed = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match expiring.next().await {
                None | Some(Err(_)) | Some(Ok(WsMessage::Close(_))) => return,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert!(closed.is_ok(), "the socket outlived its token");

    let join_env = Envelope {
        request_id: 2,
        payload: Some(pack_any(&JoinCmd::default())).into(),
        ..Default::default()
    };
    renewed
        .send(ws_reliable_frame(&join_env.encode_to_vec()))
        .await
        .unwrap();
    let (_, raw_snap) = ws_read_frame(&mut renewed).await;
    assert_eq!(Envelope::decode_from_slice(&raw_snap).unwrap().in_reply_to, 2);

    fast_server.close();
}

/// A renewal may move the end of a connection, never its owner.
#[tokio::test]
async fn draw_socket_closes_on_renewal_of_another_user() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 23);

    let fast_cfg = FastConfig {
        public_websocket_url: "wss://sandbox.test/api/rust/draw/ws".into(),
        ..FastConfig::default()
    };
    let board = Arc::new(DrawModule::new(Arc::new(DrawRoom::new(snapshot_budget(
        fast_cfg.max_outbound_reliable,
    )))));
    let fast_server = FastServer::new(
        fast_cfg,
        FastOptions {
            authenticator: Arc::new(FastTokenAuthenticator::new(sso.verifier())),
            on_connect: adapter_fast::serve_draw(board),
            certificate_hashes: None,
            now: None,
        },
    )
    .unwrap();
    let mut opts = ServerOptions::with_authenticator(sso.authenticator());
    opts.fast = Some(Arc::clone(&fast_server));
    let srv = TestServer::start(opts).await;

    let ws_url = format!("ws://{}/draw/ws", srv.addr);
    let mut socket = ws_connect_and_auth(&ws_url, &sso.token("k1", &k1, "alice")).await;
    let reauth = Envelope {
        request_id: 0,
        payload: Some(pack_any(&Reauth {
            credentials: sso.token("k1", &k1, "mallory").into_bytes(),
            ..Default::default()
        }))
        .into(),
        ..Default::default()
    };
    socket
        .send(ws_reliable_frame(&reauth.encode_to_vec()))
        .await
        .unwrap();

    let closed = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match socket.next().await {
                None | Some(Err(_)) | Some(Ok(WsMessage::Close(_))) => return,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert!(closed.is_ok(), "a renewal for another user kept the socket open");

    fast_server.close();
}
