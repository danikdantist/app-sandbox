use std::sync::Arc;

use connectrpc::{ConnectError, ErrorCode, RequestContext, Response, ServiceRequest, ServiceResult};
use module_room::{RoomError, RoomModule};
use sandbox_proto::connect::sandbox::room::v1::Room;
use sandbox_proto::proto::sandbox::room::v1::{
    AuthorizeTopicRequest, AuthorizeTopicResponse, PublishDemoRequest, PublishDemoResponse,
};

use crate::auth::AuthGuard;
use crate::errors;

pub struct RoomHandler {
    auth: AuthGuard,
    module: Arc<RoomModule>,
}

impl RoomHandler {
    pub fn new(auth: AuthGuard, module: Arc<RoomModule>) -> Self {
        Self { auth, module }
    }
}

fn map_room_error(op: &'static str, err: RoomError) -> ConnectError {
    match err {
        RoomError::BadInput(_) => ConnectError::new(ErrorCode::InvalidArgument, err.to_string()),
        RoomError::ForbiddenTopic => {
            ConnectError::new(ErrorCode::PermissionDenied, err.to_string())
        }
        RoomError::Unavailable(_) => errors::unavailable(op, err, "ws-common is unavailable"),
    }
}

impl Room for RoomHandler {
    async fn authorize_topic<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, AuthorizeTopicRequest>,
    ) -> ServiceResult<AuthorizeTopicResponse> {
        self.auth.authenticate(&ctx).await?;
        let issued = self
            .module
            .authorize_topic(request.topic, request.session_id)
            .map_err(|err| map_room_error("authorize room topic", err))?;
        Ok(Response::new(AuthorizeTopicResponse {
            ticket: issued.ticket,
            exp_unix: issued.exp_unix,
            ..Default::default()
        }))
    }

    async fn publish_demo<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, PublishDemoRequest>,
    ) -> ServiceResult<PublishDemoResponse> {
        self.auth.authenticate(&ctx).await?;
        let delivered = self
            .module
            .publish_demo()
            .await
            .map_err(|err| map_room_error("publish demo room", err))?;
        Ok(Response::new(PublishDemoResponse {
            delivered,
            ..Default::default()
        }))
    }

    async fn publish_lobby<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, PublishDemoRequest>,
    ) -> ServiceResult<PublishDemoResponse> {
        self.auth.authenticate(&ctx).await?;
        let delivered = self
            .module
            .publish_lobby()
            .await
            .map_err(|err| map_room_error("publish demo lobby", err))?;
        Ok(Response::new(PublishDemoResponse {
            delivered,
            ..Default::default()
        }))
    }
}
