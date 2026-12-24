//! One sync run: its errors, its report and the stored status.

use chrono::{DateTime, Utc};
use serde::{Serialize, Serializer};
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::config::YnabConfig;
use crate::ynab::apply::{self, ApplyStats};
use crate::ynab::client::{YnabClient, YnabError};
use crate::ynab::map::map_plan;
use crate::ynab::model::{MapError, SyncMode};

/// A failed sync run. The texts of `Busy`, `PlanChanged`, `Standby` and
/// `FirstSyncRequired` are the R-104 and R-107 response texts.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("not configured")]
    NotConfigured,
    #[error("first sync replaces all budget data: send {{\"replace\": true}}")]
    FirstSyncRequired,
    #[error("a sync is already running")]
    Busy,
    #[error("YNAB_PLAN_ID changed from {stored} to {wanted}: send {{\"replace\": true}}")]
    PlanChanged { stored: String, wanted: String },
    #[error("the server is a read-only standby")]
    Standby,
    #[error("{0}")]
    Ynab(YnabError),
    #[error("{0}")]
    Map(MapError),
    /// Plan selection failed; holds the R-088 text.
    #[error("{0}")]
    Plan(String),
    #[error("database error: {0}")]
    Db(sqlx::Error),
}

/// The result of one sync run (architecture `SyncReport`, R-091).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SyncReport {
    #[serde(serialize_with = "serialize_mode")]
    pub mode: SyncMode,
    pub plan_id: String,
    pub plan_name: String,
    pub server_knowledge: i64,
    #[serde(flatten)]
    pub stats: ApplyStats,
    pub rounded_amounts: u32,
    pub balance_differences: Vec<BalanceDifference>,
}

/// An account whose Altitude balance differs from its YNAB balance after a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BalanceDifference {
    pub account_id: Uuid,
    pub name: String,
    pub altitude_cents: i64,
    pub ynab_cents: i64,
}

/// The sync state of one user (architecture `SyncStatus`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SyncStatus {
    pub plan_id: Option<String>,
    pub plan_name: Option<String>,
    pub first_sync_done: bool,
    pub interval_minutes: u32,
    pub last_run: Option<LastRun>,
}

/// The outcome of the last run: `status` is `ok` or `error` (R-092).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LastRun {
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub status: String,
    pub error: Option<String>,
    pub report: Option<SyncReport>,
}

/// The first key of the per-user advisory lock of a run; the second is
/// `hashtext(user_id::text)` (D-8).
const SYNC_LOCK_CLASS: i32 = 84211;

/// Runs one sync of `user` in one database transaction: fetch the plan export, apply it and
/// store plan, knowledge and the ok outcome (R-082, R-092, R-148). Replace mode first removes
/// the user's budget data. Delta mode sends the stored knowledge (R-083, R-149) and is refused
/// with no request before a first sync (R-084) or when `YNAB_PLAN_ID` differs from the stored
/// plan (R-089). A run that fails in the fetch, the mapping or the database work rolls back in
/// full and then stores the error outcome (R-085, R-092, D-9); a refused run stores nothing.
/// A run on a standby returns `Standby` (R-087) and a run while another run of the same user
/// holds its lock returns `Busy` (R-086), both before any request.
pub async fn run_sync(
    pool: &PgPool,
    cfg: &YnabConfig,
    user: Uuid,
    mode: SyncMode,
) -> Result<SyncReport, SyncError> {
    let started_at = Utc::now();
    let result = sync_once(pool, cfg, user, mode, started_at).await;
    let failed = match &result {
        Err(
            err @ (SyncError::Ynab(_) | SyncError::Map(_) | SyncError::Plan(_) | SyncError::Db(_)),
        ) => Some(err),
        _ => None,
    };
    if let Some(err) = failed {
        let finished_at = Utc::now();
        let text = err.to_string();
        if let Err(store_err) = store_error(pool, user, &text, started_at, finished_at).await {
            tracing::error!(error = %store_err, "ynab sync could not store its error outcome");
        }
        tracing::info!(
            mode = ?mode,
            error = %text,
            duration_ms = (finished_at - started_at).num_milliseconds(),
            "ynab sync failed"
        );
    }
    result
}

