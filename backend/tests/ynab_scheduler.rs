//! The scheduler tick: skip reasons, delta run and plan change (R-095, R-096, R-165), and the
//! loop that ticks once per period (R-097).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;
mod fake_ynab;

use std::cell::RefCell;
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::model::SyncMode;
use altitude_backend::ynab::scheduler::{run_every, tick, SkipReason, Tick};
use altitude_backend::ynab::sync::{run_sync, SyncError};
use fake_ynab::FakeYnab;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use tokio::task::JoinHandle;
use uuid::Uuid;

const FIXTURE: &str = include_str!("fixtures/ynab/plan_small.json");
const PLAN: &str = "11111111-1111-4111-8111-111111111111";

thread_local! {
    static LOG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Writes to the log of the current thread. A test and its tick share one thread.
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

/// The fields of the `warn` lines that the backend wrote since the last call.
fn take_warnings() -> Vec<serde_json::Value> {
    let text = String::from_utf8(LOG.take()).unwrap();
    let parsed = |line| serde_json::from_str(line).unwrap();
    let entries: Vec<serde_json::Value> = text.lines().map(parsed).collect();
    let of_backend = |entry: &&serde_json::Value| {
        let target = entry["target"].as_str().unwrap();
        entry["level"] == "WARN" && target.starts_with("altitude_backend")
    };
    let warnings = entries.iter().filter(of_backend);
    warnings.map(|entry| entry["fields"].clone()).collect()
}

fn cfg(fake: &FakeYnab, plan: &str) -> YnabConfig {
    cfg_at(fake.url(), plan)
}

fn cfg_at(base_url: String, plan: &str) -> YnabConfig {
    YnabConfig {
        token: Secret::new("tok"),
        user_email: "ann@example.com".to_string(),
        plan_id: Some(plan.to_string()),
        interval_minutes: 30,
        base_url,
        timeout: std::time::Duration::from_secs(5),
    }
}

/// A new database with the user of `cfg`, before any sync.
async fn setup() -> (PgPool, common::DbGuard, Uuid) {
    static SUBSCRIBER: Once = Once::new();
    SUBSCRIBER.call_once(|| {
        let subscriber = tracing_subscriber::fmt().json().with_writer(|| ThreadLog);
        subscriber.with_max_level(tracing::Level::WARN).init();
    });
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let user = sqlx::query_scalar(
        "insert into users (email, password_hash) values ('ann@example.com', 'x') returning id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    (pool, guard, user)
}

/// The first sync of the fixture as plan `plan`: knowledge 42.
async fn first_sync(pool: &PgPool, user: Uuid, plan: &str) {
    let fake = FakeYnab::start(200, &FIXTURE.replace(PLAN, plan)).await;
    run_sync(pool, &cfg(&fake, plan), user, SyncMode::Replace)
        .await
        .unwrap();
}

/// What a tick did, as one comparable text.
fn outcome(tick: &Tick) -> String {
    match tick {
        Tick::Ran(Ok(_)) => "ran".to_string(),
        Tick::Ran(Err(err)) => format!("failed: {err}"),
        Tick::Skipped(SkipReason::Standby) => "skipped: standby".to_string(),
        Tick::Skipped(SkipReason::NoUser) => "skipped: no user".to_string(),
        Tick::Skipped(SkipReason::FirstSyncNotDone) => "skipped: no first sync".to_string(),
        Tick::Skipped(SkipReason::Busy) => "skipped: busy".to_string(),
    }
}

/// The control of a skip: the same database runs once the reason is gone.
async fn assert_runs(pool: &PgPool) {
    let fake = FakeYnab::start(200, FIXTURE).await;
    assert_eq!(outcome(&tick(pool, &cfg(&fake, PLAN)).await), "ran");
    assert_eq!(fake.requests().len(), 1);
}

/// The state row, or null when there is none.
async fn state(pool: &PgPool) -> serde_json::Value {
    sqlx::query_scalar("select (select to_jsonb(t) from ynab_sync_state t)")
        .fetch_one(pool)
        .await
        .map(|row: Option<serde_json::Value>| row.unwrap_or_default())
        .unwrap()
}

async fn account_names(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("select name from accounts order by name")
        .fetch_all(pool)
        .await
        .unwrap()
}

// R-095, D-22: no user has the configured email.
#[tokio::test]
async fn tick_without_the_sync_user_is_skipped_without_a_request() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, PLAN).await;
    let before = state(&pool).await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let mut config = cfg(&fake, PLAN);
    config.user_email = "nobody@example.com".to_string();
    assert_eq!(outcome(&tick(&pool, &config).await), "skipped: no user");
    assert!(fake.requests().is_empty());
    assert_eq!(state(&pool).await, before);
    assert_runs(&pool).await;
    guard.drop_db(pool).await;
}

