use std::sync::Arc;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use module_notify::NotifyModule;
use sandbox_proto::connect::sandbox::notify::v1::Notify;
use sandbox_proto::proto::sandbox::notify::v1::{SendToastRequest, SendToastResponse};

use crate::auth::AuthGuard;
use crate::errors;

pub struct NotifyHandler {
    auth: AuthGuard,
    module: Arc<NotifyModule>,
}

impl NotifyHandler {
    pub fn new(auth: AuthGuard, module: Arc<NotifyModule>) -> Self {
        Self { auth, module }
    }
}

impl Notify for NotifyHandler {
    async fn send_toast<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, SendToastRequest>,
    ) -> ServiceResult<SendToastResponse> {
        let caller = self.auth.authenticate(&ctx).await?;
        let delivered = self
            .module
            .send_toast(caller.user())
            .await
            .map_err(|err| {
                errors::unavailable("send toast", err, "notifications are unavailable")
            })?;
        Ok(Response::new(SendToastResponse {
            delivered,
            ..Default::default()
        }))
    }
}