/// The steps of one run after `started_at`, all in one transaction that is rolled back when a
/// step fails: standby check (R-087), user lock (R-086), plan check, fetch, map, apply and the
/// stored outcome, in the D-8 and D-9 order.
async fn sync_once(
    pool: &PgPool,
    cfg: &YnabConfig,
    user: Uuid,
    mode: SyncMode,
    started_at: DateTime<Utc>,
) -> Result<SyncReport, SyncError> {
    let mut tx = pool.begin().await.map_err(SyncError::Db)?;
    let work = async {
        // Unqualified, so that a test can replace it through the search path (R-087).
        let in_recovery: bool = sqlx::query_scalar("select pg_is_in_recovery()")
            .fetch_one(&mut *tx)
            .await
            .map_err(SyncError::Db)?;
        if in_recovery {
            return Err(SyncError::Standby);
        }
        // The try form: a second run of the same user returns Busy and does not wait (D-8).
        let locked: bool =
            sqlx::query_scalar("select pg_try_advisory_xact_lock($1, hashtext($2::uuid::text))")
                .bind(SYNC_LOCK_CLASS)
                .bind(user)
                .fetch_one(&mut *tx)
                .await
                .map_err(SyncError::Db)?;
        if !locked {
            return Err(SyncError::Busy);
        }

        let (plan_id, last_knowledge) = match mode {
            SyncMode::Replace => match &cfg.plan_id {
                Some(id) => (id.clone(), None),
                // Plan selection without YNAB_PLAN_ID is step S11 (R-088).
                None => return Err(SyncError::NotConfigured),
            },
            SyncMode::Delta => delta_start(&mut tx, cfg, user).await?,
        };
        let client = YnabClient::new(cfg).map_err(SyncError::Ynab)?;
        let export = client
            .get_plan(&plan_id, last_knowledge)
            .await
            .map_err(SyncError::Ynab)?;

        if mode == SyncMode::Replace {
            apply::replace_all(&mut tx, user)
                .await
                .map_err(SyncError::Db)?;
        }
        let known = apply::load_known(&mut tx, user)
            .await
            .map_err(SyncError::Db)?;
        let changes = map_plan(&export, &known, mode).map_err(SyncError::Map)?;
        let stats = apply::apply(&mut tx, user, &changes)
            .await
            .map_err(SyncError::Db)?;
        let report = SyncReport {
            mode,
            plan_id: changes.plan_id.clone(),
            plan_name: changes.plan_name.clone(),
            server_knowledge: changes.server_knowledge,
            stats,
            rounded_amounts: changes.rounded(),
            balance_differences: Vec::new(),
        };
        let finished_at = Utc::now();
        store_ok(&mut tx, user, &report, started_at, finished_at)
            .await
            .map_err(SyncError::Db)?;
        Ok::<_, SyncError>((report, finished_at))
    };
    let (report, finished_at) = match work.await {
        Ok(done) => done,
        Err(err) => {
            // The run's own error is the outcome; a failed rollback ends with the connection.
            if let Err(rollback_err) = tx.rollback().await {
                tracing::error!(error = %rollback_err, "ynab sync rollback failed");
            }
            return Err(err);
        }
    };
    tx.commit().await.map_err(SyncError::Db)?;

    tracing::info!(
        mode = ?report.mode,
        accounts = ?report.stats.accounts,
        categories = ?report.stats.categories,
        months = ?report.stats.months,
        transactions = ?report.stats.transactions,
        rounded_amounts = report.rounded_amounts,
        duration_ms = (finished_at - started_at).num_milliseconds(),
        "ynab sync finished"
    );
    Ok(report)
}

