//! Sync run: standby check, lock, plan check and stored outcome (R-082 to R-094, R-148, R-149).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;
mod fake_ynab;

use std::cell::RefCell;
use std::sync::Once;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::model::SyncMode;
use altitude_backend::ynab::sync::{run_sync, status, sync_user, SyncError, SyncStatus};
use fake_ynab::FakeYnab;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use uuid::Uuid;

const FIXTURE: &str = include_str!("fixtures/ynab/plan_small.json");
const PLAN: &str = "11111111-1111-4111-8111-111111111111";

fn cfg(fake: &FakeYnab, plan: Option<&str>) -> YnabConfig {
    YnabConfig {
        token: Secret::new("tok"),
        user_email: "ann@example.com".to_string(),
        plan_id: plan.map(str::to_string),
        interval_minutes: 30,
        base_url: fake.url(),
        timeout: std::time::Duration::from_secs(5),
    }
}

fn empty_plan(id: &str, knowledge: i64) -> String {
    format!(
        r#"{{"data":{{"plan":{{"id":"{id}","name":"P","currency_format":{{"iso_code":"USD","example_format":"123,456.78","decimal_digits":2,"decimal_separator":".","symbol_first":true,"group_separator":",","currency_symbol":"$","display_symbol":true}}}},"server_knowledge":{knowledge}}}}}"#
    )
}

thread_local! {
    static LOG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Writes to the log of the current thread. A test and its run share one thread.
struct ThreadLog;

impl std::io::Write for ThreadLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        LOG.with_borrow_mut(|log| log.extend_from_slice(bytes));
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The `info` lines that sync runs of this test wrote since the last call.
fn take_run_log() -> Vec<serde_json::Value> {
    let text = String::from_utf8(LOG.take()).unwrap();
    text.lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|v| v["target"] == "altitude_backend::ynab::sync" && v["level"] == "INFO")
        .map(|v| v["fields"].clone())
        .collect()
}

