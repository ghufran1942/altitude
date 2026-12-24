//! One sync run: its errors, its report and the stored status.

use chrono::{DateTime, Utc};
use serde::{Serialize, Serializer};
use uuid::Uuid;

use crate::ynab::apply::ApplyStats;
use crate::ynab::client::YnabError;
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
