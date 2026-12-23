//! Adapts `dim-fast` to `module-draw`: decodes commands, relays fast-lane drafts, and encodes
//! `sandbox.draw.v1` events.

use std::sync::Arc;

use buffa::Message;
use buffa_types::google::protobuf::Any;
use dim_fast::{pack_any, Command, Endpoint, OnConnectFn, Router};
use module_draw::{BoxFuture, DrawEvent, DrawModule, Peer, Replier};
use sandbox_proto::proto::sandbox::draw::v1::{
    CommitStrokeCmd, JoinCmd, OnlineEvt, SnapshotEvt, StrokeCommittedEvt,
};

/// Returns the `dim-fast` connection callback serving the shared drawing board.
pub fn serve_draw(board: Arc<DrawModule>) -> OnConnectFn {
    Arc::new(move |ep: Endpoint| {
        let board = Arc::clone(&board);
        Box::pin(async move {
            serve_client(board, ep).await;
        })
    })
}

async fn serve_client(board: Arc<DrawModule>, ep: Endpoint) {
    let peer = Arc::new(DrawPeer { ep: ep.clone() });

    let mut router = Router::new();
    {
        let board = Arc::clone(&board);
        let peer = Arc::clone(&peer);
        router.handle::<JoinCmd, _, _>(move |cmd, _msg| {
            let board = Arc::clone(&board);
            let peer = Arc::clone(&peer);
            async move {
                board.join(peer, Arc::new(DrawReply { cmd }));
            }
        });
    }
    {
        let board = Arc::clone(&board);
        let peer = Arc::clone(&peer);
        router.handle::<CommitStrokeCmd, _, _>(move |cmd, msg| {
            let board = Arc::clone(&board);
            let peer = Arc::clone(&peer);
            async move {
                board
                    .commit(peer, &msg.stroke, Arc::new(DrawReply { cmd }))
                    .await;
            }
        });
    }

    let fast_task = ep.take_fast_rx().map(|mut rx| {
        let board = Arc::clone(&board);
        let peer = Arc::clone(&peer);
        tokio::spawn(async move {
            while let Some(raw) = rx.recv().await {
                board.draft(peer.as_ref(), &raw);
            }
        })
    });

    router.serve(&ep).await;

    if let Some(task) = fast_task {
        task.abort();
    }
    board.leave(peer.as_ref());
}

struct DrawPeer {
    ep: Endpoint,
}

impl Peer for DrawPeer {
    fn id(&self) -> &str {
        self.ep.id()
    }

    fn emit(&self, evt: DrawEvent) -> BoxFuture<()> {
        let ep = self.ep.clone();
        Box::pin(async move {
            let _ = ep.emit_any(encode_draw_event_any(&evt)).await;
        })
    }

    fn send_fast(&self, payload: Vec<u8>) {
        let _ = self.ep.send_fast(payload);
    }

    fn close(&self) {
        self.ep.close();
    }
}

struct DrawReply {
    cmd: Command,
}

impl Replier for DrawReply {
    fn reply(&self, evt: DrawEvent) -> BoxFuture<()> {
        let cmd = self.cmd.clone();
        Box::pin(async move {
            let _ = cmd.reply_any(encode_draw_event_any(&evt)).await;
        })
    }

    fn reject(&self, code: &'static str, message: String) -> BoxFuture<()> {
        let cmd = self.cmd.clone();
        Box::pin(async move {
            let _ = cmd.reject(code, message).await;
        })
    }
}

/// Encodes a domain [`DrawEvent`] into `google.protobuf.Any` with its canonical type URL.
pub fn encode_draw_event_any(evt: &DrawEvent) -> Any {
    match evt {
        DrawEvent::Snapshot(s) => pack_any(&SnapshotEvt {
            player_id: u32::from(s.player_id),
            online: s.online as u32,
            strokes: s.strokes.clone(),
            ..Default::default()
        }),
        DrawEvent::StrokeCommitted(c) => pack_any(&StrokeCommittedEvt {
            player_id: u32::from(c.player_id),
            stroke: c.stroke.clone(),
            ..Default::default()
        }),
        DrawEvent::OnlineChanged(o) => pack_any(&OnlineEvt {
            count: o.count as u32,
            ..Default::default()
        }),
    }
}