async fn setup() -> (PgPool, common::DbGuard, Uuid) {
    // Before any run, so that every log line of `run_sync` finds this subscriber.
    static SUBSCRIBER: Once = Once::new();
    SUBSCRIBER.call_once(|| {
        let subscriber = tracing_subscriber::fmt().json().with_writer(|| ThreadLog);
        subscriber.with_max_level(tracing::Level::INFO).init();
    });
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let user = sqlx::query_scalar(
        "insert into users (email, password_hash) values ('Ann@Example.com', 'x') returning id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    (pool, guard, user)
}

async fn replace(pool: &PgPool, fake: &FakeYnab, plan: Option<&str>, user: Uuid) {
    run_sync(pool, &cfg(fake, plan), user, SyncMode::Replace)
        .await
        .unwrap();
}

async fn accounts(pool: &PgPool) -> Vec<(Uuid, String)> {
    sqlx::query_as("select id, name from accounts order by name")
        .fetch_all(pool)
        .await
        .unwrap()
}

type State = (
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<String>,
    bool,
    bool,
);

async fn state(pool: &PgPool, user: Uuid) -> State {
    sqlx::query_as(
        "select plan_id, plan_name, server_knowledge, last_status, last_error,
                last_report is not null, last_finished_at >= last_started_at
         from ynab_sync_state where user_id = $1",
    )
    .bind(user)
    .fetch_one(pool)
    .await
    .unwrap()
}

// R-082, R-091, R-092, S3-I6: replace sends no knowledge, stores plan, knowledge and an ok outcome.
#[tokio::test]
async fn replace_run_stores_data_state_and_report() {
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let report = run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Replace)
        .await
        .unwrap();
    let json = serde_json::to_value(&report).unwrap();
    for key in [
        "mode",
        "plan_id",
        "plan_name",
        "server_knowledge",
        "accounts",
        "categories",
        "months",
        "transactions",
        "rounded_amounts",
        "balance_differences",
    ] {
        assert!(json.get(key).is_some(), "report lacks {key}");
    }
    assert_eq!(json["mode"], "replace");
    assert_eq!(json["server_knowledge"], 42);
    assert_eq!(json["plan_id"], PLAN);
    assert_eq!(json["plan_name"], "Household");
    assert_eq!(json["accounts"]["upserted"], 1);
    let names: Vec<String> = accounts(&pool).await.into_iter().map(|a| a.1).collect();
    assert_eq!(names, ["Checking"]);
    // D-2: one account link, with no payee.
    let links: Vec<(String, Uuid, Option<String>)> = sqlx::query_as(
        "select ynab_id, altitude_id, payee_ynab_id from ynab_links where kind = 'account'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let account = accounts(&pool).await[0].0;
    assert_eq!(links, [("a1".to_string(), account, None)]);
    let req = fake.requests();
    assert_eq!(req.len(), 1);
    assert_eq!(req[0].path, format!("/plans/{PLAN}"));
    assert_eq!(req[0].query, "");
    assert_eq!(
        state(&pool, user).await,
        (
            Some(PLAN.into()),
            Some("Household".into()),
            Some(42),
            Some("ok".into()),
            None,
            true,
            true
        )
    );
    guard.drop_db(pool).await;
}

// R-091, R-032: the report counts the amounts that were rounded to cents.
#[tokio::test]
async fn report_counts_rounded_amounts() {
    let (pool, guard, user) = setup().await;
    let body = FIXTURE.replace(r#""balance": 123930,"#, r#""balance": 123935,"#);
    let fake = FakeYnab::start(200, &body).await;
    let report = run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Replace)
        .await
        .unwrap();
    assert_eq!(report.rounded_amounts, 1);
    guard.drop_db(pool).await;
}

// R-092, D-4, ST-42: each ok run, the first and a later one, stores its own times and writes one
// `info` line. The run starts before its YNAB request and finishes after it.
#[tokio::test]
async fn each_ok_run_stores_its_times_and_writes_one_log_line() {
    type Time = chrono::DateTime<chrono::Utc>;
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let mut before = (Time::UNIX_EPOCH, Time::UNIX_EPOCH);
    for run in 1..=2 {
        replace(&pool, &fake, Some(PLAN), user).await;
        // R-082: a replace sends no knowledge, also when one is stored for this plan.
        let request = fake.requests().last().unwrap().clone();
        assert_eq!(request.query, "", "run {run}");
        let (started, finished, updated): (Time, Time, Time) = sqlx::query_as(
            "select last_started_at, last_finished_at, updated_at from ynab_sync_state",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(before.0 <= started && started <= request.at, "run {run}");
        assert!(request.at <= finished, "run {run}");
        assert!(before.1 < updated, "run {run}: updated_at");
        before = (finished, updated);

        let log = take_run_log();
        assert_eq!(log.len(), 1, "run {run}: {log:?}");
        assert_eq!(log[0]["message"], "ynab sync finished");
        assert_eq!(log[0]["mode"], "Replace");
        assert!(log[0]["accounts"].as_str().unwrap().contains("upserted: 1"));
        for area in ["categories", "months", "transactions"] {
            assert!(log[0][area].is_string(), "{area}");
        }
        assert_eq!(log[0]["rounded_amounts"], 0);
        assert_eq!(
            log[0]["duration_ms"],
            (finished - started).num_milliseconds()
        );
    }
    guard.drop_db(pool).await;
}

// R-148: replace of an empty plan clears the budget rows and stores the knowledge.
#[tokio::test]
async fn replace_of_empty_plan_clears_rows_and_stores_knowledge() {
    let (pool, guard, user) = setup().await;
    replace(
        &pool,
        &FakeYnab::start(200, FIXTURE).await,
        Some(PLAN),
        user,
    )
    .await;
    assert_eq!(accounts(&pool).await.len(), 1);
    let fake = FakeYnab::start(200, &empty_plan("p1", 5)).await;
    let report = run_sync(&pool, &cfg(&fake, Some("p1")), user, SyncMode::Replace)
        .await
        .unwrap();
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["accounts"]["upserted"], 0);
    assert_eq!(json["accounts"]["archived"], 0);
    assert_eq!(json["rounded_amounts"], 0);
    assert_eq!(json["balance_differences"], serde_json::json!([]));
    assert!(accounts(&pool).await.is_empty());
    assert_eq!(state(&pool, user).await.2, Some(5));
    guard.drop_db(pool).await;
}

// R-083, D-5: delta sends the stored knowledge and stores the new one, for the plan of
// YNAB_PLAN_ID or, when that is unset, the stored plan.
#[tokio::test]
async fn delta_run_sends_stored_knowledge_and_stores_new() {
    let (pool, guard, user) = setup().await;
    replace(
        &pool,
        &FakeYnab::start(200, FIXTURE).await,
        Some(PLAN),
        user,
    )
    .await;
    for (plan, sent, stored) in [(Some(PLAN), 42, 43), (None, 43, 44)] {
        let fake = FakeYnab::start(200, &empty_plan(PLAN, stored)).await;
        let report = run_sync(&pool, &cfg(&fake, plan), user, SyncMode::Delta)
            .await
            .unwrap();
        assert_eq!(serde_json::to_value(&report).unwrap()["mode"], "delta");
        let req = fake.requests();
        assert_eq!(req.len(), 1);
        assert_eq!(req[0].path, format!("/plans/{PLAN}"));
        assert_eq!(req[0].query, format!("last_knowledge_of_server={sent}"));
        assert_eq!(state(&pool, user).await.2, Some(stored));
    }
    guard.drop_db(pool).await;
}

// R-035, R-063, R-069, D-18, D-30: a run maps the export in its own mode. A delta keeps the
// order of an existing account and accepts a null currency format; a replace refuses it.
#[tokio::test]
async fn each_run_maps_the_export_in_its_own_mode() {
    let (pool, guard, user) = setup().await;
    let first = r#""accounts": [{"id": "a0", "name": "Old", "type": "cash", "on_budget": true,
        "closed": false, "balance": 0, "cleared_balance": 0, "uncleared_balance": 0,
        "deleted": false},"#;
    let two = FIXTURE.replace(r#""accounts": ["#, first);
    let fake = FakeYnab::start(200, &two).await;
    replace(&pool, &fake, Some(PLAN), user).await;

    let mut one: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    one["data"]["plan"]["accounts"][0]["name"] = "Renamed".into();
    one["data"]["plan"]["currency_format"] = serde_json::Value::Null;
    let fake = FakeYnab::start(200, &one.to_string()).await;
    run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Delta)
        .await
        .unwrap();
    let rows: Vec<(String, i32)> =
        sqlx::query_as("select name, sort_order from accounts order by sort_order")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows, [("Old".to_string(), 0), ("Renamed".to_string(), 1)]);

    let err = run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Replace)
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "YNAB plan currency format is unknown");
    guard.drop_db(pool).await;
}

