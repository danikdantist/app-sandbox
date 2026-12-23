//! Chat-owned user profile (nickname separate from SSO identity).

use dim_auth::UserId;

use crate::values::Nickname;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    user_id: UserId,
    nickname: Option<Nickname>,
}

impl Profile {
    pub fn new(user_id: UserId, nickname: Option<Nickname>) -> Self {
        Self { user_id, nickname }
    }

    pub fn user_id(&self) -> &UserId {
        &self.user_id
    }

    pub fn nickname(&self) -> Option<&Nickname> {
        self.nickname.as_ref()
    }

    pub fn has_nickname(&self) -> bool {
        self.nickname.is_some()
    }
}
