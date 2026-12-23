//! Shared drawing board room: players, bounded stroke history, and ordered delivery.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use crate::events::{
    DrawEvent, OnlineChanged, Snapshot, StrokeCommitted, REJECT_INVALID_STROKE, REJECT_NOT_JOINED,
    REJECT_STROKE_TOO_LARGE,
};
use crate::outbox::Outbox;
use crate::stroke::StrokePacket;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// Wire overhead added per stroke in a `SnapshotEvt` (protobuf tag + varint length).
/// Verified by `adapter-fast` tests against actual protobuf encoding.
pub const STROKE_OVERHEAD: usize = 4;

/// Maximum total bytes of strokes kept for a board given the transport's reliable message limit.
pub fn snapshot_budget(max_reliable: usize) -> usize {
    max_reliable / 8 * 7
}

/// One connected player as seen by the drawing room.
pub trait Peer: Send + Sync + 'static {
    fn id(&self) -> &str;
    /// Sends an event on the reliable lane. Called only from the player's own outbox task.
    fn emit(&self, evt: DrawEvent) -> BoxFuture<()>;
    /// Sends a raw payload on the best-effort fast lane without waiting.
    fn send_fast(&self, payload: Vec<u8>);
    /// Closes the connection of a player that cannot keep up.
    fn close(&self);
}

/// Answers the command that triggered a room operation, preserving FIFO order with room events.
pub trait Replier: Send + Sync + 'static {
    fn reply(&self, evt: DrawEvent) -> BoxFuture<()>;
    fn reject(&self, code: &'static str, message: String) -> BoxFuture<()>;
}

struct Member {
    peer: Arc<dyn Peer>,
    player_id: u16,
    outbox: Outbox,
}

struct RoomState {
    members: HashMap<String, Member>,
    last_player: u16,
    strokes: Vec<Vec<u8>>,
    stored_bytes: usize,
}

/// Shared drawing board holding all connected players and bounded stroke history.
pub struct Room {
    max_bytes: usize,
    state: Mutex<RoomState>,
}

impl Room {
    pub fn new(max_snapshot_bytes: usize) -> Self {
        Self {
            max_bytes: max_snapshot_bytes,
            state: Mutex::new(RoomState {
                members: HashMap::new(),
                last_player: 0,
                strokes: Vec::new(),
                stored_bytes: 0,
            }),
        }
    }

    pub fn online(&self) -> usize {
        self.state.lock().unwrap().members.len()
    }

    /// Adds `peer` to the board and queues the initial [`Snapshot`] as the reply.
    pub fn join(&self, peer: Arc<dyn Peer>, reply: Arc<dyn Replier>) {
        let mut st = self.state.lock().unwrap();
        let peer_id = peer.id().to_string();
        let is_new = !st.members.contains_key(&peer_id);
        let player_id = if is_new {
            let pid = next_player_id(&mut st);
            st.members.insert(
                peer_id.clone(),
                Member {
                    peer: Arc::clone(&peer),
                    player_id: pid,
                    outbox: Outbox::spawn(),
                },
            );
            pid
        } else {
            st.members[&peer_id].player_id
        };

        let snapshot = DrawEvent::Snapshot(Snapshot {
            player_id,
            online: st.members.len(),
            strokes: st.strokes.clone(),
        });

        send_locked(&mut st, &peer_id, Box::pin(async move { reply.reply(snapshot).await }));
        if is_new {
            announce_online_locked(&mut st, Some(&peer_id));
        }
    }

    /// Removes `peer` from the board and announces the updated online count.
    pub fn leave(&self, peer: &dyn Peer) {
        let mut st = self.state.lock().unwrap();
        if remove_locked(&mut st, peer.id()) {
            announce_online_locked(&mut st, None);
        }
    }