// ST-25: the stored state and the accounts of another user are neither read nor changed, also
// when a link names an account of that user.
#[tokio::test]
async fn delta_does_not_use_another_users_state_or_account() {
    let (pool, guard, user) = setup().await;
    let bob: Uuid = sqlx::query_scalar(
        "with bob as (insert into users (email, password_hash) values ('bob@example.com', 'x')
                      returning id),
              state as (insert into ynab_sync_state (user_id, plan_id, server_knowledge)
                        select id, $1, 9 from bob)
         insert into accounts (user_id, name) select id, 'Bob' from bob returning id",
    )
    .bind(PLAN)
    .fetch_one(&pool)
    .await
    .unwrap();
    let fake = FakeYnab::start(200, FIXTURE).await;
    let config = cfg(&fake, Some(PLAN));
    let err = run_sync(&pool, &config, user, SyncMode::Delta)
        .await
        .unwrap_err();
    assert!(matches!(err, SyncError::FirstSyncRequired), "{err:?}");
    assert!(fake.requests().is_empty());

    replace(&pool, &fake, Some(PLAN), user).await;
    sqlx::query("update ynab_links set altitude_id = $1")
        .bind(bob)
        .execute(&pool)
        .await
        .unwrap();
    run_sync(&pool, &config, user, SyncMode::Delta)
        .await
        .unwrap();
    let name: String = sqlx::query_scalar("select name from accounts where id = $1")
        .bind(bob)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Bob");
    guard.drop_db(pool).await;
}

