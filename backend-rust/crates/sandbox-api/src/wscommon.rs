use std::sync::Arc;

use connectrpc::{ConnectError, ErrorCode, RequestContext, Response, ServiceRequest, ServiceResult};
use module_wscommon::{WsCommonError, WsCommonModule};
use sandbox_proto::connect::sandbox::wscommon::v1::WsCommon;
use sandbox_proto::proto::sandbox::wscommon::v1::{
    AuthorizeLabRequest, AuthorizeLabResponse, EchoManyRequest, EchoManyResponse, EchoRequest,
    EchoResponse,
};

use crate::auth::AuthGuard;
use crate::errors;

pub struct WsCommonHandler {
    auth: AuthGuard,
    module: Arc<WsCommonModule>,
}

impl WsCommonHandler {
    pub fn new(auth: AuthGuard, module: Arc<WsCommonModule>) -> Self {
        Self { auth, module }
    }
}

fn map_wscommon_error(op: &'static str, err: WsCommonError) -> ConnectError {
    match err {
        WsCommonError::BadInput(_) => {
            ConnectError::new(ErrorCode::InvalidArgument, err.to_string())
        }
        WsCommonError::Unavailable(_) => errors::unavailable(op, err, "ws-common is unavailable"),
    }
}

impl WsCommon for WsCommonHandler {
    async fn echo<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, EchoRequest>,
    ) -> ServiceResult<EchoResponse> {
        let caller = self.auth.authenticate(&ctx).await?;
        let delivered = self
            .module
            .echo(caller.user())
            .await
            .map_err(|err| map_wscommon_error("wscommon echo", err))?;
        Ok(Response::new(EchoResponse {
            delivered,
            ..Default::default()
        }))
    }

    async fn echo_many<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, EchoManyRequest>,
    ) -> ServiceResult<EchoManyResponse> {
        self.auth.authenticate(&ctx).await?;
        let user_ids: Vec<String> = request.user_ids.iter().map(|s| (*s).to_string()).collect();
        let delivered_users = self
            .module
            .echo_many(&user_ids)
            .await
            .map_err(|err| map_wscommon_error("wscommon echo many", err))?;
        Ok(Response::new(EchoManyResponse {
            delivered_users,
            ..Default::default()
        }))
    }

    async fn authorize_lab<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, AuthorizeLabRequest>,
    ) -> ServiceResult<AuthorizeLabResponse> {
        self.auth.authenticate(&ctx).await?;
        let issued = self
            .module
            .authorize_lab(request.session_id)
            .map_err(|err| map_wscommon_error("wscommon authorize lab", err))?;
        Ok(Response::new(AuthorizeLabResponse {
            ticket: issued.ticket,
            exp_unix: issued.exp_unix,
            ..Default::default()
        }))
    }
}
