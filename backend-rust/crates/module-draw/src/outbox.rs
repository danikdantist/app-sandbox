//! Per-player bounded delivery queue running in its own task so one slow player never stalls the board.

use std::future::Future;
use std::pin::Pin;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Maximum pending deliveries per player before the room disconnects that player.
pub const OUTBOX_CAPACITY: usize = 256;

pub type DeliveryTask = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

pub struct Outbox {
    tx: mpsc::Sender<DeliveryTask>,
    handle: JoinHandle<()>,
}

impl Outbox {
    pub fn spawn() -> Self {
        let (tx, mut rx) = mpsc::channel::<DeliveryTask>(OUTBOX_CAPACITY);
        let handle = tokio::spawn(async move {
            while let Some(task) = rx.recv().await {
                task.await;
            }
        });
        Self { tx, handle }
    }

    /// Enqueues one delivery without waiting. Returns `false` when the player's queue is full.
    pub fn try_push(&self, task: DeliveryTask) -> bool {
        self.tx.try_send(task).is_ok()
    }

    /// Stops delivery immediately and drops queued work.
    pub fn stop(&self) {
        self.handle.abort();
    }
}
