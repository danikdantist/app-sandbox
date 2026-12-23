//! Helpers mapping internal module errors into safe Connect error responses.
//!
//! Unexpected infrastructure errors are logged with their cause, while the browser only receives
//! a short static message and an appropriate Connect code.

use std::fmt::Display;

use connectrpc::{ConnectError, ErrorCode};

pub fn unavailable(op: &'static str, err: impl Display, public_text: &'static str) -> ConnectError {
    tracing::error!(op, error = %err, "dependency unavailable");
    ConnectError::new(ErrorCode::Unavailable, public_text)
}

pub fn internal(op: &'static str, err: impl Display, public_text: &'static str) -> ConnectError {
    tracing::error!(op, error = %err, "internal failure");
    ConnectError::new(ErrorCode::Internal, public_text)
}