/// Returns the plan and the stored knowledge of a delta run. Refuses with `FirstSyncRequired`
/// when no knowledge is stored (R-084) and with `PlanChanged` when `YNAB_PLAN_ID` differs from
/// the stored plan (R-089). Without `YNAB_PLAN_ID` the stored plan is used (R-088).
async fn delta_start(
    conn: &mut PgConnection,
    cfg: &YnabConfig,
    user: Uuid,
) -> Result<(String, Option<i64>), SyncError> {
    let row: Option<(Option<String>, Option<i64>)> =
        sqlx::query_as("select plan_id, server_knowledge from ynab_sync_state where user_id = $1")
            .bind(user)
            .fetch_optional(&mut *conn)
            .await
            .map_err(SyncError::Db)?;
    let (stored, knowledge) = match row {
        Some((Some(plan), Some(knowledge))) => (plan, knowledge),
        _ => return Err(SyncError::FirstSyncRequired),
    };
    match &cfg.plan_id {
        Some(wanted) if *wanted != stored => Err(SyncError::PlanChanged {
            stored,
            wanted: wanted.clone(),
        }),
        _ => Ok((stored, Some(knowledge))),
    }
}

/// Stores plan, knowledge and the ok outcome of a run in `ynab_sync_state` (R-092, D-4).
async fn store_ok(
    conn: &mut PgConnection,
    user: Uuid,
    report: &SyncReport,
    started_at: DateTime<Utc>,
    finished_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into ynab_sync_state (user_id, plan_id, plan_name, server_knowledge, \
           last_started_at, last_finished_at, last_status, last_error, last_report, updated_at) \
         values ($1, $2, $3, $4, $5, $6, 'ok', null, $7, now()) \
         on conflict (user_id) do update set plan_id = excluded.plan_id, \
           plan_name = excluded.plan_name, server_knowledge = excluded.server_knowledge, \
           last_started_at = excluded.last_started_at, \
           last_finished_at = excluded.last_finished_at, last_status = 'ok', \
           last_error = null, last_report = excluded.last_report, updated_at = now()",
    )
    .bind(user)
    .bind(&report.plan_id)
    .bind(&report.plan_name)
    .bind(report.server_knowledge)
    .bind(started_at)
    .bind(finished_at)
    .bind(Json(report))
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Stores the error outcome of a failed run in `ynab_sync_state`, outside the rolled-back
/// transaction. Creates the row on a first run; keeps the stored plan and knowledge (R-085,
/// R-092, D-9).
async fn store_error(
    pool: &PgPool,
    user: Uuid,
    text: &str,
    started_at: DateTime<Utc>,
    finished_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into ynab_sync_state (user_id, last_started_at, last_finished_at, last_status, \
           last_error, last_report, updated_at) \
         values ($1, $2, $3, 'error', $4, null, now()) \
         on conflict (user_id) do update set last_started_at = excluded.last_started_at, \
           last_finished_at = excluded.last_finished_at, last_status = 'error', \
           last_error = excluded.last_error, last_report = null, updated_at = now()",
    )
    .bind(user)
    .bind(started_at)
    .bind(finished_at)
    .bind(text)
    .execute(pool)
    .await?;
    Ok(())
}