    /// Saves a finished stroke and announces it to everyone (author via `reply`, others via `emit`).
    pub async fn commit(
        &self,
        peer: Arc<dyn Peer>,
        stroke: StrokePacket,
        reply: Arc<dyn Replier>,
    ) {
        if !stroke.is_final() {
            reply
                .reject(
                    REJECT_INVALID_STROKE,
                    "only a finished stroke can be committed".into(),
                )
                .await;
            return;
        }
        if stroke.len() + STROKE_OVERHEAD > self.max_bytes {
            reply
                .reject(
                    REJECT_STROKE_TOO_LARGE,
                    "the stroke does not fit the board".into(),
                )
                .await;
            return;
        }

        let not_joined = {
            let mut st = self.state.lock().unwrap();
            let peer_id = peer.id().to_string();
            if let Some(author_player_id) = st.members.get(&peer_id).map(|m| m.player_id) {
                let raw = stroke.bytes().to_vec();
                store_stroke(&mut st, self.max_bytes, raw.clone());
                let evt = DrawEvent::StrokeCommitted(StrokeCommitted {
                    player_id: author_player_id,
                    stroke: raw,
                });

                let other_ids: Vec<String> = st
                    .members
                    .keys()
                    .filter(|id| *id != &peer_id)
                    .cloned()
                    .collect();
                for other_id in other_ids {
                    if let Some(m) = st.members.get(&other_id) {
                        let peer_clone = Arc::clone(&m.peer);
                        let evt_clone = evt.clone();
                        send_locked(
                            &mut st,
                            &other_id,
                            Box::pin(async move { peer_clone.emit(evt_clone).await }),
                        );
                    }
                }
                let reply_clone = Arc::clone(&reply);
                send_locked(
                    &mut st,
                    &peer_id,
                    Box::pin(async move { reply_clone.reply(evt).await }),
                );
                false
            } else {
                true
            }
        };

        if not_joined {
            reply
                .reject(REJECT_NOT_JOINED, "join the board first".into())
                .await;
        }
    }

    /// Relays a draft stroke to all other connected players on the fast lane.
    pub fn relay(&self, peer: &dyn Peer, stroke: &StrokePacket) {
        if !stroke.is_draft() {
            return;
        }
        let st = self.state.lock().unwrap();
        let Some(author) = st.members.get(peer.id()) else {
            return;
        };
        let payload = stroke.relay(author.player_id);
        for (id, member) in &st.members {
            if id != peer.id() {
                member.peer.send_fast(payload.clone());
            }
        }
    }
}

fn send_locked(st: &mut RoomState, peer_id: &str, task: crate::outbox::DeliveryTask) {
    let pushed = st
        .members
        .get(peer_id)
        .map(|m| m.outbox.try_push(task))
        .unwrap_or(true);
    if pushed {
        return;
    }
    if let Some(dropped) = st.members.remove(peer_id) {
        dropped.outbox.stop();
        let peer = dropped.peer;
        tokio::spawn(async move {
            peer.close();
        });
        announce_online_locked(st, None);
    }
}

fn remove_locked(st: &mut RoomState, peer_id: &str) -> bool {
    if let Some(m) = st.members.remove(peer_id) {
        m.outbox.stop();
        true
    } else {
        false
    }
}

fn announce_online_locked(st: &mut RoomState, skip_id: Option<&str>) {
    let ids: Vec<String> = st
        .members
        .keys()
        .filter(|id| Some(id.as_str()) != skip_id)
        .cloned()
        .collect();
    for id in ids {
        if let Some(m) = st.members.get(&id) {
            let count = st.members.len();
            let peer = Arc::clone(&m.peer);
            send_locked(
                st,
                &id,
                Box::pin(async move {
                    peer.emit(DrawEvent::OnlineChanged(OnlineChanged { count }))
                        .await
                }),
            );
        }
    }
}

fn store_stroke(st: &mut RoomState, max_bytes: usize, stroke: Vec<u8>) {
    st.stored_bytes += stroke.len() + STROKE_OVERHEAD;
    st.strokes.push(stroke);
    let mut drop = 0;
    while st.stored_bytes > max_bytes && drop + 1 < st.strokes.len() {
        st.stored_bytes -= st.strokes[drop].len() + STROKE_OVERHEAD;
        drop += 1;
    }
    if drop > 0 {
        st.strokes.drain(0..drop);
    }
}

fn next_player_id(st: &mut RoomState) -> u16 {
    loop {
        st.last_player = st.last_player.wrapping_add(1);
        if st.last_player == 0 {
            continue;
        }
        if !st.members.values().any(|m| m.player_id == st.last_player) {
            return st.last_player;
        }
    }
}
