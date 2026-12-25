//! Database errors answered with 400 show no database text (R-160, D-42, ST-31).

mod common;

use std::cell::RefCell;
use std::sync::Once;

use common::{spawn, token, TestApp};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

thread_local! {
    static LOG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The log of the current thread. A test and its server share one thread.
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

/// The `warn` lines of the error module since the last call.
fn take_warnings() -> Vec<String> {
    let text = String::from_utf8(LOG.take()).unwrap();
    text.lines()
        .filter(|line| {
            let v: Value = serde_json::from_str(line).unwrap();
            v["target"] == "altitude_backend::error" && v["level"] == "WARN"
        })
        .map(String::from)
        .collect()
}

async fn setup() -> (TestApp, String) {
    static SUBSCRIBER: Once = Once::new();
    SUBSCRIBER.call_once(|| {
        let subscriber = tracing_subscriber::fmt().json().with_writer(|| ThreadLog);
        subscriber.with_max_level(tracing::Level::INFO).init();
    });
    let app = spawn().await;
    let t = token(&app.signup("ann@example.com", "password-1").await);
    (app, t)
}

/// Make every insert into `table` raise `boom` with the SQLSTATE `code`.
async fn fail_inserts(app: &TestApp, table: &str, code: &str) {
    sqlx::raw_sql(&format!(
        "create or replace function boom() returns trigger language plpgsql as
           $$ begin raise exception 'boom' using errcode = '{code}'; end $$;
         create or replace trigger boom before insert on {table}
           for each row execute function boom();"
    ))
    .execute(&app.pool)
    .await
    .unwrap();
}

/// The request answers `invalid value`, and one warning holds `message`.
async fn assert_hidden(
    app: &TestApp,
    t: &str,
    method: Method,
    path: &str,
    body: Value,
    message: &str,
) {
    take_warnings();
    let answer = app.call(method, path, Some(t), Some(body)).await;
    let expected = (StatusCode::BAD_REQUEST, json!({"error": "invalid value"}));
    assert_eq!(answer, expected, "{path}: {message}");
    let log = take_warnings();
    assert_eq!(log.len(), 1, "{path}: {message}: {log:?}");
    assert!(log[0].contains(message), "{path}: {message}: {log:?}");
}

// R-160: each of the six codes.
#[tokio::test]
async fn each_invalid_value_code_is_hidden_from_the_client_and_logged() {
    let (app, t) = setup().await;
    for code in ["23514", "23502", "22P02", "22007", "22008", "22003"] {
        fail_inserts(&app, "accounts", code).await;
        let body = json!({"name": "A"});
        assert_hidden(&app, &t, Method::POST, "/api/accounts", body, "boom").await;
    }
    app.cleanup().await;
}

// R-160: every route, with errors that the schema itself raises.
#[tokio::test]
async fn other_routes_hide_the_database_text_too() {
    let (app, t) = setup().await;
    let (st, account) = app.post("/api/accounts", &t, json!({"name": "A"})).await;
    assert_eq!(st, StatusCode::CREATED, "{account}");
    let id = account["id"].as_str().unwrap();

    let patch = format!("/api/accounts/{id}");
    let bad = json!({"kind": "nope"});
    assert_hidden(&app, &t, Method::PATCH, &patch, bad, "accounts_kind_check").await;
    let bad = json!({"name": "E", "kind": "nope"});
    let check = "envelopes_kind_check";
    assert_hidden(&app, &t, Method::POST, "/api/envelopes", bad, check).await;
    let row = json!({"account_id": id, "date": "2026-01-01", "amount_cents": 1, "kind": "nope"});
    let check = "transactions_kind_check";
    let path = "/api/transactions";
    assert_hidden(&app, &t, Method::POST, path, row.clone(), check).await;
    let rows = json!({"rows": [row]});
    let path = "/api/transactions/import";
    assert_hidden(&app, &t, Method::POST, path, rows, check).await;
    fail_inserts(&app, "paychecks", "22003").await;
    assert_hidden(&app, &t, Method::PUT, "/api/paycheck", json!({}), "boom").await;
    app.cleanup().await;
}

// R-160: the other database answers do not change.
#[tokio::test]
async fn other_database_errors_keep_their_answers() {
    let (app, t) = setup().await;
    for (code, status, text) in [
        ("23505", StatusCode::CONFLICT, "already exists"),
        ("23503", StatusCode::BAD_REQUEST, "unknown reference"),
        (
            "25006",
            StatusCode::SERVICE_UNAVAILABLE,
            "the server is a read-only standby",
        ),
        ("P0001", StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
    ] {
        fail_inserts(&app, "accounts", code).await;
        let answer = app.post("/api/accounts", &t, json!({"name": "A"})).await;
        assert_eq!(answer, (status, json!({ "error": text })), "{code}");
    }
    app.cleanup().await;
}