/// Writes the mode as `"replace"` or `"delta"`.
fn serialize_mode<S: Serializer>(mode: &SyncMode, s: S) -> Result<S::Ok, S::Error> {
    match mode {
        SyncMode::Replace => s.serialize_str("replace"),
        SyncMode::Delta => s.serialize_str("delta"),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use serde_json::json;
    use uuid::Uuid;

    use crate::ynab::apply::ApplyStats;
    use crate::ynab::client::YnabError;
    use crate::ynab::model::{MapError, SyncMode};
    use crate::ynab::sync::{BalanceDifference, LastRun, SyncError, SyncReport, SyncStatus};

    fn report() -> SyncReport {
        let mut stats = ApplyStats::default();
        stats.accounts.upserted = 3;
        stats.accounts.archived = 1;
        stats.accounts.unknown_types = vec!["spaceship".to_string()];
        SyncReport {
            mode: SyncMode::Replace,
            plan_id: "p1".to_string(),
            plan_name: "Household".to_string(),
            server_knowledge: 42,
            stats,
            rounded_amounts: 2,
            balance_differences: vec![BalanceDifference {
                account_id: Uuid::nil(),
                name: "Checking".to_string(),
                altitude_cents: 100,
                ynab_cents: 90,
            }],
        }
    }

    // R-091: the JSON of a report has every key of the architecture SyncReport example.
    #[test]
    fn report_json_has_every_architecture_key() {
        let v = serde_json::to_value(report()).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "accounts",
                "balance_differences",
                "categories",
                "mode",
                "months",
                "plan_id",
                "plan_name",
                "rounded_amounts",
                "server_knowledge",
                "transactions"
            ]
        );
        assert_eq!(v["mode"], "replace");
        assert_eq!(v["plan_id"], "p1");
        assert_eq!(v["plan_name"], "Household");
        assert_eq!(v["server_knowledge"], 42);
        assert_eq!(
            v["accounts"],
            json!({"upserted": 3, "archived": 1, "unknown_types": ["spaceship"]})
        );
        assert_eq!(v["rounded_amounts"], 2);
        assert_eq!(
            v["balance_differences"],
            json!([{"account_id": Uuid::nil().to_string(), "name": "Checking",
                    "altitude_cents": 100, "ynab_cents": 90}])
        );
    }

    // R-091: delta mode serializes as "delta".
    #[test]
    fn report_json_mode_delta() {
        let mut r = report();
        r.mode = SyncMode::Delta;
        assert_eq!(serde_json::to_value(r).unwrap()["mode"], "delta");
    }

    // R-091, architecture SyncStatus: a status without a run has `last_run` null.
    #[test]
    fn status_without_run_has_null_last_run() {
        let s = SyncStatus {
            plan_id: None,
            plan_name: None,
            first_sync_done: false,
            interval_minutes: 30,
            last_run: None,
        };
        assert_eq!(
            serde_json::to_value(s).unwrap(),
            json!({"plan_id": null, "plan_name": null, "first_sync_done": false,
                   "interval_minutes": 30, "last_run": null})
        );
    }

    // R-091, architecture SyncStatus: an ok run carries its report and a null error.
    #[test]
    fn status_with_ok_run_carries_report() {
        let at = Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap();
        let end = Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 9).unwrap();
        let s = SyncStatus {
            plan_id: Some("p1".to_string()),
            plan_name: Some("Household".to_string()),
            first_sync_done: true,
            interval_minutes: 30,
            last_run: Some(LastRun {
                started_at: at,
                finished_at: end,
                status: "ok".to_string(),
                error: None,
                report: Some(report()),
            }),
        };
        let v = serde_json::to_value(s).unwrap();
        assert_eq!(v["first_sync_done"], true);
        assert_eq!(v["last_run"]["started_at"], "2026-01-02T03:04:05Z");
        assert_eq!(v["last_run"]["finished_at"], "2026-01-02T03:04:09Z");
        assert_eq!(v["last_run"]["status"], "ok");
        assert!(v["last_run"]["error"].is_null());
        assert_eq!(v["last_run"]["report"]["server_knowledge"], 42);
    }

    // R-091: SyncError keeps its payloads and derives Debug.
    #[test]
    fn sync_error_variants_hold_their_payloads() {
        let e = SyncError::PlanChanged {
            stored: "a".to_string(),
            wanted: "b".to_string(),
        };
        let text = format!("{e:?}");
        assert!(text.contains("PlanChanged") && text.contains("\"a\"") && text.contains("\"b\""));
        assert!(format!("{:?}", SyncError::Plan("x".to_string())).contains("Plan(\"x\")"));
    }

    // R-088, R-104, R-107, D-11, D-30: the exact texts.
    #[test]
    fn sync_error_texts() {
        let changed = SyncError::PlanChanged {
            stored: "p1".to_string(),
            wanted: "p2".to_string(),
        };
        let parse = YnabError::Parse("bad json".to_string());
        for (error, text) in [
            (
                SyncError::FirstSyncRequired,
                r#"first sync replaces all budget data: send {"replace": true}"#,
            ),
            (SyncError::Busy, "a sync is already running"),
            (
                changed,
                r#"YNAB_PLAN_ID changed from p1 to p2: send {"replace": true}"#,
            ),
            (SyncError::Standby, "the server is a read-only standby"),
            (
                SyncError::Ynab(parse),
                "YNAB response not understood: bad json",
            ),
            (
                SyncError::Map(MapError::CurrencyUnknown),
                "YNAB plan currency format is unknown",
            ),
            (
                SyncError::Plan("no YNAB plan found".to_string()),
                "no YNAB plan found",
            ),
        ] {
            assert_eq!(error.to_string(), text);
        }
    }
}
