//! Adapter delivering domain events of `notify`, `room`, and `wscommon` through `dim-ws`,
//! and signing topic tickets via `dim-ws::TopicTicketIssuer`.

use std::error::Error as StdError;
use std::sync::Arc;

use async_trait::async_trait;
use buffa::MessageName;
use chrono::{DateTime, FixedOffset};
use dim_auth::UserId;
use dim_ws::{pack, Envelope, TopicTicketIssuer, WsPushClient};
use module_chat::{
    ChatError, DmNotice, DmNotifier, IssuedTicket as ChatTicket, LinePublisher, Message as ChatMessage,
    Room as ChatRoom, TicketIssuer as ChatTicketIssuer, EVENT_NAME as CHAT_EVENT,
    USER_EVENT_DM as CHAT_DM_EVENT,
};
use module_notify::{NotifyError, Toast, Toaster, EVENT_NAME as NOTIFY_EVENT};
use module_room::{
    IssuedTicket as RoomTicket, Notice, Publisher as RoomPublisher, RoomError,
    TicketIssuer as RoomTicketIssuer, EVENT_NAME as ROOM_EVENT,
};
use module_wscommon::{
    Echo, IssuedTicket as LabTicket, Pusher as WsCommonPusher, TicketIssuer as LabTicketIssuer,
    WsCommonError, EVENT_NAME as ECHO_EVENT,
};
use platform_session::SessionId;
use sandbox_proto::proto::sandbox::chat::v1::{
    ChatMessage as ProtoChatMessage, DmNotice as ProtoDmNotice,
};
use sandbox_proto::proto::sandbox::notify::v1::Toast as ProtoToast;
use sandbox_proto::proto::sandbox::wscommon::v1::EchoEvent as ProtoEchoEvent;

pub type BoxError = Box<dyn StdError + Send + Sync>;