/// Encodes only the protobuf message bytes of a [`DrawEvent`] (used by golden wire tests).
pub fn encode_draw_event_bytes(evt: &DrawEvent) -> Vec<u8> {
    match evt {
        DrawEvent::Snapshot(s) => SnapshotEvt {
            player_id: u32::from(s.player_id),
            online: s.online as u32,
            strokes: s.strokes.clone(),
            ..Default::default()
        }
        .encode_to_vec(),
        DrawEvent::StrokeCommitted(c) => StrokeCommittedEvt {
            player_id: u32::from(c.player_id),
            stroke: c.stroke.clone(),
            ..Default::default()
        }
        .encode_to_vec(),
        DrawEvent::OnlineChanged(o) => OnlineEvt {
            count: o.count as u32,
            ..Default::default()
        }
        .encode_to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use module_draw::{OnlineChanged, Room, Snapshot, StrokeCommitted, StrokePacket};
    use tokio::sync::mpsc;

    use super::*;

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Pins the exact protobuf wire bytes so any schema or encoding drift breaks immediately
    /// (identical vectors to `backend-go/internal/adapters/fast/draw_test.go`).
    #[test]
    fn draw_events_keep_their_wire_form() {
        let cases = [
            (
                "snapshot",
                DrawEvent::Snapshot(Snapshot {
                    player_id: 3,
                    online: 2,
                    strokes: vec![vec![1, 2], vec![3]],
                }),
                "080310021a0201021a0103",
            ),
            (
                "stroke committed",
                DrawEvent::StrokeCommitted(StrokeCommitted {
                    player_id: 3,
                    stroke: vec![9, 8],
                }),
                "080312020908",
            ),
            (
                "online changed",
                DrawEvent::OnlineChanged(OnlineChanged { count: 5 }),
                "0805",
            ),
        ];

        for (name, evt, want) in cases {
            let raw = encode_draw_event_bytes(&evt);
            assert_eq!(to_hex(&raw), want, "wire mismatch for {name}");
        }
    }

    struct SnapshotPeer {
        id: String,
        tx: mpsc::UnboundedSender<Snapshot>,
    }

    impl Peer for SnapshotPeer {
        fn id(&self) -> &str {
            &self.id
        }
        fn emit(&self, evt: DrawEvent) -> BoxFuture<()> {
            if let DrawEvent::Snapshot(s) = evt {
                let _ = self.tx.send(s);
            }
            Box::pin(async {})
        }
        fn send_fast(&self, _payload: Vec<u8>) {}
        fn close(&self) {}
    }

    impl Replier for SnapshotPeer {
        fn reply(&self, evt: DrawEvent) -> BoxFuture<()> {
            self.emit(evt)
        }
        fn reject(&self, _code: &'static str, _message: String) -> BoxFuture<()> {
            Box::pin(async {})
        }
    }

    /// Verifies that a board filled to its snapshot budget encodes within `budget + own_fields`.
    #[tokio::test]
    async fn snapshot_of_a_full_board_fits_its_budget() {
        const BUDGET: usize = 100;
        let room = Room::new(BUDGET);
        let (tx1, mut rx1) = mpsc::unbounded_channel();
        let author = Arc::new(SnapshotPeer {
            id: "author".into(),
            tx: tx1,
        });
        room.join(author.clone(), author.clone());
        let _ = rx1.recv().await.unwrap();

        for i in 0..6u16 {
            let mut raw = vec![0u8; 19];
            raw[0] = 3;
            raw[1..3].copy_from_slice(&i.to_le_bytes());
            raw[5] = 4;
            raw[9..11].copy_from_slice(&3u16.to_le_bytes());
            let stroke = StrokePacket::parse(&raw).unwrap();
            room.commit(author.clone(), stroke, author.clone()).await;
        }

        let (tx2, mut rx2) = mpsc::unbounded_channel();
        let late = Arc::new(SnapshotPeer {
            id: "late".into(),
            tx: tx2,
        });
        room.join(late.clone(), late.clone());
        let snap = rx2.recv().await.unwrap();

        let encoded = encode_draw_event_bytes(&DrawEvent::Snapshot(snap.clone()));
        const OWN_FIELDS: usize = 8;
        assert!(
            encoded.len() <= BUDGET + OWN_FIELDS,
            "snapshot encoded to {} bytes, want at most {}",
            encoded.len(),
            BUDGET + OWN_FIELDS
        );
        assert!(!snap.strokes.is_empty());
    }
}
