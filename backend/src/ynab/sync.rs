//! One sync run: its errors, its report and the stored status.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::panic::AssertUnwindSafe;

use chrono::{DateTime, SubsecRound, Utc};
use futures_util::FutureExt;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::config::YnabConfig;
use crate::ynab::apply::{self, ApplyStats};
use crate::ynab::client::{YnabClient, YnabError};
use crate::ynab::map::map_plan;
use crate::ynab::map_accounts::AccountRecord;
use crate::ynab::model::{LinkKind, MapError, SyncMode};
use crate::ynab::wire::{Account, PlanSummary};

/// A failed sync run. The texts of `Busy`, `PlanChanged`, `Standby` and
/// `FirstSyncRequired` are the R-104 and R-107 response texts.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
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
    /// The run panicked. Holds no panic text, because that can hold any value (R-162, ST-03).
    #[error("internal error")]
    Internal,
}

/// The result of one sync run (architecture `SyncReport`, R-091).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncReport {
    #[serde(
        serialize_with = "serialize_mode",
        deserialize_with = "deserialize_mode"
    )]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
/// the user's budget data; when no plan is configured or stored it first selects one with
/// `GET /plans` (R-088, R-093). Delta mode sends the stored knowledge (R-083, R-149) and is
/// refused with no request before a first sync (R-084) or when `YNAB_PLAN_ID` differs from the
/// stored plan (R-089). A run that fails in the plan selection, the fetch, the mapping or the
/// database work, or that panics (R-162), rolls back in full and stores the error outcome (R-085,
/// R-092, D-9); a refused run stores nothing. A run on a standby returns `Standby` (R-087) and a
/// run while another run of the same user holds its lock returns `Busy` (R-086), both before any
/// request.
pub async fn run_sync(
    pool: &PgPool,
    cfg: &YnabConfig,
    user: Uuid,
    mode: SyncMode,
) -> Result<SyncReport, SyncError> {
    let started_at = whole_micros(Utc::now());
    let result = guard_panic(sync_once(pool, cfg, user, mode, started_at)).await;
    if let Some(text) = result.as_ref().err().and_then(stored_text) {
        let finished_at = whole_micros(Utc::now());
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

/// The result of `run`, or `Internal` when it panics (R-162, D-45). The panic unwinds through
/// `run` and drops its transaction, which rolls back and releases the user lock (R-085).
async fn guard_panic<T>(run: impl Future<Output = Result<T, SyncError>>) -> Result<T, SyncError> {
    // Unwind safe: `run` is not polled again after a panic, and a dropped transaction rolls back.
    match AssertUnwindSafe(run).catch_unwind().await {
        Ok(result) => result,
        Err(_panic) => Err(SyncError::Internal),
    }
}

/// The text that a failed run stores; `None` for a refused run, which stores nothing (D-44).
fn stored_text(error: &SyncError) -> Option<String> {
    match error {
        SyncError::Ynab(_)
        | SyncError::Map(_)
        | SyncError::Plan(_)
        | SyncError::Db(_)
        | SyncError::Internal => Some(error.to_string()),
        SyncError::FirstSyncRequired
        | SyncError::Busy
        | SyncError::PlanChanged { .. }
        | SyncError::Standby => None,
    }
}

/// Cuts an instant to whole microseconds, the precision of `timestamptz`, so that a run logs the
/// same instants that it stores (R-163, D-48).
fn whole_micros(instant: DateTime<Utc>) -> DateTime<Utc> {
    instant.trunc_subsecs(6)
}

/// The steps of one run after `started_at`, all in one transaction that is rolled back when a
/// step fails: standby check (R-087), user lock (R-086), plan check, fetch, map, apply,
/// balance check (R-090) and the stored outcome, in the D-8 and D-9 order.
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

        let client = YnabClient::new(cfg).map_err(SyncError::Ynab)?;
        let (plan_id, last_knowledge) = match mode {
            SyncMode::Replace => (replace_plan(&mut tx, cfg, &client, user).await?, None),
            SyncMode::Delta => delta_start(&mut tx, cfg, user).await?,
        };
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
        let balance_differences = balance_differences(
            &mut tx,
            user,
            &export.plan.accounts,
            &changes.accounts.records,
        )
        .await
        .map_err(SyncError::Db)?;
        let report = SyncReport {
            mode,
            plan_id: changes.plan_id.clone(),
            plan_name: changes.plan_name.clone(),
            server_knowledge: changes.server_knowledge,
            stats,
            rounded_amounts: changes.rounded(),
            balance_differences,
        };
        let finished_at = whole_micros(Utc::now());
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

/// Returns the plan of a replace run: `YNAB_PLAN_ID` when set, else the stored plan, else the
/// only plan of the token, from one `GET /plans` (R-088, D-5).
async fn replace_plan(
    conn: &mut PgConnection,
    cfg: &YnabConfig,
    client: &YnabClient,
    user: Uuid,
) -> Result<String, SyncError> {
    if let Some(id) = &cfg.plan_id {
        return Ok(id.clone());
    }
    // The row of a user whose runs all failed has no plan.
    let row: Option<Option<String>> =
        sqlx::query_scalar("select plan_id from ynab_sync_state where user_id = $1")
            .bind(user)
            .fetch_optional(&mut *conn)
            .await
            .map_err(SyncError::Db)?;
    if let Some(Some(stored)) = row {
        return Ok(stored);
    }
    only_plan(client.list_plans().await.map_err(SyncError::Ynab)?)
}

/// The id of the only plan in `plans`. No plan or more than one is an error with the R-088
/// text, which lists the plans by name, then id.
fn only_plan(mut plans: Vec<PlanSummary>) -> Result<String, SyncError> {
    match plans.as_slice() {
        [] => Err(SyncError::Plan("no YNAB plan found".to_string())),
        [plan] => Ok(plan.id.clone()),
        _ => {
            plans.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
            let list: Vec<String> = plans
                .iter()
                .map(|plan| format!("{} ({})", plan.name, plan.id))
                .collect();
            Err(SyncError::Plan(format!(
                "YNAB_PLAN_ID is not set and the token has {} plans: {}",
                list.len(),
                list.join(", ")
            )))
        }
    }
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

/// The accounts of the export whose Altitude balance differs from the YNAB balance, sorted by
/// name, then id (R-090, A20, D-28). Deleted accounts are left out; closed ones are compared.
/// Runs after the apply, which links every account of the export.
async fn balance_differences(
    conn: &mut PgConnection,
    user: Uuid,
    exported: &[Account],
    records: &[AccountRecord],
) -> Result<Vec<BalanceDifference>, sqlx::Error> {
    // A record does not tell a deleted account from a closed one; the export does.
    let deleted: HashSet<&str> = exported
        .iter()
        .filter(|account| account.deleted)
        .map(|account| account.id.as_str())
        .collect();
    let ynab_balances: HashMap<&str, i64> = records
        .iter()
        .filter(|record| !deleted.contains(record.ynab_id.as_str()))
        .map(|record| (record.ynab_id.as_str(), record.ynab_balance_cents))
        .collect();

    // An account without rows has no total: its balance is 0.
    let linked: Vec<(String, Uuid, String, i64)> = sqlx::query_as(
        "select l.ynab_id, a.id, a.name, coalesce(t.total_cents, 0) \
         from ynab_links l \
         join accounts a on a.id = l.altitude_id and a.user_id = l.user_id \
         left join budget_account_totals($1) t on t.account_id = a.id \
         where l.user_id = $1 and l.kind = $2",
    )
    .bind(user)
    .bind(LinkKind::Account.as_str())
    .fetch_all(&mut *conn)
    .await?;

    let mut differences: Vec<BalanceDifference> = linked
        .into_iter()
        .filter_map(|(ynab_id, account_id, name, altitude_cents)| {
            // A linked account that this export does not hold is not compared (D-28).
            let ynab_cents = *ynab_balances.get(ynab_id.as_str())?;
            Some(BalanceDifference {
                account_id,
                name,
                altitude_cents,
                ynab_cents,
            })
        })
        .filter(|difference| difference.altitude_cents != difference.ynab_cents)
        .collect();
    differences.sort_by(|a, b| (&a.name, a.account_id).cmp(&(&b.name, b.account_id)));
    Ok(differences)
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

/// The id of the user whose email equals `YNAB_USER_EMAIL` without regard to case; `None` when
/// no user has it (R-094). The cast keeps the comparison in `citext`; a `text` parameter would
/// make it case-sensitive.
pub async fn sync_user(pool: &PgPool, cfg: &YnabConfig) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("select id from users where email = $1::citext")
        .bind(&cfg.user_email)
        .fetch_optional(pool)
        .await
}

/// The columns of `ynab_sync_state` that `status` reads.
#[derive(sqlx::FromRow)]
struct StateRow {
    plan_id: Option<String>,
    plan_name: Option<String>,
    server_knowledge: Option<i64>,
    last_started_at: Option<DateTime<Utc>>,
    last_finished_at: Option<DateTime<Utc>>,
    last_status: Option<String>,
    last_error: Option<String>,
    last_report: Option<Json<SyncReport>>,
}

/// The stored sync state of `user` with the configured interval (R-092). The first sync is done
/// when a knowledge is stored. A user with no stored state has no plan and no last run.
pub async fn status(
    pool: &PgPool,
    cfg: &YnabConfig,
    user: Uuid,
) -> Result<SyncStatus, sqlx::Error> {
    let row: Option<StateRow> = sqlx::query_as(
        "select plan_id, plan_name, server_knowledge, last_started_at, last_finished_at, \
           last_status, last_error, last_report \
         from ynab_sync_state where user_id = $1",
    )
    .bind(user)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(SyncStatus {
            plan_id: None,
            plan_name: None,
            first_sync_done: false,
            interval_minutes: cfg.interval_minutes,
            last_run: None,
        });
    };
    // A run stores its status and both instants in one statement, so they are set together.
    let last_run = match (row.last_status, row.last_started_at, row.last_finished_at) {
        (Some(status), Some(started_at), Some(finished_at)) => Some(LastRun {
            started_at,
            finished_at,
            status,
            error: row.last_error,
            report: row.last_report.map(|Json(report)| report),
        }),
        _ => None,
    };
    Ok(SyncStatus {
        plan_id: row.plan_id,
        plan_name: row.plan_name,
        first_sync_done: row.server_knowledge.is_some(),
        interval_minutes: cfg.interval_minutes,
        last_run,
    })
}

/// Writes the mode as `"replace"` or `"delta"`.
fn serialize_mode<S: Serializer>(mode: &SyncMode, s: S) -> Result<S::Ok, S::Error> {
    match mode {
        SyncMode::Replace => s.serialize_str("replace"),
        SyncMode::Delta => s.serialize_str("delta"),
    }
}

/// Reads the mode as `serialize_mode` writes it and refuses any other text.
fn deserialize_mode<'de, D: Deserializer<'de>>(d: D) -> Result<SyncMode, D::Error> {
    let text = String::deserialize(d)?;
    match text.as_str() {
        "replace" => Ok(SyncMode::Replace),
        "delta" => Ok(SyncMode::Delta),
        other => Err(serde::de::Error::unknown_variant(
            other,
            &["replace", "delta"],
        )),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Timelike, Utc};
    use serde_json::json;
    use uuid::Uuid;

    use crate::ynab::apply::ApplyStats;
    use crate::ynab::client::YnabError;
    use crate::ynab::model::{MapError, SyncMode};
    use crate::ynab::sync::{
        guard_panic, stored_text, whole_micros, BalanceDifference, LastRun, SyncError, SyncReport,
        SyncStatus,
    };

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

    /// 2026-01-02T03:04:05 UTC with `nanos` nanoseconds after the second.
    fn at_nanos(nanos: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5)
            .unwrap()
            .with_nanosecond(nanos)
            .unwrap()
    }

    // R-163, D-48: the part below one microsecond is cut, not rounded.
    #[test]
    fn run_time_below_a_microsecond_is_cut_not_rounded() {
        assert_eq!(whole_micros(at_nanos(123_456_789)), at_nanos(123_456_000));
    }

    // R-163: the last nanosecond of a second is not carried into the next second.
    #[test]
    fn run_time_at_the_end_of_a_second_stays_in_that_second() {
        assert_eq!(whole_micros(at_nanos(999_999_999)), at_nanos(999_999_000));
    }

    // R-163: a time that is already whole microseconds does not change.
    #[test]
    fn run_time_in_whole_microseconds_is_unchanged() {
        for nanos in [0, 1_000, 123_456_000, 999_999_000] {
            assert_eq!(whole_micros(at_nanos(nanos)), at_nanos(nanos));
        }
    }

    // R-162, D-45, ST-03: a panic becomes `Internal`, whose text does not hold the panic text.
    #[tokio::test]
    async fn panic_in_a_run_becomes_internal_without_the_panic_text() {
        let error = guard_panic::<u32>(async { panic!("tok-secret-123") })
            .await
            .unwrap_err();
        assert!(matches!(error, SyncError::Internal), "{error:?}");
        assert_eq!(error.to_string(), "internal error");
        assert_eq!(stored_text(&error).as_deref(), Some("internal error"));
    }

    // R-162: also a panic after the run has waited once, with a formatted (`String`) payload.
    #[tokio::test]
    async fn panic_after_a_wait_becomes_internal() {
        let token = "tok-secret-123";
        let result = guard_panic::<u32>(async move {
            tokio::task::yield_now().await;
            panic!("request with {token} failed")
        })
        .await;
        assert!(matches!(result, Err(SyncError::Internal)), "{result:?}");
    }

    // R-162, R-085: a run that does not panic keeps its value and its own error.
    #[tokio::test]
    async fn guard_keeps_the_result_of_a_run_without_a_panic() {
        let ok = guard_panic(async { Ok(7_u32) }).await;
        assert!(matches!(ok, Ok(7)), "{ok:?}");

        let failed = guard_panic::<u32>(async { Err(SyncError::Busy) }).await;
        assert!(matches!(failed, Err(SyncError::Busy)), "{failed:?}");

        let failed =
            guard_panic::<u32>(async { Err(SyncError::Plan("no YNAB plan found".to_string())) })
                .await;
        assert!(
            matches!(&failed, Err(SyncError::Plan(text)) if text == "no YNAB plan found"),
            "{failed:?}"
        );
    }

    // R-162, R-085, D-44: a failed run stores its text.
    #[test]
    fn failed_runs_store_their_text() {
        let database = format!("database error: {}", sqlx::Error::PoolClosed);
        for (error, text) in [
            (SyncError::Internal, "internal error"),
            (
                SyncError::Ynab(YnabError::Parse("bad json".to_string())),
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
            (SyncError::Db(sqlx::Error::PoolClosed), database.as_str()),
        ] {
            assert_eq!(stored_text(&error).as_deref(), Some(text), "{error:?}");
        }
    }

    // R-162, D-44: a refused run stores nothing.
    #[test]
    fn refused_runs_store_no_text() {
        for error in [
            SyncError::FirstSyncRequired,
            SyncError::Busy,
            SyncError::PlanChanged {
                stored: "p1".to_string(),
                wanted: "p2".to_string(),
            },
            SyncError::Standby,
        ] {
            assert_eq!(stored_text(&error), None, "{error:?}");
        }
    }
}
