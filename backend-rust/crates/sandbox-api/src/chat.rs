use std::sync::Arc;

use buffa::MessageField;
use connectrpc::{ConnectError, ErrorCode, RequestContext, Response, ServiceRequest, ServiceResult};
use module_chat::{ChatError, ChatModule};
use sandbox_proto::connect::sandbox::chat::v1::Chat;
use sandbox_proto::proto::sandbox::chat::v1::{
    AuthorizeTopicRequest, AuthorizeTopicResponse, CreateRoomRequest, CreateRoomResponse,
    GetProfileRequest, GetProfileResponse, GetProfilesRequest, GetProfilesResponse,
    ListDmsRequest, ListDmsResponse, ListMessagesRequest, ListMessagesResponse, ListRoomsRequest,
    ListRoomsResponse, OpenDmRequest, OpenDmResponse, SendMessageRequest, SendMessageResponse,
    SetNicknameRequest, SetNicknameResponse,
};

use crate::auth::AuthGuard;
use crate::errors;

pub struct ChatHandler {
    auth: AuthGuard,
    module: Arc<ChatModule>,
}

impl ChatHandler {
    pub fn new(auth: AuthGuard, module: Arc<ChatModule>) -> Self {
        Self { auth, module }
    }
}

fn map_chat_error(op: &'static str, err: ChatError) -> ConnectError {
    match err {
        ChatError::BadInput(_) => ConnectError::new(ErrorCode::InvalidArgument, err.to_string()),
        ChatError::NicknameRequired => {
            ConnectError::new(ErrorCode::FailedPrecondition, err.to_string())
        }
        ChatError::NotFound => ConnectError::new(ErrorCode::NotFound, err.to_string()),
        ChatError::Forbidden | ChatError::ForbiddenTopic => {
            ConnectError::new(ErrorCode::PermissionDenied, err.to_string())
        }
        ChatError::Store(_) | ChatError::External(_) => {
            errors::internal(op, err, "chat request failed")
        }
    }
}

impl Chat for ChatHandler {
    async fn list_rooms<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, ListRoomsRequest>,
    ) -> ServiceResult<ListRoomsResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let rooms = self
            .module
            .list_rooms()
            .await
            .map_err(|err| map_chat_error("list rooms", err))?;
        let out = rooms
            .iter()
            .map(|r| adapter_chatwire::conversation(r, &call.user_id))
            .collect();
        Ok(Response::new(ListRoomsResponse {
            rooms: out,
            ..Default::default()
        }))
    }

    async fn create_room<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateRoomRequest>,
    ) -> ServiceResult<CreateRoomResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let room = self
            .module
            .create_room(&call.user_id, request.title)
            .await
            .map_err(|err| map_chat_error("create room", err))?;
        Ok(Response::new(CreateRoomResponse {
            room: MessageField::some(adapter_chatwire::conversation(&room, &call.user_id)),
            ..Default::default()
        }))
    }

    async fn list_dms<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, ListDmsRequest>,
    ) -> ServiceResult<ListDmsResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let dms = self
            .module
            .list_dms(&call.user_id)
            .await
            .map_err(|err| map_chat_error("list dms", err))?;
        let out = dms
            .iter()
            .map(|r| adapter_chatwire::conversation(r, &call.user_id))
            .collect();
        Ok(Response::new(ListDmsResponse {
            dms: out,
            ..Default::default()
        }))
    }

    async fn open_dm<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, OpenDmRequest>,
    ) -> ServiceResult<OpenDmResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let dm = self
            .module
            .open_dm(&call.user_id, request.other_user_id)
            .await
            .map_err(|err| map_chat_error("open dm", err))?;
        Ok(Response::new(OpenDmResponse {
            dm: MessageField::some(adapter_chatwire::conversation(&dm, &call.user_id)),
            ..Default::default()
        }))
    }

    async fn authorize_topic<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, AuthorizeTopicRequest>,
    ) -> ServiceResult<AuthorizeTopicResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let issued = self
            .module
            .authorize_topic(&call.user_id, request.topic, request.session_id)
            .await
            .map_err(|err| map_chat_error("authorize chat topic", err))?;
        Ok(Response::new(AuthorizeTopicResponse {
            ticket: issued.ticket,
            exp_unix: issued.exp_unix,
            ..Default::default()
        }))
    }

    async fn list_messages<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListMessagesRequest>,
    ) -> ServiceResult<ListMessagesResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let msgs = self
            .module
            .list_messages(
                &call.user_id,
                request.room_id,
                request.before_id,
                request.limit,
            )
            .await
            .map_err(|err| map_chat_error("list messages", err))?;
        let out = msgs.iter().map(adapter_chatwire::message).collect();
        Ok(Response::new(ListMessagesResponse {
            messages: out,
            ..Default::default()
        }))
    }

    async fn send_message<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, SendMessageRequest>,
    ) -> ServiceResult<SendMessageResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let (msg, delivered) = self
            .module
            .send_message(&call.user_id, request.room_id, request.body)
            .await
            .map_err(|err| map_chat_error("send message", err))?;
        Ok(Response::new(SendMessageResponse {
            message: MessageField::some(adapter_chatwire::message(&msg)),
            delivered,
            ..Default::default()
        }))
    }

    async fn get_profile<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, GetProfileRequest>,
    ) -> ServiceResult<GetProfileResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let profile = self
            .module
            .get_profile(&call.user_id)
            .await
            .map_err(|err| map_chat_error("get chat profile", err))?;
        Ok(Response::new(GetProfileResponse {
            profile: MessageField::some(adapter_chatwire::profile(&profile)),
            ..Default::default()
        }))
    }

    async fn set_nickname<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, SetNicknameRequest>,
    ) -> ServiceResult<SetNicknameResponse> {
        let call = self.auth.authenticate(&ctx).await?;
        let profile = self
            .module
            .set_nickname(&call.user_id, request.nickname)
            .await
            .map_err(|err| map_chat_error("set chat nickname", err))?;
        Ok(Response::new(SetNicknameResponse {
            profile: MessageField::some(adapter_chatwire::profile(&profile)),
            ..Default::default()
        }))
    }

    async fn get_profiles<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, GetProfilesRequest>,
    ) -> ServiceResult<GetProfilesResponse> {
        self.auth.authenticate(&ctx).await?;
        let ids: Vec<String> = request.user_ids.iter().map(|s| (*s).to_string()).collect();
        let profiles = self
            .module
            .profiles(&ids)
            .await
            .map_err(|err| map_chat_error("get chat profiles", err))?;
        let out = profiles.iter().map(adapter_chatwire::profile).collect();
        Ok(Response::new(GetProfilesResponse {
            profiles: out,
            ..Default::default()
        }))
    }
}
