//! In-memory [`ChatStore`] for fast unit, contract, and blackbox tests.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use dim_auth::UserId;

use crate::message::Message;
use crate::ports::{ChatError, ChatStore};
use crate::room::Room;
use crate::values::{Cursor, Nickname, RoomId};

#[derive(Default)]
struct State {
    rooms: Vec<Room>,
    messages: Vec<Message>,
    nicknames: HashMap<UserId, Nickname>,
}

#[derive(Default)]
pub struct MemoryChatStore {
    state: Mutex<State>,
}

impl MemoryChatStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl ChatStore for MemoryChatStore {
    async fn list_rooms(&self) -> Result<Vec<Room>, ChatError> {
        let guard = self.state.lock().unwrap();
        let mut out: Vec<Room> = guard
            .rooms
            .iter()
            .filter(|r| !r.is_dm())
            .cloned()
            .collect();
        out.sort_by_key(|r| r.created_at());
        Ok(out)
    }

    async fn create_room(&self, room: &Room) -> Result<(), ChatError> {
        let mut guard = self.state.lock().unwrap();
        if guard.rooms.iter().any(|r| r.id() == room.id()) {
            return Err(ChatError::Store("duplicate room id".into()));
        }
        guard.rooms.push(room.clone());
        Ok(())
    }

    async fn list_dms(&self, user_id: &UserId) -> Result<Vec<Room>, ChatError> {
        let guard = self.state.lock().unwrap();
        let mut out: Vec<Room> = guard
            .rooms
            .iter()
            .filter(|r| r.is_dm() && r.open_to(user_id))
            .cloned()
            .collect();
        out.sort_by_key(|r| r.created_at());
        Ok(out)
    }

    async fn find_dm_by_pair(&self, pair_key: &str) -> Result<Room, ChatError> {
        let guard = self.state.lock().unwrap();
        guard
            .rooms
            .iter()
            .find(|r| r.is_dm() && r.pair_key() == Some(pair_key))
            .cloned()
            .ok_or(ChatError::NotFound)
    }

    async fn create_dm(&self, room: &Room) -> Result<(), ChatError> {
        let mut guard = self.state.lock().unwrap();
        if guard
            .rooms
            .iter()
            .any(|r| r.is_dm() && r.pair_key() == room.pair_key())
        {
            return Err(ChatError::Store("duplicate dm pair_key".into()));
        }
        guard.rooms.push(room.clone());
        Ok(())
    }

    async fn get_room(&self, id: &RoomId) -> Result<Room, ChatError> {
        let guard = self.state.lock().unwrap();
        guard
            .rooms
            .iter()
            .find(|r| r.id() == id)
            .cloned()
            .ok_or(ChatError::NotFound)
    }

    async fn insert_message(&self, msg: &Message) -> Result<(), ChatError> {
        let mut guard = self.state.lock().unwrap();
        guard.messages.push(msg.clone());
        Ok(())
    }

    async fn list_messages(
        &self,
        room_id: &RoomId,
        before: &Cursor,
        limit: usize,
    ) -> Result<Vec<Message>, ChatError> {
        let limit = if limit == 0 { 50 } else { limit };
        let guard = self.state.lock().unwrap();

        let anchor = if let Some(before_id) = before.before() {
            match guard
                .messages
                .iter()
                .find(|m| m.room_id() == room_id && m.id() == before_id)
            {
                Some(m) => Some((m.created_at(), m.id().as_str().to_string())),
                None => return Ok(Vec::new()),
            }
        } else {
            None
        };

        let mut filtered: Vec<Message> = guard
            .messages
            .iter()
            .filter(|m| m.room_id() == room_id)
            .filter(|m| match &anchor {
                Some((ts, id)) => (m.created_at(), m.id().as_str()) < (*ts, id.as_str()),
                None => true,
            })
            .cloned()
            .collect();

        // Sort newest-first, take `limit`, then reverse to return oldest-first (matches Postgres).
        filtered.sort_by(|a, b| {
            b.created_at()
                .cmp(&a.created_at())
                .then_with(|| b.id().cmp(a.id()))
        });
        filtered.truncate(limit);
        filtered.reverse();
        Ok(filtered)
    }

    async fn nicknames(&self, user_ids: &[UserId]) -> Result<HashMap<UserId, Nickname>, ChatError> {
        let guard = self.state.lock().unwrap();
        let mut out = HashMap::with_capacity(user_ids.len());
        for uid in user_ids {
            if let Some(nick) = guard.nicknames.get(uid) {
                out.insert(uid.clone(), nick.clone());
            }
        }
        Ok(out)
    }

    async fn set_nickname(&self, user_id: &UserId, nickname: &Nickname) -> Result<(), ChatError> {
        let mut guard = self.state.lock().unwrap();
        guard.nicknames.insert(user_id.clone(), nickname.clone());
        Ok(())
    }
}