// R-095, D-22, A3: no state, and a state from a failed first run that holds no knowledge.
#[tokio::test]
async fn tick_before_the_first_sync_is_skipped_without_a_request() {
    let (pool, guard, user) = setup().await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let skipped = tick(&pool, &cfg(&fake, PLAN)).await;
    assert_eq!(outcome(&skipped), "skipped: no first sync");
    assert!(fake.requests().is_empty());
    assert!(state(&pool).await.is_null());

    let down = FakeYnab::start(503, "").await;
    run_sync(&pool, &cfg(&down, PLAN), user, SyncMode::Replace)
        .await
        .unwrap_err();
    let before = state(&pool).await;
    let skipped = tick(&pool, &cfg(&fake, PLAN)).await;
    assert_eq!(outcome(&skipped), "skipped: no first sync");
    assert!(fake.requests().is_empty());
    assert_eq!(state(&pool).await, before);
    first_sync(&pool, user, PLAN).await;
    assert_runs(&pool).await;
    guard.drop_db(pool).await;
}

// R-095, D-8, A4: another transaction holds the user's lock.
#[tokio::test]
async fn tick_while_a_sync_runs_is_skipped_without_a_request() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, PLAN).await;
    let before = state(&pool).await;
    let mut held = pool.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock(84211, hashtext($1::uuid::text))")
        .bind(user)
        .execute(&mut *held)
        .await
        .unwrap();
    let fake = FakeYnab::start(200, FIXTURE).await;
    let skipped = tick(&pool, &cfg(&fake, PLAN)).await;
    assert_eq!(outcome(&skipped), "skipped: busy");
    assert!(fake.requests().is_empty());
    assert_eq!(state(&pool).await, before);
    held.rollback().await.unwrap();
    assert_runs(&pool).await;
    guard.drop_db(pool).await;
}

// R-095, D-8: a database in recovery, here through a function that shadows the built-in one.
#[tokio::test]
async fn tick_on_standby_is_skipped_without_a_request() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, PLAN).await;
    assert_runs(&pool).await;
    let before = state(&pool).await;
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
    let fake = FakeYnab::start(200, FIXTURE).await;
    let skipped = tick(&standby, &cfg(&fake, PLAN)).await;
    assert_eq!(outcome(&skipped), "skipped: standby");
    assert!(fake.requests().is_empty());
    assert_eq!(state(&pool).await, before);
    standby.close().await;
    guard.drop_db(pool).await;
}

// R-096, R-085, D-22, S1-I34: a tick runs a delta. A 503 is stored and logged once at `warn`,
// changes no data, and the next tick tries again.
#[tokio::test]
async fn tick_runs_a_delta_and_stores_and_logs_a_failure() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, PLAN).await;
    let next = FIXTURE.replace(r#""server_knowledge": 42"#, r#""server_knowledge": 43"#);
    assert_ne!(next, FIXTURE);
    let fake = FakeYnab::start(200, &next).await;
    let ran = tick(&pool, &cfg(&fake, PLAN)).await;
    let Tick::Ran(Ok(report)) = ran else {
        panic!("{}", outcome(&ran));
    };
    assert_eq!(
        (report.mode, report.server_knowledge),
        (SyncMode::Delta, 43)
    );
    let requests = fake.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, format!("/plans/{PLAN}"));
    assert_eq!(requests[0].query, "last_knowledge_of_server=42");
    assert_eq!(state(&pool).await["server_knowledge"], 43);
    assert!(take_warnings().is_empty());

    let names = account_names(&pool).await;
    let body = r#"{"error":{"id":"503","name":"service_unavailable","detail":"x"}}"#;
    let down = FakeYnab::start(503, body).await;
    let failed = tick(&pool, &cfg(&down, PLAN)).await;
    let text = "YNAB HTTP 503 (503 service_unavailable): retry later";
    assert!(matches!(failed, Tick::Ran(Err(SyncError::Ynab(_)))));
    assert_eq!(outcome(&failed), format!("failed: {text}"));
    assert_eq!(down.requests().len(), 1);
    let stored = state(&pool).await;
    assert_eq!(stored["last_status"], "error");
    assert_eq!(stored["last_error"], text);
    assert_eq!(stored["server_knowledge"], 43);
    assert_eq!(account_names(&pool).await, names);
    let warnings = take_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");

    let again = FakeYnab::start(200, &next).await;
    assert_eq!(outcome(&tick(&pool, &cfg(&again, PLAN)).await), "ran");
    assert_eq!(state(&pool).await["last_status"], "ok");
    guard.drop_db(pool).await;
}

// R-165, D-5, D-44: stored `p1`, configured `p2`.
#[tokio::test]
async fn tick_with_a_changed_plan_sends_nothing_stores_nothing_and_warns_once() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, "p1").await;
    let before = state(&pool).await;
    assert_eq!(before["plan_id"], "p1");
    take_warnings();
    let fake = FakeYnab::start(200, FIXTURE).await;
    let ran = tick(&pool, &cfg(&fake, "p2")).await;
    assert!(
        matches!(&ran, Tick::Ran(Err(SyncError::PlanChanged { stored, wanted }))
            if stored == "p1" && wanted == "p2"),
        "{}",
        outcome(&ran)
    );
    assert!(fake.requests().is_empty());
    assert_eq!(state(&pool).await, before);
    let warnings = take_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let text = r#"YNAB_PLAN_ID changed from p1 to p2: send {"replace": true}"#;
    let mut values = warnings[0].as_object().unwrap().values();
    assert!(
        values.any(|v| v.as_str().is_some_and(|s| s.contains(text))),
        "{warnings:?}"
    );
    guard.drop_db(pool).await;
}