// R-084: delta with no stored knowledge is refused before any request.
#[tokio::test]
async fn delta_without_first_sync_returns_first_sync_required() {
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let err = run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Delta)
        .await
        .unwrap_err();
    assert!(matches!(err, SyncError::FirstSyncRequired), "{err:?}");
    assert!(fake.requests().is_empty());
    guard.drop_db(pool).await;
}

// R-089, D-5: delta with another YNAB_PLAN_ID is refused; replace uses the new plan.
#[tokio::test]
async fn plan_change_refuses_delta_and_replace_uses_new_plan() {
    let (pool, guard, user) = setup().await;
    replace(
        &pool,
        &FakeYnab::start(200, FIXTURE).await,
        Some(PLAN),
        user,
    )
    .await;
    let fake = FakeYnab::start(200, &empty_plan("p2", 7)).await;
    let err = run_sync(&pool, &cfg(&fake, Some("p2")), user, SyncMode::Delta)
        .await
        .unwrap_err();
    match err {
        SyncError::PlanChanged { stored, wanted } => {
            assert_eq!((stored.as_str(), wanted.as_str()), (PLAN, "p2"));
        }
        other => panic!("{other:?}"),
    }
    assert!(fake.requests().is_empty());
    replace(&pool, &fake, Some("p2"), user).await;
    assert_eq!(fake.requests()[0].path, "/plans/p2");
    let s = state(&pool, user).await;
    assert_eq!((s.0.as_deref(), s.2), (Some("p2"), Some(7)));
    guard.drop_db(pool).await;
}

// R-149: a delta with no changed entity changes no row and stores the knowledge.
#[tokio::test]
async fn empty_delta_changes_no_row_and_stores_knowledge() {
    let (pool, guard, user) = setup().await;
    replace(
        &pool,
        &FakeYnab::start(200, FIXTURE).await,
        Some(PLAN),
        user,
    )
    .await;
    let rows = "select jsonb_build_array((select jsonb_agg(to_jsonb(a)) from accounts a),
                                         (select jsonb_agg(to_jsonb(l)) from ynab_links l))";
    let before: serde_json::Value = sqlx::query_scalar(rows).fetch_one(&pool).await.unwrap();
    let fake = FakeYnab::start(200, &empty_plan(PLAN, 44)).await;
    run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Delta)
        .await
        .unwrap();
    let after: serde_json::Value = sqlx::query_scalar(rows).fetch_one(&pool).await.unwrap();
    assert_eq!(after, before);
    assert_eq!(state(&pool, user).await.2, Some(44));
    guard.drop_db(pool).await;
}

