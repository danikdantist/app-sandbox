//! Maps `module-chat` domain values to the protobuf messages of `sandbox.chat.v1`.
//!
//! This crate is the sole owner of the chat wire mapping; both `adapter-push` and `sandbox-api`
//! call here so field conversions never drift apart.

use buffa::{EnumValue, MessageField};
use buffa_types::google::protobuf::Timestamp;
use chrono::{DateTime, Utc};
use dim_auth::UserId;
use module_chat::{DmNotice, Message, Profile, Room};
use sandbox_proto::proto::sandbox::chat::v1::{
    ChatMessage as ProtoChatMessage, Conversation as ProtoConversation, DmNotice as ProtoDmNotice,
    Profile as ProtoProfile, RoomKind as ProtoRoomKind,
};

pub fn profile(p: &Profile) -> ProtoProfile {
    ProtoProfile {
        user_id: p.user_id().as_str().to_string(),
        nickname: p
            .nickname()
            .map(|n| n.as_str().to_string())
            .unwrap_or_default(),
        ..Default::default()
    }
}

pub fn conversation(r: &Room, viewer_id: &UserId) -> ProtoConversation {
    let mut out = ProtoConversation {
        id: r.id().as_str().to_string(),
        private_topic: r.private_topic(),
        presence_topic: r.presence_topic(),
        ..Default::default()
    };
    if r.is_dm() {
        out.kind = EnumValue::from(ProtoRoomKind::ROOM_KIND_DM);
        out.other_user_id = r
            .other_member(viewer_id)
            .map(|id| id.as_str().to_string())
            .unwrap_or_default();
    } else {
        out.kind = EnumValue::from(ProtoRoomKind::ROOM_KIND_ROOM);
        out.title = r
            .title()
            .map(|t| t.as_str().to_string())
            .unwrap_or_default();
    }
    out
}

pub fn message(m: &Message) -> ProtoChatMessage {
    ProtoChatMessage {
        id: m.id().as_str().to_string(),
        room_id: m.room_id().as_str().to_string(),
        author_id: m.author_id().as_str().to_string(),
        body: m.body().as_str().to_string(),
        sent_at: MessageField::some(to_timestamp(m.created_at())),
        ..Default::default()
    }
}

pub fn dm_notice(n: &DmNotice) -> ProtoDmNotice {
    ProtoDmNotice {
        room_id: n.room_id.as_str().to_string(),
        from_user_id: n.from_user_id.as_str().to_string(),
        display_name: n.display_name.as_str().to_string(),
        preview: n.preview.clone(),
        sent_at: MessageField::some(to_timestamp(n.sent_at)),
        ..Default::default()
    }
}

fn to_timestamp(dt: DateTime<Utc>) -> Timestamp {
    Timestamp {
        seconds: dt.timestamp(),
        nanos: dt.timestamp_subsec_nanos() as i32,
        ..Default::default()
    }
}
