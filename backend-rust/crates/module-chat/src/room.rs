//! Chat conversation (`Room`) entity covering both open rooms and 1:1 DMs.

use chrono::{DateTime, Utc};
use dim_auth::UserId;

use crate::values::{RoomId, Title};
use crate::ChatError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomKind {
    Room,
    Dm,
}

impl RoomKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            RoomKind::Room => "room",
            RoomKind::Dm => "dm",
        }
    }

    pub fn parse_stored(raw: &str) -> Result<Self, ChatError> {
        match raw {
            "room" => Ok(RoomKind::Room),
            "dm" => Ok(RoomKind::Dm),
            other => Err(ChatError::Store(format!("unknown room kind: {other}").into())),
        }
    }
}

/// Canonical ordered set of DM participants.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Members(Vec<UserId>);

impl Members {
    pub fn new(members: Vec<UserId>) -> Self {
        Self(members)
    }

    pub fn as_slice(&self) -> &[UserId] {
        &self.0
    }

    pub fn contains(&self, id: &UserId) -> bool {
        self.0.iter().any(|m| m == id)
    }

    pub fn other(&self, viewer: &UserId) -> Option<&UserId> {
        self.0.iter().find(|m| *m != viewer)
    }

    pub fn except(&self, id: &UserId) -> Vec<UserId> {
        self.0.iter().filter(|m| *m != id).cloned().collect()
    }
}

/// One open room or one 1:1 DM conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    id: RoomId,
    kind: RoomKind,
    title: Option<Title>,
    pair_key: Option<String>,
    created_by: UserId,
    created_at: DateTime<Utc>,
    members: Members,
}

impl Room {
    pub fn new_room(
        id: RoomId,
        title: Title,
        created_by: UserId,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            kind: RoomKind::Room,
            title: Some(title),
            pair_key: None,
            created_by,
            created_at,
            members: Members::default(),
        }
    }

    /// Builds a DM between two distinct users with canonical pair key and member order.
    pub fn new_dm(
        id: RoomId,
        a: UserId,
        b: UserId,
        created_at: DateTime<Utc>,
    ) -> Result<Self, ChatError> {
        if a == b {
            return Err(ChatError::BadInput(
                "a DM needs two different users".into(),
            ));
        }
        let (low, high) = if a.as_str() <= b.as_str() {
            (a.clone(), b)
        } else {
            (b, a.clone())
        };
        let pair_key = format!("{}_{}", low.as_str(), high.as_str());
        Ok(Self {
            id,
            kind: RoomKind::Dm,
            title: None,
            pair_key: Some(pair_key),
            created_by: a,
            created_at,
            members: Members::new(vec![low, high]),
        })
    }

    /// Reconstructs a room loaded from storage.
    pub fn restore(
        id: RoomId,
        kind: RoomKind,
        title: Option<Title>,
        pair_key: Option<String>,
        created_by: UserId,
        created_at: DateTime<Utc>,
        members: Members,
    ) -> Self {
        Self {
            id,
            kind,
            title,
            pair_key,
            created_by,
            created_at,
            members,
        }
    }

    pub fn with_members(&self, members: Members) -> Self {
        let mut copy = self.clone();
        copy.members = members;
        copy
    }

    pub fn id(&self) -> &RoomId {
        &self.id
    }

    pub fn kind(&self) -> RoomKind {
        self.kind
    }

    pub fn title(&self) -> Option<&Title> {
        self.title.as_ref()
    }

    pub fn pair_key(&self) -> Option<&str> {
        self.pair_key.as_deref()
    }

    pub fn created_by(&self) -> &UserId {
        &self.created_by
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn members(&self) -> &Members {
        &self.members
    }

    pub fn is_dm(&self) -> bool {
        self.kind == RoomKind::Dm
    }

    pub fn admits(&self, kind: RoomKind) -> bool {
        self.kind == kind
    }

    /// Reports whether `user_id` may read and write this conversation.
    pub fn open_to(&self, user_id: &UserId) -> bool {
        if !self.is_dm() {
            return true;
        }
        self.members.contains(user_id)
    }

    pub fn other_member(&self, viewer_id: &UserId) -> Option<&UserId> {
        self.members.other(viewer_id)
    }

    pub fn recipients_except(&self, author_id: &UserId) -> Vec<UserId> {
        self.members.except(author_id)
    }
}