/// Every budget row, link and payee, as one value.
async fn snapshot(pool: &PgPool) -> serde_json::Value {
    sqlx::query_scalar(
        "select jsonb_build_object(
           'accounts', (select jsonb_agg(to_jsonb(t) order by t.id) from accounts t),
           'envelopes', (select jsonb_agg(to_jsonb(t) order by t.id) from envelopes t),
           'transactions', (select jsonb_agg(to_jsonb(t) order by t.id) from transactions t),
           'allocations', (select jsonb_agg(to_jsonb(t) order by t.id) from allocations t),
           'links', (select jsonb_agg(to_jsonb(t) order by t.kind, t.ynab_id) from ynab_links t),
           'payees', (select jsonb_agg(to_jsonb(t) order by t.ynab_id) from ynab_payees t))",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

// R-085, R-092: a YNAB 401 changes no data and stores the error, also on the first run.
#[tokio::test]
async fn ynab_failure_keeps_data_and_stores_error() {
    let (pool, guard, user) = setup().await;
    let body = r#"{"error":{"id":"401","name":"not_authorized","detail":"x"}}"#;
    let denied = FakeYnab::start(401, body).await;
    let expected = "YNAB HTTP 401 (401 not_authorized): token invalid or revoked";
    let config = cfg(&denied, Some(PLAN));
    run_sync(&pool, &config, user, SyncMode::Replace)
        .await
        .unwrap_err();
    let first = state(&pool, user).await;
    assert_eq!((first.2, first.3.as_deref()), (None, Some("error")));
    assert_eq!(first.4.as_deref(), Some(expected));
    assert_eq!((first.5, first.6), (false, true));

    let fake = FakeYnab::start(200, FIXTURE).await;
    replace(&pool, &fake, Some(PLAN), user).await;
    let before = snapshot(&pool).await;
    type Time = chrono::DateTime<chrono::Utc>;
    let (ok_finished, ok_updated): (Time, Time) =
        sqlx::query_as("select last_finished_at, updated_at from ynab_sync_state")
            .fetch_one(&pool)
            .await
            .unwrap();
    take_run_log();
    let err = run_sync(&pool, &config, user, SyncMode::Delta)
        .await
        .unwrap_err();
    assert!(matches!(err, SyncError::Ynab(_)), "{err:?}");
    assert_eq!(snapshot(&pool).await, before);
    let s = state(&pool, user).await;
    assert_eq!(
        (s.0.as_deref(), s.1.as_deref()),
        (Some(PLAN), Some("Household"))
    );
    assert_eq!((s.2, s.3.as_deref()), (Some(42), Some("error")));
    let text = s.4.unwrap();
    assert_eq!(text, expected);
    assert_eq!(text, err.to_string());
    assert_eq!((s.5, s.6), (false, true));
    let started_later: bool =
        sqlx::query_scalar("select last_started_at >= $1 from ynab_sync_state")
            .bind(ok_finished)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(started_later, "the failed run kept the earlier start time");
    // The run starts before its YNAB request and finishes after it; it writes one `info` line
    // with mode, error and duration (ST-42).
    let request = denied.requests().last().unwrap().at;
    let (started, finished, updated): (Time, Time, Time) =
        sqlx::query_as("select last_started_at, last_finished_at, updated_at from ynab_sync_state")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(started <= request && request <= finished);
    assert!(ok_updated < updated, "updated_at");
    let line = serde_json::json!({"message": "ynab sync failed", "mode": "Delta", "error": text,
        "duration_ms": (finished - started).num_milliseconds()});
    assert_eq!(take_run_log(), [line]);
    guard.drop_db(pool).await;
}

// R-085, R-092, D-30: a MapError after the fetch changes no data and stores its text.
#[tokio::test]
async fn map_failure_keeps_data_and_stores_error() {
    let (pool, guard, user) = setup().await;
    replace(
        &pool,
        &FakeYnab::start(200, FIXTURE).await,
        Some(PLAN),
        user,
    )
    .await;
    let before = snapshot(&pool).await;
    let body = empty_plan(PLAN, 43).replace(r#""decimal_digits":2"#, r#""decimal_digits":3"#);
    let fake = FakeYnab::start(200, &body).await;
    let err = run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Delta)
        .await
        .unwrap_err();
    assert!(matches!(err, SyncError::Map(_)), "{err:?}");
    assert_eq!(snapshot(&pool).await, before);
    let s = state(&pool, user).await;
    assert_eq!((s.2, s.3.as_deref()), (Some(42), Some("error")));
    assert_eq!(
        s.4.as_deref(),
        Some("YNAB plan currency USD uses 3 decimal digits; Altitude supports at most 2")
    );
    assert!(!s.5);
    guard.drop_db(pool).await;
}

// R-082, R-085, D-9: the outcome is written in the transaction of the data, so a failure to
// write it takes the data back too.
#[tokio::test]
async fn failure_to_store_the_outcome_rolls_back_the_data() {
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    replace(&pool, &fake, Some(PLAN), user).await;
    sqlx::raw_sql(
        "create function boom() returns trigger language plpgsql as
           $$ begin raise exception 'boom'; end $$;
         create trigger boom before insert on ynab_sync_state for each row
           when (new.last_status = 'ok') execute function boom();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = snapshot(&pool).await;
    let err = run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Replace)
        .await
        .unwrap_err();
    assert!(matches!(err, SyncError::Db(_)), "{err:?}");
    assert_eq!(snapshot(&pool).await, before);
    let s = state(&pool, user).await;
    assert_eq!((s.2, s.3.as_deref()), (Some(42), Some("error")));
    guard.drop_db(pool).await;
}

// R-084, R-089, D-9: a refused run is not a run; it stores no outcome.
#[tokio::test]
async fn refused_run_stores_no_outcome() {
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Delta)
        .await
        .unwrap_err();
    let rows: i64 = sqlx::query_scalar("select count(*) from ynab_sync_state")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 0);
    replace(&pool, &fake, Some(PLAN), user).await;
    let before = state(&pool, user).await;
    run_sync(&pool, &cfg(&fake, Some("p2")), user, SyncMode::Delta)
        .await
        .unwrap_err();
    assert_eq!(state(&pool, user).await, before);
    guard.drop_db(pool).await;
}

