//! Thin Connect/gRPC transport handlers mapping wire requests to pure domain modules.
#![allow(refining_impl_trait, clippy::needless_lifetimes)]

pub mod auth;
pub mod bearer;
pub mod chat;
pub mod errors;
pub mod fast;
pub mod hello;
pub mod notify;
pub mod relay;
pub mod room;
pub mod wscommon;

pub use auth::{AuthGuard, Authenticator};
pub use bearer::BearerAuthenticator;
pub use chat::ChatHandler;
pub use fast::{FastEndpointsHandler, FastTokenAuthenticator};
pub use hello::HelloHandler;
pub use notify::NotifyHandler;
pub use relay::{CallerTokenSource, RelayHandler};
pub use room::RoomHandler;
pub use wscommon::WsCommonHandler;
