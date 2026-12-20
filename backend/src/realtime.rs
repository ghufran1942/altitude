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
    /// Not from the database: the listener connected again after a break,
    /// so changes may have been missed. Every socket sends its user's state.
    #[serde(skip)]
    pub resync: bool,
}

impl Change {
    /// True if a socket of `user_id` must send the current state.
    pub fn concerns(&self, user_id: Uuid) -> bool {
        self.resync || self.user_id == user_id
    }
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
            // After the first connection, a new one may follow a gap in which
            // notifications were lost.
            let mut resync = false;
            loop {
                match listen(&pool, &tx, resync).await {
                    Ok(()) => delay = Duration::from_millis(500),
                    Err(e) => {
                        tracing::warn!(error = %e, "app_state listener failed; reconnecting");
                        tokio::time::sleep(delay).await;
                        delay = (delay * 2).min(Duration::from_secs(30));
                    }
                }
                resync = true;
            }
        });
    }
}

impl Default for Hub {
    fn default() -> Self {
        Self::new()
    }
}

/// How often a standby checks whether it was promoted.
const STANDBY_POLL: Duration = Duration::from_secs(30);

async fn listen(pool: &PgPool, tx: &broadcast::Sender<Change>, resync: bool) -> anyhow::Result<()> {
    // A hot standby refuses LISTEN, and nothing is written on it. Wait until
    // it is promoted.
    let standby: bool = sqlx::query_scalar("select pg_is_in_recovery()")
        .fetch_one(pool)
        .await?;
    if standby {
        tracing::debug!("database is a read-only standby: no live sync");
        tokio::time::sleep(STANDBY_POLL).await;
        return Ok(());
    }
    let mut listener = PgListener::connect_with(pool).await?;
    listener.listen("app_state").await?;
    tracing::info!("listening for app_state changes");
    if resync {
        let _ = tx.send(Change {
            user_id: Uuid::nil(),
            writer_id: None,
            resync: true,
        });
    }
    loop {
        // recv() would reconnect on its own and hide the gap; try_recv()
        // returns None when the connection was lost, so the caller can
        // reconnect and tell the sockets to resync.
        let Some(n) = listener.try_recv().await? else {
            anyhow::bail!("connection lost");
        };
        match serde_json::from_str::<Change>(n.payload()) {
            // No receivers is not an error: nobody is connected.
            Ok(change) => {
                let _ = tx.send(change);
            }
            Err(e) => tracing::warn!(error = %e, payload = n.payload(), "bad app_state payload"),
        }
    }
}
