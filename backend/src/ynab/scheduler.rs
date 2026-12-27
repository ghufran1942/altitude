//! The scheduled sync: one tick runs one delta sync or names the reason to skip it (D-22).

use std::time::Duration;

use sqlx::PgPool;
use tokio::time::{interval, MissedTickBehavior};

use crate::config::YnabConfig;
use crate::ynab::model::SyncMode;
use crate::ynab::sync::{self, SyncError, SyncReport};

/// What one tick did. A changed plan is `Ran(Err(PlanChanged))`, because the operator must act.
#[derive(Debug)]
pub enum Tick {
    Ran(Result<SyncReport, SyncError>),
    Skipped(SkipReason),
}

/// Why a tick sent no request to YNAB (R-095).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Standby,
    NoUser,
    FirstSyncNotDone,
    Busy,
}

/// Runs one delta sync of the sync user, or skips it (R-095, R-096). `run_sync` makes the
/// standby, lock and first-sync checks before any request and stores a failure. A failed run
/// and a changed plan write one `warn` line (R-165); a skip writes none.
pub async fn tick(pool: &PgPool, cfg: &YnabConfig) -> Tick {
    let result = match sync::sync_user(pool, cfg).await {
        Ok(Some(user)) => sync::run_sync(pool, cfg, user, SyncMode::Delta).await,
        Ok(None) => return Tick::Skipped(SkipReason::NoUser),
        Err(err) => Err(SyncError::Db(err)),
    };
    match result {
        Err(SyncError::Standby) => Tick::Skipped(SkipReason::Standby),
        Err(SyncError::FirstSyncRequired) => Tick::Skipped(SkipReason::FirstSyncNotDone),
        Err(SyncError::Busy) => Tick::Skipped(SkipReason::Busy),
        Err(err) => {
            tracing::warn!(error = %err, "scheduled ynab sync failed");
            Tick::Ran(Err(err))
        }
        Ok(report) => Tick::Ran(Ok(report)),
    }
}

/// Runs `tick` first one `period` after the call and then once per `period` (R-097). It never
/// returns. `period` must not be zero: the interval setting `0` means that no loop starts (D-22).
/// When a tick takes longer than `period`, one overdue tick follows at once and the one after it
/// waits a full `period`, so missed ticks do not add up and spend the YNAB request limit.
pub async fn run_every(pool: PgPool, cfg: YnabConfig, period: Duration) {
    let mut ticks = interval(period);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // The first tick of an interval completes at once: take it here, so that no sync runs at start.
    ticks.tick().await;
    loop {
        ticks.tick().await;
        // `tick` has logged a failure; the next tick tries again (D-22).
        tick(&pool, &cfg).await;
    }
}