/// A fake that signals the path and query of each request as it arrives. It gives the listed
/// `(status, body)` answers in order and never answers a later request, so the tick that sent
/// that request stays open and stores nothing.
async fn signalling_fake(answers: Vec<(u16, String)>) -> (String, UnboundedReceiver<String>) {
    let (send, seen) = unbounded_channel();
    let answers = Arc::new(Mutex::new(answers.into_iter()));
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| async move {
        let answer = answers.lock().unwrap().next();
        send.send(uri.to_string()).unwrap();
        match answer {
            Some((status, body)) => (axum::http::StatusCode::from_u16(status).unwrap(), body),
            None => std::future::pending().await,
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, seen)
}

/// The next request of the loop. Fails when the loop ends instead, because it never returns.
async fn next_request(
    seen: &mut UnboundedReceiver<String>,
    scheduler: &mut JoinHandle<()>,
) -> String {
    tokio::select! {
        request = seen.recv() => request.unwrap(),
        end = scheduler => panic!("run_every ended: {end:?}"),
    }
}

/// Starts `run_every` for a fake at `url`.
fn start_loop(pool: &PgPool, url: String, period: Duration) -> JoinHandle<()> {
    let fake_cfg = cfg_at(url, PLAN);
    tokio::spawn(run_every(pool.clone(), fake_cfg, period))
}

async fn stop_loop(scheduler: JoinHandle<()>) {
    scheduler.abort();
    assert!(scheduler.await.unwrap_err().is_cancelled());
}

// R-097, D-22: the loop ticks again and again, and each tick is a delta sync from the
// knowledge that the tick before it stored. The test checks no time.
#[tokio::test]
async fn loop_runs_one_delta_after_another() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, PLAN).await;
    let next = FIXTURE.replace(r#""server_knowledge": 42"#, r#""server_knowledge": 43"#);
    assert_ne!(next, FIXTURE);
    let (url, mut seen) = signalling_fake(vec![(200, next)]).await;
    let mut scheduler = start_loop(&pool, url, Duration::from_millis(10));
    let first = next_request(&mut seen, &mut scheduler).await;
    assert_eq!(first, format!("/plans/{PLAN}?last_knowledge_of_server=42"));
    let second = next_request(&mut seen, &mut scheduler).await;
    assert_eq!(second, format!("/plans/{PLAN}?last_knowledge_of_server=43"));
    let stored = state(&pool).await;
    assert_eq!(stored["last_status"], "ok");
    assert_eq!(stored["server_knowledge"], 43);
    stop_loop(scheduler).await;
    guard.drop_db(pool).await;
}

// R-097, R-096, D-22: a failed tick does not end the loop; the next tick tries again.
#[tokio::test]
async fn loop_goes_on_after_a_failed_tick() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, PLAN).await;
    let body = r#"{"error":{"id":"503","name":"service_unavailable","detail":"x"}}"#;
    let (url, mut seen) = signalling_fake(vec![(503, body.to_string())]).await;
    let mut scheduler = start_loop(&pool, url, Duration::from_millis(10));
    let wanted = format!("/plans/{PLAN}?last_knowledge_of_server=42");
    assert_eq!(next_request(&mut seen, &mut scheduler).await, wanted);
    assert_eq!(next_request(&mut seen, &mut scheduler).await, wanted);
    let stored = state(&pool).await;
    assert_eq!(stored["last_status"], "error");
    assert_eq!(
        stored["last_error"],
        "YNAB HTTP 503 (503 service_unavailable): retry later"
    );
    stop_loop(scheduler).await;
    guard.drop_db(pool).await;
}

// R-097, D-22: no tick at start; the first after one period, then one per period. T3 only,
// because it depends on the wall clock (ST-39).
#[tokio::test]
#[ignore = "T3: depends on the wall clock"]
async fn loop_ticks_first_after_one_period_and_then_once_per_period() {
    let (pool, guard, user) = setup().await;
    first_sync(&pool, user, PLAN).await;
    let fake = FakeYnab::start(200, FIXTURE).await;
    let start = tokio::time::Instant::now();
    let scheduler = start_loop(&pool, fake.url(), Duration::from_secs(1));
    tokio::time::sleep_until(start + Duration::from_millis(500)).await;
    assert_eq!(fake.requests().len(), 0);
    tokio::time::sleep_until(start + Duration::from_millis(2500)).await;
    assert_eq!(fake.requests().len(), 2);
    stop_loop(scheduler).await;
    guard.drop_db(pool).await;
}