// R-085, R-092: a database failure after replace_all brings every row back.
#[tokio::test]
async fn database_failure_rolls_back_the_whole_run() {
    let (pool, guard, user) = setup().await;
    replace(
        &pool,
        &FakeYnab::start(200, FIXTURE).await,
        Some(PLAN),
        user,
    )
    .await;
    let delta = FakeYnab::start(200, &empty_plan(PLAN, 43)).await;
    run_sync(&pool, &cfg(&delta, Some(PLAN)), user, SyncMode::Delta)
        .await
        .unwrap();
    sqlx::raw_sql(
        "insert into accounts (user_id, name) select id, 'Manual' from users;
         insert into envelopes (user_id, name) select id, 'Food' from users;
         insert into transactions (user_id, account_id, date, amount_cents)
           select user_id, id, '2026-01-02', -500 from accounts where name = 'Manual';
         insert into allocations (user_id, month, envelope_id, amount_cents)
           select user_id, '2026-01', id, 900 from envelopes where name = 'Food';
         insert into ynab_payees (user_id, ynab_id, name) select id, 'py', 'Shop' from users;
         create function boom() returns trigger language plpgsql as
           $$ begin raise exception 'boom'; end $$;
         create trigger boom before insert on accounts for each row execute function boom();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = snapshot(&pool).await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let err = run_sync(&pool, &cfg(&fake, Some(PLAN)), user, SyncMode::Replace)
        .await
        .unwrap_err();
    assert!(matches!(err, SyncError::Db(_)), "{err:?}");
    assert_eq!(snapshot(&pool).await, before);
    let s = state(&pool, user).await;
    assert_eq!((s.2, s.3.as_deref()), (Some(43), Some("error")));
    let text = s.4.unwrap();
    assert!(
        text.starts_with("database error: ") && text.contains("boom"),
        "{text}"
    );
    assert_eq!((s.5, s.6), (false, true));
    guard.drop_db(pool).await;
}

/// Holds the advisory lock of `user` until the returned transaction ends.
async fn hold_lock(pool: &PgPool, user: Uuid) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock(84211, hashtext($1::uuid::text))")
        .bind(user)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx
}

async fn state_rows(pool: &PgPool) -> serde_json::Value {
    sqlx::query_scalar("select coalesce(jsonb_agg(to_jsonb(t)), '[]') from ynab_sync_state t")
        .fetch_one(pool)
        .await
        .unwrap()
}

