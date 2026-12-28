//! The `/api/sync/ynab` routes (R-102 to R-104, R-106 to R-109, R-166). Needs `sandbox/run.sh`.

mod common;
mod fake_ynab;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::Config;
use common::{retry_lost, spawn_with, token, TestApp};
use fake_ynab::FakeYnab;
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::ConnectOptions;
use tokio::sync::Notify;

const FIXTURE: &str = include_str!("fixtures/ynab/plan_small.json");
const PLAN: &str = "11111111-1111-4111-8111-111111111111";
const TOKEN: &str = "tok-secret-123";
const ANN: &str = "Ann@Example.com";
const REPLACE: Option<&str> = Some(r#"{"replace": true}"#);

/// An app with the sync on for Ann against `base_url`, and the access token of Ann.
async fn setup(base_url: String) -> (TestApp, String) {
    setup_with(base_url, Some(PLAN)).await
}

/// `setup` with another `YNAB_PLAN_ID`.
async fn setup_with(base_url: String, plan: Option<&str>) -> (TestApp, String) {
    let mut config = Config::for_tests();
    config.ynab = Some(YnabConfig {
        token: Secret::new(TOKEN),
        user_email: "ann@example.com".to_string(),
        plan_id: plan.map(str::to_string),
        interval_minutes: 30,
        base_url,
        timeout: std::time::Duration::from_secs(5),
    });
    let app = spawn_with(config).await;
    let ann = token(&app.signup(ANN, "password-1").await);
    (app, ann)
}

/// `GET` without a body, else `POST` of the raw text. Every answer is checked for the token
/// (R-109, S1-X12).
async fn sync(app: &TestApp, user: &str, body: Option<&str>) -> (StatusCode, Value) {
    let method = body.map_or(Method::GET, |_| Method::POST);
    let url = format!("{}/api/sync/ynab", app.base);
    let mut req = app.http.request(method, url).bearer_auth(user);
    if let Some(b) = body {
        req = req
            .header("content-type", "application/json")
            .body(b.to_string());
    }
    let res = req.send().await.unwrap();
    let status = res.status();
    let text = res.text().await.unwrap();
    assert!(!text.contains(TOKEN), "token in a response: {text}");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn sql(app: &TestApp, statements: &str) {
    sqlx::raw_sql(statements).execute(&app.pool).await.unwrap();
}

async fn account_names(app: &TestApp) -> Vec<String> {
    let query = sqlx::query_scalar("select name from accounts order by name");
    query.fetch_all(&app.pool).await.unwrap()
}

fn error(text: &str) -> Value {
    json!({ "error": text })
}

// R-102, D-23, ST-29: sync off, another caller, no user with the sync email: 404, no request.
#[tokio::test]
async fn hidden_from_everyone_but_the_sync_user() {
    let fake = FakeYnab::start(200, FIXTURE).await;
    let off = common::spawn().await;
    let off_user = token(&off.signup(ANN, "password-1").await);
    let (on, ann) = setup(fake.url()).await;
    let bob = token(&on.signup("bob@example.com", "password-1").await);
    let hidden = (StatusCode::NOT_FOUND, error("not found"));
    // A bad body, as JSON or as a request, gets the same 404 and does not reveal the route.
    for body in [None, REPLACE, Some("{"), Some(r#"{"x": 1}"#)] {
        assert_eq!(sync(&off, &off_user, body).await, hidden, "off: {body:?}");
        assert_eq!(sync(&on, &bob, body).await, hidden, "bob: {body:?}");
    }
    // Ann keeps her token, but no user has the sync email any more.
    sql(&on, "update users set email = id::text").await;
    for body in [None, REPLACE] {
        assert_eq!(sync(&on, &ann, body).await, hidden, "gone: {body:?}");
    }
    assert!(fake.requests().is_empty());
    off.cleanup().await;
    on.cleanup().await;
}

// R-103, R-104, R-106, R-108: status and POST before and after the first sync.
#[tokio::test]
async fn status_first_sync_then_delta_and_bad_bodies() {
    let fake = FakeYnab::start(200, FIXTURE).await;
    let (app, ann) = setup(fake.url()).await;
    let empty = json!({"plan_id": null, "plan_name": null, "first_sync_done": false,
                       "interval_minutes": 30, "last_run": null});
    assert_eq!(sync(&app, &ann, None).await, (StatusCode::OK, empty));
    // R-104: exact text, no request, data unchanged.
    sql(
        &app,
        "insert into accounts (user_id, name) select id, 'Manual' from users",
    )
    .await;
    let first = error(r#"first sync replaces all budget data: send {"replace": true}"#);
    let first = (StatusCode::CONFLICT, first);
    for body in ["{}", r#"{"replace": false}"#] {
        assert_eq!(sync(&app, &ann, Some(body)).await, first, "{body}");
    }
    assert!(fake.requests().is_empty());
    assert_eq!(account_names(&app).await, ["Manual"]);

    let (status, report) = sync(&app, &ann, REPLACE).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["mode"], "replace");
    assert_eq!(report["server_knowledge"], 42);
    assert_eq!(account_names(&app).await, ["Checking"]);

    // R-103: the state after a run, with RFC 3339 UTC instants.
    let (status, state) = sync(&app, &ann, None).await;
    let run = &state["last_run"];
    let want = json!({"plan_id": PLAN, "plan_name": "Household", "first_sync_done": true,
        "interval_minutes": 30, "last_run": {"status": "ok", "error": null, "report": report,
        "started_at": run["started_at"], "finished_at": run["finished_at"]}});
    assert_eq!((status, &state), (StatusCode::OK, &want));
    for key in ["started_at", "finished_at"] {
        let text = run[key].as_str().unwrap();
        let at = chrono::DateTime::parse_from_rfc3339(text).unwrap();
        assert_eq!(at.offset().local_minus_utc(), 0, "{key}: {text}");
    }

    // R-108: after the first sync, so a body read as `{}` or as a replace would send a request.
    let bad = r#"{"replace": "yes"};{"replace": 1};{"replace": null};{"replace": true, "x": 1}
{"x": true};[true];[];true;null;{"#;
    for body in bad.split([';', '\n']) {
        let (status, answer) = sync(&app, &ann, Some(body)).await;
        assert!(status.is_client_error(), "{body}: {status} {answer}");
    }
    assert_eq!(fake.requests().len(), 1);

    // R-106, S3-I6: `{}` is a delta from the stored knowledge.
    sql(&app, "update ynab_sync_state set server_knowledge = 7").await;
    let (status, delta) = sync(&app, &ann, Some("{}")).await;
    assert_eq!(status, StatusCode::OK, "{delta}");
    assert_eq!(delta["mode"], "delta");
    let requests = fake.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].query, "last_knowledge_of_server=7");

    // R-107, D-5: another stored plan than YNAB_PLAN_ID.
    sql(&app, "update ynab_sync_state set plan_id = 'old-plan'").await;
    let changed =
        format!(r#"YNAB_PLAN_ID changed from old-plan to {PLAN}: send {{"replace": true}}"#);
    let got = sync(&app, &ann, Some("{}")).await;
    assert_eq!(got, (StatusCode::CONFLICT, error(&changed)));

    // R-107, D-8: another transaction holds the user's lock.
    let mut held = app.pool.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock(84211, hashtext(id::text)) from users")
        .execute(&mut *held)
        .await
        .unwrap();
    let busy = (StatusCode::CONFLICT, error("a sync is already running"));
    assert_eq!(sync(&app, &ann, REPLACE).await, busy);
    held.rollback().await.unwrap();
    assert_eq!(fake.requests().len(), 2);

    // ST-31: a database failure is the existing internal error, without the sqlx text, also for
    // 23514 (check violation) and 22003 (out of range), which other routes answer with 400 (D-42).
    let internal = (StatusCode::INTERNAL_SERVER_ERROR, error("internal error"));
    for code in ["P0001", "23514", "22003"] {
        let failing = format!(
            "create or replace function boom() returns trigger language plpgsql as
               $$ begin raise exception 'boom' using errcode = '{code}'; end $$;
             create or replace trigger boom before insert on accounts
               for each row execute function boom();"
        );
        sql(&app, &failing).await;
        assert_eq!(sync(&app, &ann, REPLACE).await, internal, "{code}");
        let (_, state) = sync(&app, &ann, None).await;
        let run = &state["last_run"];
        let outcome = (&run["status"], &run["error"]);
        let stored = (&json!("error"), &json!("database error"));
        assert_eq!(outcome, stored, "{code}");
    }
    app.cleanup().await;
}

// R-107, R-109, D-11, D-30: a YNAB or YNAB-data failure is 502 with its text.
#[tokio::test]
async fn upstream_failures_are_502() {
    // An unparseable error body that echoes the token: the text names the status only (K2).
    let echo = format!("upstream echo {TOKEN}");
    let currency = FIXTURE.replace(r#""decimal_digits": 2"#, r#""decimal_digits": 3"#);
    let digits = "YNAB plan currency USD uses 3 decimal digits; Altitude supports at most 2";
    for (status, body, text) in [
        (500, echo, "YNAB HTTP 500: request failed"),
        (200, currency, digits),
    ] {
        let fake = FakeYnab::start(status, &body).await;
        let (app, ann) = setup(fake.url()).await;
        let got = sync(&app, &ann, REPLACE).await;
        assert_eq!(got, (StatusCode::BAD_GATEWAY, error(text)));
        assert_eq!(fake.requests().len(), 1);
        // R-103: the failed run is the last run.
        let (_, state) = sync(&app, &ann, None).await;
        let run = &state["last_run"];
        let outcome = (&run["status"], &run["error"], &run["report"]);
        assert_eq!(outcome, (&json!("error"), &json!(text), &Value::Null));
        app.cleanup().await;
    }
}

// R-092, ST-42: a client that goes away during the fetch does not stop the run.
#[tokio::test]
async fn run_outlives_its_client() {
    // A YNAB that reports each request and holds its answer until `RELEASE`.
    static REACHED: Notify = Notify::const_new();
    static RELEASE: Notify = Notify::const_new();
    let held = axum::Router::new().fallback(|| async {
        REACHED.notify_one();
        RELEASE.notified().await;
        FIXTURE
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (app, ann) = setup(format!("http://{}", listener.local_addr().unwrap())).await;
    tokio::spawn(async move { axum::serve(listener, held).await.unwrap() });
    // The unfinished POST is dropped here, which closes its connection.
    tokio::select! {
        got = sync(&app, &ann, REPLACE) => panic!("answered before YNAB did: {got:?}"),
        _ = REACHED.notified() => {}
    }
    assert_eq!(sync(&app, &ann, None).await.1["last_run"], Value::Null);
    RELEASE.notify_one();
    // The run holds the user's lock until its end, so this waits for the end of the run.
    let lock = "select pg_advisory_xact_lock(84211, hashtext(id::text)) from users";
    sql(&app, lock).await;
    assert_eq!(sync(&app, &ann, None).await.1["last_run"]["status"], "ok");
    app.cleanup().await;
}

// R-107, D-8: on a database in recovery the answer is 503 and no request is sent.
#[tokio::test]
async fn standby_is_503() {
    let fake = FakeYnab::start(200, FIXTURE).await;
    let (app, ann) = setup(fake.url()).await;
    // New connections find the fake function first. Commit that before the app's old ones end:
    // its listener connects again at once, through the app's pool.
    let setting = "create schema fake;
         create function fake.pg_is_in_recovery() returns boolean language sql as 'select true';
         do $$ begin execute format('alter database %I set search_path = fake, public, pg_catalog',
           current_database()); end $$;";
    sql(&app, setting).await;
    let options = app.pool.connect_options();
    let mut admin = retry_lost("connect", || options.connect()).await.unwrap();
    let end_old = "select pg_terminate_backend(pid, 5000) from pg_stat_activity
         where datname = current_database() and usename = current_user
           and pid <> pg_backend_pid();";
    sqlx::raw_sql(end_old).execute(&mut admin).await.unwrap();
    let standby = error("the server is a read-only standby");
    let standby = (StatusCode::SERVICE_UNAVAILABLE, standby);
    assert_eq!(sync(&app, &ann, REPLACE).await, standby);
    assert!(fake.requests().is_empty());
    app.cleanup().await;
}

// R-166, R-107, R-088, D-5: without YNAB_PLAN_ID a replace selects the only plan of the token;
// a failed selection is 502 with its text. `{}` before the first sync selects nothing (R-104).
#[tokio::test]
async fn replace_without_plan_id_selects_the_plan_or_answers_502() {
    let none = r#"{"data":{"plans":[]}}"#;
    let one = format!(r#"{{"data":{{"plans":[{{"id":"{PLAN}","name":"Household"}}]}}}}"#);
    let two = r#"{"data":{"plans":[{"id":"p2","name":"Work"},{"id":"p1","name":"Home"}]}}"#;
    let many = "YNAB_PLAN_ID is not set and the token has 2 plans: Home (p1), Work (p2)";
    for (plans, failure) in [
        (one.as_str(), None),
        (none, Some("no YNAB plan found")),
        (two, Some(many)),
    ] {
        let fake = FakeYnab::start_answers(vec![
            ("/plans".to_string(), 200, plans.to_string()),
            (format!("/plans/{PLAN}"), 200, FIXTURE.to_string()),
        ])
        .await;
        let (app, ann) = setup_with(fake.url(), None).await;
        assert_eq!(sync(&app, &ann, Some("{}")).await.0, StatusCode::CONFLICT);
        assert!(fake.requests().is_empty());
        let (status, answer) = sync(&app, &ann, REPLACE).await;
        let (_, state) = sync(&app, &ann, None).await;
        if let Some(text) = failure {
            assert_eq!((status, answer), (StatusCode::BAD_GATEWAY, error(text)));
            assert_eq!(state["last_run"]["error"], text);
        } else {
            assert_eq!(status, StatusCode::OK, "{answer}");
            assert_eq!(answer["plan_id"], PLAN);
            assert_eq!(state["plan_id"], PLAN);
        }
        app.cleanup().await;
    }
}