/// Narrow transport port for `ws-common` push calls.
///
/// [`WsPushClient`] implements this trait; tests inject a fake transport.
#[async_trait]
pub trait PushTransport: Send + Sync + 'static {
    async fn send_to_user(
        &self,
        user_id: &str,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<bool, BoxError>;

    async fn publish_to_topic(
        &self,
        topic: &str,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<bool, BoxError>;

    async fn broadcast(
        &self,
        user_ids: Vec<String>,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<u32, BoxError>;
}

#[async_trait]
impl PushTransport for WsPushClient {
    async fn send_to_user(
        &self,
        user_id: &str,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<bool, BoxError> {
        self.send_envelope_to_user(user_id, event_name, envelope)
            .await
            .map_err(|e| Box::new(e) as BoxError)
    }

    async fn publish_to_topic(
        &self,
        topic: &str,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<bool, BoxError> {
        self.publish_envelope_to_topic(topic, event_name, envelope)
            .await
            .map_err(|e| Box::new(e) as BoxError)
    }

    async fn broadcast(
        &self,
        user_ids: Vec<String>,
        event_name: &str,
        envelope: Envelope,
    ) -> Result<u32, BoxError> {
        self.broadcast_envelope(&user_ids, event_name, envelope)
            .await
            .map_err(|e| Box::new(e) as BoxError)
    }
}

/// Implements the module push ports on top of any [`PushTransport`].
pub struct Pusher {
    transport: Arc<dyn PushTransport>,
}

impl Pusher {
    pub fn new(transport: Arc<dyn PushTransport>) -> Self {
        Self { transport }
    }
}

#[async_trait]
impl Toaster for Pusher {
    async fn send_toast(&self, user_id: &UserId, toast: Toast) -> Result<bool, NotifyError> {
        let wire = ProtoToast {
            text: toast.text,
            sent_at: buffa::MessageField::some(to_proto_timestamp(toast.sent_at)),
            ..Default::default()
        };
        let env = pack(ProtoToast::FULL_NAME, &wire).map_err(|e| NotifyError(Box::new(e)))?;
        self.transport
            .send_to_user(user_id.as_str(), NOTIFY_EVENT, env)
            .await
            .map_err(NotifyError)
    }
}

#[async_trait]
impl RoomPublisher for Pusher {
    async fn publish_notice(&self, topic: &str, notice: Notice) -> Result<bool, RoomError> {
        let wire = ProtoToast {
            text: notice.text,
            sent_at: buffa::MessageField::some(to_proto_timestamp(notice.sent_at)),
            ..Default::default()
        };
        let env =
            pack(ProtoToast::FULL_NAME, &wire).map_err(|e| RoomError::Unavailable(Box::new(e)))?;
        self.transport
            .publish_to_topic(topic, ROOM_EVENT, env)
            .await
            .map_err(RoomError::Unavailable)
    }
}

#[async_trait]
impl WsCommonPusher for Pusher {
    async fn send_echo(&self, user_id: &UserId, echo: Echo) -> Result<bool, WsCommonError> {
        let wire = to_proto_echo(echo);
        let env = pack(ProtoEchoEvent::FULL_NAME, &wire)
            .map_err(|e| WsCommonError::Unavailable(Box::new(e)))?;
        self.transport
            .send_to_user(user_id.as_str(), ECHO_EVENT, env)
            .await
            .map_err(WsCommonError::Unavailable)
    }

    async fn broadcast_echo(
        &self,
        user_ids: &[UserId],
        echo: Echo,
    ) -> Result<u32, WsCommonError> {
        let recipients: Vec<String> = user_ids.iter().map(|id| id.as_str().to_string()).collect();
        let wire = to_proto_echo(echo);
        let env = pack(ProtoEchoEvent::FULL_NAME, &wire)
            .map_err(|e| WsCommonError::Unavailable(Box::new(e)))?;
        self.transport
            .broadcast(recipients, ECHO_EVENT, env)
            .await
            .map_err(WsCommonError::Unavailable)
    }
}

#[async_trait]
impl LinePublisher for Pusher {
    async fn publish_line(&self, room: &ChatRoom, msg: &ChatMessage) -> Result<bool, BoxError> {
        let wire = adapter_chatwire::message(msg);
        let env = pack(ProtoChatMessage::FULL_NAME, &wire).map_err(|e| Box::new(e) as BoxError)?;
        self.transport
            .publish_to_topic(&room.private_topic(), CHAT_EVENT, env)
            .await
    }
}

#[async_trait]
impl DmNotifier for Pusher {
    async fn notify_dm(&self, user_id: &UserId, notice: DmNotice) -> Result<bool, BoxError> {
        let wire = adapter_chatwire::dm_notice(&notice);
        let env = pack(ProtoDmNotice::FULL_NAME, &wire).map_err(|e| Box::new(e) as BoxError)?;
        self.transport
            .send_to_user(user_id.as_str(), CHAT_DM_EVENT, env)
            .await
    }
}

/// Wraps [`dim_ws::TopicTicketIssuer`] to satisfy module ticket ports.
pub struct TicketSigner {
    issuer: TopicTicketIssuer,
}

impl TicketSigner {
    pub fn new(issuer: TopicTicketIssuer) -> Self {
        Self { issuer }
    }
}

impl RoomTicketIssuer for TicketSigner {
    fn issue(&self, session_id: &SessionId, topic: &str) -> Result<RoomTicket, RoomError> {
        let issued = self
            .issuer
            .issue(session_id.as_str(), topic)
            .map_err(|e| RoomError::Unavailable(Box::new(e)))?;
        let exp_unix = issued.exp_unix();
        Ok(RoomTicket {
            ticket: issued.into_bytes(),
            exp_unix,
        })
    }
}

impl LabTicketIssuer for TicketSigner {
    fn issue(&self, session_id: &SessionId, topic: &str) -> Result<LabTicket, WsCommonError> {
        let issued = self
            .issuer
            .issue(session_id.as_str(), topic)
            .map_err(|e| WsCommonError::Unavailable(Box::new(e)))?;
        let exp_unix = issued.exp_unix();
        Ok(LabTicket {
            ticket: issued.into_bytes(),
            exp_unix,
        })
    }
}

impl ChatTicketIssuer for TicketSigner {
    fn issue(&self, session_id: &SessionId, topic: &str) -> Result<ChatTicket, ChatError> {
        let issued = self
            .issuer
            .issue(session_id.as_str(), topic)
            .map_err(|e| ChatError::External(Box::new(e)))?;
        let exp_unix = issued.exp_unix();
        Ok(ChatTicket {
            ticket: issued.into_bytes(),
            exp_unix,
        })
    }
}

fn to_proto_echo(echo: Echo) -> ProtoEchoEvent {
    ProtoEchoEvent {
        text: echo.text,
        via: echo.via,
        sent_at: buffa::MessageField::some(to_proto_timestamp(echo.sent_at)),
        ..Default::default()
    }
}

pub fn to_proto_timestamp(dt: DateTime<FixedOffset>) -> buffa_types::google::protobuf::Timestamp {
    buffa_types::google::protobuf::Timestamp {
        seconds: dt.timestamp(),
        nanos: dt.timestamp_subsec_nanos() as i32,
        ..Default::default()
    }
}