// R-086, D-8: while another transaction holds the user's lock, a run of either mode is Busy,
// sends no request and stores no outcome; after the release it runs.
#[tokio::test]
async fn run_with_lock_held_returns_busy() {
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let config = cfg(&fake, Some(PLAN));

    // Delta too: the lock comes before the first-sync check (D-9).
    let held = hold_lock(&pool, user).await;
    for mode in [SyncMode::Delta, SyncMode::Replace] {
        let err = run_sync(&pool, &config, user, mode).await.unwrap_err();
        assert!(matches!(err, SyncError::Busy), "{mode:?}: {err:?}");
        assert_eq!(err.to_string(), "a sync is already running");
    }
    assert!(fake.requests().is_empty());
    assert_eq!(state_rows(&pool).await, serde_json::json!([]));
    held.rollback().await.unwrap();

    replace(&pool, &fake, Some(PLAN), user).await;
    let before = (snapshot(&pool).await, state_rows(&pool).await);
    let held = hold_lock(&pool, user).await;
    for mode in [SyncMode::Delta, SyncMode::Replace] {
        let err = run_sync(&pool, &config, user, mode).await.unwrap_err();
        assert!(matches!(err, SyncError::Busy), "{mode:?}: {err:?}");
    }
    assert_eq!(fake.requests().len(), 1);
    assert_eq!((snapshot(&pool).await, state_rows(&pool).await), before);
    held.rollback().await.unwrap();
    guard.drop_db(pool).await;
}

// R-086, D-8: the lock is per user, and a run holds it in the transaction that writes.
#[tokio::test]
async fn run_holds_its_own_users_lock_while_it_writes() {
    let (pool, guard, user) = setup().await;
    sqlx::raw_sql(
        "create function need_lock() returns trigger language plpgsql as $$
         begin
           if not exists (select 1 from pg_locks where locktype = 'advisory' and granted
                          and pid = pg_backend_pid() and classid = 84211
                          and objid = hashtext(new.user_id::text)::oid and objsubid = 2) then
             raise exception 'write without the user lock';
           end if;
           return new;
         end $$;
         create trigger need_lock before insert on accounts
           for each row execute function need_lock();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let held = hold_lock(&pool, Uuid::new_v4()).await;
    replace(
        &pool,
        &FakeYnab::start(200, FIXTURE).await,
        Some(PLAN),
        user,
    )
    .await;
    assert_eq!(accounts(&pool).await.len(), 1);
    held.rollback().await.unwrap();
    guard.drop_db(pool).await;
}

// R-087, D-8: on a database in recovery a run is Standby before any other check, sends no
// request and stores no outcome.
#[tokio::test]
async fn run_on_standby_returns_standby() {
    let (pool, guard, user) = setup().await;
    let db: String = sqlx::query_scalar("select current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(&format!(
        "create schema fake;
         create function fake.pg_is_in_recovery() returns boolean language sql as 'select true';
         alter database {db} set search_path = fake, public, pg_catalog;"
    ))
    .execute(&pool)
    .await
    .unwrap();
    // The search path applies to new connections only.
    let standby = PgPoolOptions::new()
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap();
    let in_recovery: bool = sqlx::query_scalar("select pg_is_in_recovery()")
        .fetch_one(&standby)
        .await
        .unwrap();
    assert!(in_recovery);
    let fake = FakeYnab::start(200, FIXTURE).await;
    // With the lock held, so that a lock check before the standby check would answer Busy.
    let held = hold_lock(&pool, user).await;
    for mode in [SyncMode::Replace, SyncMode::Delta] {
        let err = run_sync(&standby, &cfg(&fake, Some(PLAN)), user, mode)
            .await
            .unwrap_err();
        assert!(matches!(err, SyncError::Standby), "{mode:?}: {err:?}");
        assert_eq!(err.to_string(), "the server is a read-only standby");
    }
    assert!(fake.requests().is_empty());
    assert_eq!(state_rows(&pool).await, serde_json::json!([]));
    assert!(accounts(&pool).await.is_empty());
    held.rollback().await.unwrap();
    standby.close().await;
    guard.drop_db(pool).await;
}

/// The stored start and finish times of the only state row.
async fn run_times(
    pool: &PgPool,
) -> (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>) {
    sqlx::query_as("select last_started_at, last_finished_at from ynab_sync_state")
        .fetch_one(pool)
        .await
        .unwrap()
}

