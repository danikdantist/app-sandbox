mod support;

use std::sync::Arc;
use std::time::Duration;

use adapter_push::{Pusher, TicketSigner};
use connectrpc::ErrorCode;
use dim_ws::{unpack, TopicTicketIssuer};
use module_chat::{ChatModule, MemoryChatStore};
use sandbox_app::ServerOptions;
use sandbox_proto::connect::sandbox::chat::v1::ChatClient;
use sandbox_proto::proto::sandbox::chat::v1::{
    AuthorizeTopicRequest, ChatMessage as ProtoChatMessage, CreateRoomRequest,
    DmNotice as ProtoDmNotice, GetProfileRequest, GetProfilesRequest, ListDmsRequest,
    ListMessagesRequest, ListRoomsRequest, OpenDmRequest, SendMessageRequest, SetNicknameRequest,
};

use support::{bearer_options, FakePush, FakeSso, PushCall, TestServer};

#[tokio::test]
async fn chat_end_to_end_rooms_dms_nicknames_and_errors() {
    let sso = FakeSso::new();
    let k1 = sso.publish("k1", 11);
    let alice_auth = format!("Bearer {}", sso.token("k1", &k1, "alice"));
    let bob_auth = format!("Bearer {}", sso.token("k1", &k1, "bob"));
    let carol_auth = format!("Bearer {}", sso.token("k1", &k1, "carol"));

    let push = FakePush::new();
    let pusher = Arc::new(Pusher::new(push.clone()));
    let issuer = TopicTicketIssuer::new("app-sandbox", b"chat-secret", Duration::from_secs(60));
    let signer = Arc::new(TicketSigner::new(issuer.clone()));
    let store = Arc::new(MemoryChatStore::new());

    let chat = Arc::new(ChatModule::new(
        store,
        signer,
        pusher.clone(),
        Some(pusher),
        None,
        None,
    ));

    let mut opts = ServerOptions::with_authenticator(sso.authenticator());
    opts.chat = Some(chat);
    let srv = TestServer::start(opts).await;
    let client = ChatClient::new(srv.http_client(), srv.client_config());

    // 1. Profile starts without nickname; sending a message is refused with FailedPrecondition.
    let prof = client
        .get_profile_with_options(GetProfileRequest::default(), bearer_options(&alice_auth))
        .await
        .unwrap();
    assert_eq!(prof.view().profile.nickname, "");

    let room = client
        .create_room_with_options(
            CreateRoomRequest {
                title: "  Rust Lounge ".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap()
        .into_owned()
        .room
        .into_option()
        .unwrap();
    assert_eq!(room.title, "Rust Lounge");

    let err = client
        .send_message_with_options(
            SendMessageRequest {
                room_id: room.id.clone(),
                body: "hello".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .expect_err("nickname required");
    assert_eq!(err.code, ErrorCode::FailedPrecondition);

    // 2. Set nickname and send a message into the open room.
    client
        .set_nickname_with_options(
            SetNicknameRequest {
                nickname: "Alice".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap();

    let sent = client
        .send_message_with_options(
            SendMessageRequest {
                room_id: room.id.clone(),
                body: "Привет из Rust".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap()
        .into_owned();
    assert!(sent.delivered);
    assert_eq!(sent.message.body, "Привет из Rust");

    // 3. Publish failure after storage succeeds still returns Ok(delivered = false).
    *push.fail.lock().unwrap() = true;
    let stored_only = client
        .send_message_with_options(
            SendMessageRequest {
                room_id: room.id.clone(),
                body: "Stored despite push outage".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap()
        .into_owned();
    assert!(!stored_only.delivered);
    *push.fail.lock().unwrap() = false;

    let rooms = client
        .list_rooms_with_options(ListRoomsRequest::default(), bearer_options(&bob_auth))
        .await
        .unwrap()
        .into_owned()
        .rooms;
    assert_eq!(rooms.len(), 1);

    let history = client
        .list_messages_with_options(
            ListMessagesRequest {
                room_id: room.id.clone(),
                ..Default::default()
            },
            bearer_options(&bob_auth),
        )
        .await
        .unwrap()
        .into_owned()
        .messages;
    assert_eq!(history.len(), 2);

    // 4. Open DM alice <-> bob; carol cannot read or authorize it.
    let dm = client
        .open_dm_with_options(
            OpenDmRequest {
                other_user_id: "bob".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap()
        .into_owned()
        .dm
        .into_option()
        .unwrap();
    assert_eq!(dm.other_user_id, "bob");

    let bob_dms = client
        .list_dms_with_options(ListDmsRequest::default(), bearer_options(&bob_auth))
        .await
        .unwrap()
        .into_owned()
        .dms;
    assert_eq!(bob_dms.len(), 1);
    assert_eq!(bob_dms[0].other_user_id, "alice");

    // Carol cannot read DM history or authorize its topic.
    let err = client
        .list_messages_with_options(
            ListMessagesRequest {
                room_id: dm.id.clone(),
                ..Default::default()
            },
            bearer_options(&carol_auth),
        )
        .await
        .expect_err("carol forbidden");
    assert_eq!(err.code, ErrorCode::PermissionDenied);

    let err = client
        .authorize_topic_with_options(
            AuthorizeTopicRequest {
                topic: dm.private_topic.clone(),
                session_id: "sess-carol".into(),
                ..Default::default()
            },
            bearer_options(&carol_auth),
        )
        .await
        .expect_err("carol forbidden topic");
    assert_eq!(err.code, ErrorCode::PermissionDenied);

    // Alice authorizes DM topic and sends a DM (triggers both room publish and DmNotice to bob).
    let ticket_resp = client
        .authorize_topic_with_options(
            AuthorizeTopicRequest {
                topic: dm.private_topic.clone(),
                session_id: "sess-alice".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap();
    issuer
        .verify(ticket_resp.view().ticket, "sess-alice", &dm.private_topic)
        .expect("dm ticket valid");

    client
        .send_message_with_options(
            SendMessageRequest {
                room_id: dm.id.clone(),
                body: "Secret hi".into(),
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap();

    // 5. GetProfiles preserves order, deduplicates, drops blanks, and enforces the 100-id cap.
    let profiles = client
        .get_profiles_with_options(
            GetProfilesRequest {
                user_ids: vec!["bob".into(), "".into(), "alice".into(), "bob".into()],
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .unwrap()
        .into_owned()
        .profiles;
    assert_eq!(profiles.len(), 2);
    assert_eq!(profiles[0].user_id, "bob");
    assert_eq!(profiles[0].nickname, "");
    assert_eq!(profiles[1].user_id, "alice");
    assert_eq!(profiles[1].nickname, "Alice");

    let too_many: Vec<String> = (0..101).map(|i| format!("u-{i}")).collect();
    let err = client
        .get_profiles_with_options(
            GetProfilesRequest {
                user_ids: too_many,
                ..Default::default()
            },
            bearer_options(&alice_auth),
        )
        .await
        .expect_err("cap exceeded");
    assert_eq!(err.code, ErrorCode::InvalidArgument);

    // Inspect push calls: room publish, dm publish, and DmNotice to bob.
    let calls = push.calls();
    assert_eq!(calls.len(), 3);
    match &calls[0] {
        PushCall::ToTopic {
            topic,
            event,
            envelope,
        } => {
            assert_eq!(topic, &room.private_topic);
            assert_eq!(event, "message");
            let msg: ProtoChatMessage = unpack("sandbox.chat.v1.ChatMessage", envelope).unwrap();
            assert_eq!(msg.body, "Привет из Rust");
        }
        other => panic!("unexpected call[0]: {other:?}"),
    }
    match &calls[2] {
        PushCall::ToUser {
            user_id,
            event,
            envelope,
        } => {
            assert_eq!(user_id, "bob");
            assert_eq!(event, "chat_dm");
            let notice: ProtoDmNotice = unpack("sandbox.chat.v1.DmNotice", envelope).unwrap();
            assert_eq!(notice.display_name, "Alice");
            assert_eq!(notice.preview, "Secret hi");
        }
        other => panic!("unexpected call[2]: {other:?}"),
    }
}
