//! Sync run: standby check, lock, plan check and stored outcome (R-082 to R-094, R-148, R-149).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;
mod fake_ynab;

use std::cell::RefCell;
use std::sync::Once;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::model::SyncMode;
use altitude_backend::ynab::sync::run_sync;
use fake_ynab::FakeYnab;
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