// R-092, D-4, architecture SyncStatus: before a run the status is empty; after a run it holds the
// stored outcome. A failed run keeps the plan and the first sync and drops the report.
#[tokio::test]
async fn status_reports_stored_outcome() {
    let (pool, guard, user) = setup().await;
    let denied = FakeYnab::start(503, r#"{"error":{"id":"503","name":"unavailable"}}"#).await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let mut config = cfg(&fake, Some(PLAN));
    config.interval_minutes = 45;
    let empty = SyncStatus {
        plan_id: None,
        plan_name: None,
        first_sync_done: false,
        interval_minutes: 45,
        last_run: None,
    };
    assert_eq!(status(&pool, &config, user).await.unwrap(), empty);

    // A failed first run: a last run, but no plan and no first sync.
    let err = run_sync(&pool, &cfg(&denied, Some(PLAN)), user, SyncMode::Replace)
        .await
        .unwrap_err();
    let s = status(&pool, &config, user).await.unwrap();
    assert_eq!((s.plan_id, s.plan_name), (None, None));
    assert!(!s.first_sync_done);
    let run = s.last_run.unwrap();
    assert_eq!((run.started_at, run.finished_at), run_times(&pool).await);
    assert_eq!(run.status, "error");
    assert_eq!(run.error, Some(err.to_string()));
    assert_eq!(run.report, None);

    let report = run_sync(&pool, &config, user, SyncMode::Replace)
        .await
        .unwrap();
    let s = status(&pool, &config, user).await.unwrap();
    assert_eq!(s.plan_id.as_deref(), Some(PLAN));
    assert_eq!(s.plan_name.as_deref(), Some("Household"));
    assert!(s.first_sync_done);
    assert_eq!(s.interval_minutes, 45);
    let run = s.last_run.unwrap();
    assert_eq!((run.started_at, run.finished_at), run_times(&pool).await);
    assert!(run.finished_at >= run.started_at);
    assert_eq!(run.status, "ok");
    assert_eq!(run.error, None);
    assert_eq!(run.report, Some(report));

    // An ok delta run: its report is read back with its mode.
    let report = run_sync(&pool, &config, user, SyncMode::Delta)
        .await
        .unwrap();
    assert_eq!(report.mode, SyncMode::Delta);
    let s = status(&pool, &config, user).await.unwrap();
    let run = s.last_run.unwrap();
    assert_eq!((run.status.as_str(), run.error), ("ok", None));
    assert_eq!(run.report, Some(report));

    let err = run_sync(&pool, &cfg(&denied, Some(PLAN)), user, SyncMode::Delta)
        .await
        .unwrap_err();
    let s = status(&pool, &config, user).await.unwrap();
    assert_eq!(s.plan_id.as_deref(), Some(PLAN));
    assert_eq!(s.plan_name.as_deref(), Some("Household"));
    assert!(s.first_sync_done);
    let run = s.last_run.unwrap();
    assert_eq!((run.started_at, run.finished_at), run_times(&pool).await);
    assert_eq!(run.status, "error");
    assert_eq!(run.error, Some(err.to_string()));
    assert_eq!(run.report, None);

    // The state of one user is not the status of another.
    let other = status(&pool, &config, Uuid::new_v4()).await.unwrap();
    assert_eq!(other, empty);
    guard.drop_db(pool).await;
}

// R-094, A1: the user whose email equals YNAB_USER_EMAIL ignoring case; none on no match.
#[tokio::test]
async fn sync_user_matches_email_ignoring_case() {
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let mut config = cfg(&fake, None);
    let bob: Uuid = sqlx::query_scalar(
        "insert into users (email, password_hash) values ('bob@example.com', 'x') returning id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    for (email, want) in [
        ("ann@example.COM", Some(user)),
        ("BOB@EXAMPLE.COM", Some(bob)),
        ("nobody@x", None),
        // Equality, not a pattern or a part of the address.
        ("an_@example.com", None),
        ("%@example.com", None),
        ("ann@example.co", None),
    ] {
        config.user_email = email.to_string();
        assert_eq!(sync_user(&pool, &config).await.unwrap(), want, "{email}");
    }
    assert!(fake.requests().is_empty());
    guard.drop_db(pool).await;
}
