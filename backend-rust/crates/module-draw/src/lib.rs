//! Pure drawing board domain module (`Join`, `Commit`, `Draft`, `Leave`).

pub mod events;
pub mod outbox;
pub mod room;
pub mod stroke;

use std::sync::Arc;

pub use events::{
    DrawEvent, OnlineChanged, Snapshot, StrokeCommitted, REJECT_INVALID_STROKE, REJECT_NOT_JOINED,
    REJECT_STROKE_TOO_LARGE,
};
pub use room::{snapshot_budget, BoxFuture, Peer, Replier, Room, STROKE_OVERHEAD};
pub use stroke::{StrokeError, StrokePacket};

/// Drawing board entry point used by the fast transport adapter.
pub struct DrawModule {
    room: Arc<Room>,
}

impl DrawModule {
    pub fn new(room: Arc<Room>) -> Self {
        Self { room }
    }

    pub fn room(&self) -> &Arc<Room> {
        &self.room
    }

    pub fn join(&self, peer: Arc<dyn Peer>, reply: Arc<dyn Replier>) {
        self.room.join(peer, reply);
    }

    pub async fn commit(&self, peer: Arc<dyn Peer>, raw: &[u8], reply: Arc<dyn Replier>) {
        match StrokePacket::parse(raw) {
            Ok(stroke) => self.room.commit(peer, stroke, reply).await,
            Err(err) => reply.reject(REJECT_INVALID_STROKE, err.to_string()).await,
        }
    }

    pub fn draft(&self, peer: &dyn Peer, raw: &[u8]) {
        if let Ok(stroke) = StrokePacket::parse(raw) {
            self.room.relay(peer, &stroke);
        }
    }

    pub fn leave(&self, peer: &dyn Peer) {
        self.room.leave(peer);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use std::time::Duration;

    use tokio::sync::Notify;

    use super::*;

    struct SlowPeer {
        id: String,
        gate: Arc<Notify>,
        closed: Arc<AtomicBool>,
    }

    impl Peer for SlowPeer {
        fn id(&self) -> &str {
            &self.id
        }

        fn emit(&self, _evt: DrawEvent) -> BoxFuture<()> {
            let gate = Arc::clone(&self.gate);
            Box::pin(async move {
                gate.notified().await;
            })
        }

        fn send_fast(&self, _payload: Vec<u8>) {}

        fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    struct RecordingPeer {
        id: String,
        events: Mutex<Vec<DrawEvent>>,
    }

    impl RecordingPeer {
        fn new(id: &str) -> Arc<Self> {
            Arc::new(Self {
                id: id.to_string(),
                events: Mutex::new(Vec::new()),
            })
        }
    }

    impl Peer for RecordingPeer {
        fn id(&self) -> &str {
            &self.id
        }

        fn emit(&self, evt: DrawEvent) -> BoxFuture<()> {
            self.events.lock().unwrap().push(evt);
            Box::pin(async {})
        }

        fn send_fast(&self, _payload: Vec<u8>) {}
        fn close(&self) {}
    }

    struct NoopReplier;
    impl Replier for NoopReplier {
        fn reply(&self, _evt: DrawEvent) -> BoxFuture<()> {
            Box::pin(async {})
        }
        fn reject(&self, _code: &'static str, _message: String) -> BoxFuture<()> {
            Box::pin(async {})
        }
    }

    fn full_stroke(id: u16) -> Vec<u8> {
        let mut raw = vec![0u8; 15];
        raw[0] = 3;
        raw[1..3].copy_from_slice(&id.to_le_bytes());
        raw[5] = 4;
        raw[9..11].copy_from_slice(&1u16.to_le_bytes());
        raw
    }

    #[tokio::test]
    async fn drops_slow_player_when_outbox_overflows() {
        let room = Arc::new(Room::new(4096));
        let board = DrawModule::new(Arc::clone(&room));
        let slow = Arc::new(SlowPeer {
            id: "slow".into(),
            gate: Arc::new(Notify::new()),
            closed: Arc::new(AtomicBool::new(false)),
        });
        let fast = RecordingPeer::new("fast");
        let replier = Arc::new(NoopReplier);

        board.join(slow.clone(), replier.clone());
        board.join(fast.clone(), replier.clone());
        assert_eq!(room.online(), 2);

        // Overflow slow's outbox (> 256 queued events while blocked on the first emit).
        for i in 0..300u16 {
            board.commit(fast.clone(), &full_stroke(i), replier.clone()).await;
            tokio::task::yield_now().await;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;

        assert!(slow.closed.load(Ordering::SeqCst));
        assert_eq!(room.online(), 1);
    }
}
