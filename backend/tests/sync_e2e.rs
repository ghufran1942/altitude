//! End to end: `POST /api/sync/ynab` with the full plan export, then the budget API (R-091,
//! R-105, R-109, R-166). Needs `sandbox/run.sh`.

mod common;
mod fake_ynab;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::Config;
use common::{spawn_with, token, TestApp};
use fake_ynab::FakeYnab;
use reqwest::StatusCode;
use serde_json::{json, Value};

const FULL: &str = include_str!("fixtures/ynab/plan_full.json");
const PLAN: &str = "11111111-1111-4111-8111-111111111111";
const TOKEN: &str = "tok-secret-123";
const EMAIL: &str = "ann@example.com";
const ONE_PLAN: &str =
    r#"{"data":{"plans":[{"id":"11111111-1111-4111-8111-111111111111","name":"Household"}]}}"#;

/// The fake answer to `GET` of `path` (with its query) below `/plans`.
fn answer(path: &str, body: &str) -> (String, u16, String) {
    (format!("/plans{path}"), 200, body.to_string())
}

/// An app with the sync on for one user, without `YNAB_PLAN_ID`, against a fake with `answers`.
/// Returns the app, the access token of the user and the fake.
async fn setup(answers: Vec<(String, u16, String)>) -> (TestApp, String, FakeYnab) {
    let fake = FakeYnab::start_answers(answers).await;
    let mut config = Config::for_tests();
    config.ynab = Some(YnabConfig {
        token: Secret::new(TOKEN),
        user_email: EMAIL.to_string(),
        plan_id: None,
        interval_minutes: 30,
        base_url: fake.url(),
        timeout: std::time::Duration::from_secs(5),
    });
    let app = spawn_with(config).await;
    let user = token(&app.signup(EMAIL, "password-1").await);
    (app, user, fake)
}

/// The answer of a `GET` (`body` none) or `POST` of the sync route, checked for the token
/// (R-109, S1-X12).
async fn sync(app: &TestApp, user: &str, body: Option<Value>) -> (StatusCode, Value) {
    let (status, answer) = match body {
        None => app.get("/api/sync/ynab", user).await,
        Some(body) => app.post("/api/sync/ynab", user, body).await,
    };
    let text = answer.to_string();
    assert!(!text.contains(TOKEN), "token in a response: {text}");
    (status, answer)
}

/// The rows of a `GET` that answers 200.
async fn list(app: &TestApp, user: &str, path: &str) -> Vec<Value> {
    let (status, rows) = app.get(path, user).await;
    assert_eq!(status, StatusCode::OK, "{path}: {rows}");
    rows.as_array().unwrap().clone()
}

/// The row whose `key` is `value`; there must be exactly one.
fn one<'a>(rows: &'a [Value], key: &str, value: &Value) -> &'a Value {
    let found: Vec<_> = rows.iter().filter(|row| row[key] == *value).collect();
    assert_eq!(found.len(), 1, "{key} = {value} in {rows:?}");
    found[0]
}

// R-105, R-091, R-166, R-109, D-13, S2-X18, S3-D42: a replace answers the report, stores it, and
// the synced rows are in the budget API.
#[tokio::test]
async fn replace_reports_every_count_and_shows_the_rows_in_the_budget_api() {
    let export = answer(&format!("/{PLAN}"), FULL);
    let (app, user, _fake) = setup(vec![answer("", ONE_PLAN), export]).await;
    let (status, report) = sync(&app, &user, Some(json!({"replace": true}))).await;
    let want = json!({"mode": "replace", "plan_id": PLAN, "plan_name": "Household",
        "server_knowledge": 100, "rounded_amounts": 0, "balance_differences": [],
        "accounts": {"upserted": 4, "archived": 0, "unknown_types": []},
        "categories": {"groups_upserted": 3, "groups_archived": 0, "envelopes_upserted": 4,
            "envelopes_archived": 0, "skipped_internal": 2},
        "months": {"allocations_upserted": 6, "allocations_deleted": 0, "skipped": 1},
        "transactions": {"upserted": 6, "deleted": 0, "skipped": 0, "transfer_counterparts": 1,
            "splits_upserted": 3, "splits_deleted": 0, "splits_skipped": 2,
            "split_sum_mismatches": 0, "payees_upserted": 9, "payees_deleted": 0}});
    assert_eq!((status, &report), (StatusCode::OK, &want));
    let (status, state) = sync(&app, &user, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(state["last_run"]["report"], want);

    let accounts = list(&app, &user, "/api/accounts").await;
    let checking = one(&accounts, "name", &json!("Checking"))["id"].clone();
    let visa = one(&accounts, "name", &json!("Visa"))["id"].clone();
    let envelopes = list(&app, &user, "/api/envelopes").await;
    assert_eq!(envelopes.len(), 4);
    let payment = one(&envelopes, "kind", &json!("payment"));
    assert_eq!(
        (&payment["name"], &payment["linked_account_id"]),
        (&json!("Visa"), &visa)
    );
    let food = one(&envelopes, "name", &json!("Groceries"))["id"].clone();

    let march = list(&app, &user, "/api/transactions?month=2026-03").await;
    assert_eq!(march.len(), 4, "{march:?}");
    let split = one(&march, "date", &json!("2026-03-05"));
    assert_eq!(
        (&split["account_id"], &split["amount_cents"]),
        (&checking, &json!(-15000))
    );
    assert_eq!(split["splits"].as_array().unwrap().len(), 3);

    let totals = list(&app, &user, "/api/budget/account-totals").await;
    for (name, cents) in [
        ("Checking", 235000),
        ("Savings", 20000),
        ("Visa", -500),
        ("Brokerage", 30000),
    ] {
        let id = one(&accounts, "name", &json!(name))["id"].clone();
        assert_eq!(
            one(&totals, "account_id", &id)["total_cents"],
            cents,
            "{name}"
        );
    }
    let monthly = list(&app, &user, "/api/budget/monthly-totals").await;
    let spent: Vec<_> = monthly
        .iter()
        .filter(|t| t["envelope_id"] == food)
        .collect();
    assert_eq!(
        spent,
        [&json!({"envelope_id": food, "month": "2026-03", "total_cents": -10500})]
    );
    app.cleanup().await;
}

// R-166, R-088, R-105, R-109: without a plan to select, a replace is 502 and brings no rows.
#[tokio::test]
async fn replace_without_any_plan_is_502_and_brings_no_rows() {
    let (app, user, fake) = setup(vec![answer("", r#"{"data":{"plans":[]}}"#)]).await;
    let got = sync(&app, &user, Some(json!({"replace": true}))).await;
    let want = json!({"error": "no YNAB plan found"});
    assert_eq!(got, (StatusCode::BAD_GATEWAY, want));
    assert_eq!(fake.requests().len(), 1);
    assert!(list(&app, &user, "/api/accounts").await.is_empty());
    app.cleanup().await;
}
