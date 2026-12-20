//! Live workspace sync.
//!
//! The `app_state_notify` trigger sends a NOTIFY on channel `app_state` for
//! every write. One task per backend LISTENs on that channel and puts each
//! change on a broadcast channel. Every open WebSocket subscribes to it and
//! forwards the changes for its own user. Because the signal comes from the
//! database, a write through any backend instance reaches every device.

use std::time::Duration;

use serde::Deserialize;
use sqlx::postgres::PgListener;
use sqlx::PgPool;
use tokio::sync::broadcast;
use uuid::Uuid;

/// One write to a user's `app_state` row.
#[derive(Debug, Clone, Deserialize)]
pub struct Change {
    pub user_id: Uuid,
    pub writer_id: Option<String>,
}

#[derive(Clone)]
pub struct Hub {
    tx: broadcast::Sender<Change>,
}

impl Hub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(1024);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Change> {
        self.tx.subscribe()
    }

    /// Start the LISTEN task. It reconnects after an error.
    pub fn start(&self, pool: PgPool) {
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let mut delay = Duration::from_millis(500);
            loop {
                match listen(&pool, &tx).await {
                    Ok(()) => delay = Duration::from_millis(500),
                    Err(e) => {
                        tracing::warn!(error = %e, "app_state listener failed; reconnecting");
                        tokio::time::sleep(delay).await;
                        delay = (delay * 2).min(Duration::from_secs(30));
                    }
                }
            }
        });
    }
}

impl Default for Hub {
    fn default() -> Self {
        Self::new()
    }
}

async fn listen(pool: &PgPool, tx: &broadcast::Sender<Change>) -> anyhow::Result<()> {
    let mut listener = PgListener::connect_with(pool).await?;
    listener.listen("app_state").await?;
    tracing::info!("listening for app_state changes");
    loop {
        let n = listener.recv().await?;
        match serde_json::from_str::<Change>(n.payload()) {
            // No receivers is not an error: nobody is connected.
            Ok(change) => {
                let _ = tx.send(change);
            }
            Err(e) => tracing::warn!(error = %e, payload = n.payload(), "bad app_state payload"),
        }
    }
}
