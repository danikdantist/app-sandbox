use std::sync::Arc;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use module_hello::HelloModule;
use sandbox_proto::connect::sandbox::hello::v1::Hello;
use sandbox_proto::proto::sandbox::hello::v1::{GreetRequest, GreetResponse};

use crate::auth::AuthGuard;

pub struct HelloHandler {
    auth: AuthGuard,
    module: Arc<HelloModule>,
}

impl HelloHandler {
    pub fn new(auth: AuthGuard, module: Arc<HelloModule>) -> Self {
        Self { auth, module }
    }
}

impl Hello for HelloHandler {
    async fn greet<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, GreetRequest>,
    ) -> ServiceResult<GreetResponse> {
        self.auth.authenticate(&ctx).await?;
        Ok(Response::new(GreetResponse {
            message: self.module.greet(),
            ..Default::default()
        }))
    }
}
