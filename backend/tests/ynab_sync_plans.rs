//! Plan selection of a sync run (R-088, R-092, R-093). Needs `sandbox/run.sh`.

mod common;
mod fake_ynab;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::model::SyncMode;
use altitude_backend::ynab::sync::{run_sync, SyncError};
use chrono::{DateTime, Utc};
use fake_ynab::FakeYnab;
use sqlx::PgPool;
use uuid::Uuid;

const FIXTURE: &str = include_str!("fixtures/ynab/plan_small.json");
const FIXTURE_PLAN: &str = "11111111-1111-4111-8111-111111111111";

/// The settings without `YNAB_PLAN_ID`.
fn cfg(fake: &FakeYnab) -> YnabConfig {
    YnabConfig {
        token: Secret::new("tok"),
        user_email: "ann@example.com".to_string(),
        plan_id: None,
        interval_minutes: 30,
        base_url: fake.url(),
        timeout: std::time::Duration::from_secs(5),
    }
}

/// The `GET /plans` body with the plans `(id, name)` in this order.
fn plans(list: &[(&str, &str)]) -> String {
    let plans: Vec<_> = list
        .iter()
        .map(|(id, name)| serde_json::json!({"id": id, "name": name}))
        .collect();
    serde_json::json!({"data": {"plans": plans}}).to_string()
}

async fn setup() -> (PgPool, common::DbGuard, Uuid) {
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

/// A listed 200 answer of the fake.
fn ok(target: &str, body: &str) -> (String, u16, String) {
    (target.to_string(), 200, body.to_string())
}

fn paths(fake: &FakeYnab) -> Vec<String> {
    let requests = fake.requests().into_iter();
    requests
        .map(|r| format!("{} {}?{}", r.method, r.path, r.query))
        .collect()
}

// R-088, R-093, D-5: with no YNAB_PLAN_ID and no stored plan, the only plan of `GET /plans` is
// exported, in 2 requests. Later runs use the stored plan and send 1 request.
#[tokio::test]
async fn only_plan_is_selected_once_and_then_read_from_the_state() {
    let (pool, guard, user) = setup().await;
    let export = FIXTURE.replace(FIXTURE_PLAN, "p1");
    let fake = FakeYnab::start_answers(vec![
        ok("/plans", &plans(&[("p1", "Household")])),
        ok("/plans/p1", &export),
    ])
    .await;
    let report = run_sync(&pool, &cfg(&fake), user, SyncMode::Replace)
        .await
        .unwrap();
    assert_eq!(report.plan_id, "p1");
    assert_eq!(paths(&fake), ["GET /plans?", "GET /plans/p1?"]);
    let stored: String = sqlx::query_scalar("select plan_id from ynab_sync_state")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, "p1");

    // The token now has another plan only: neither mode asks again.
    let later = FakeYnab::start_answers(vec![
        ok("/plans", &plans(&[("p9", "Other")])),
        ok("/plans/p1", &export),
        ok("/plans/p1?last_knowledge_of_server=42", &export),
    ])
    .await;
    for mode in [SyncMode::Replace, SyncMode::Delta] {
        run_sync(&pool, &cfg(&later), user, mode).await.unwrap();
    }
    assert_eq!(
        paths(&later),
        [
            "GET /plans/p1?",
            "GET /plans/p1?last_knowledge_of_server=42"
        ]
    );
    guard.drop_db(pool).await;
}

// R-088, R-092, R-085, D-5: no plan, or more than one, fails after `GET /plans` alone, keeps the
// data and stores the text. Plans are listed by name, then id (E5).
#[tokio::test]
async fn zero_or_several_plans_fail_and_store_the_text() {
    let (pool, guard, user) = setup().await;
    sqlx::query("insert into accounts (user_id, name) values ($1, 'Manual')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let two = "YNAB_PLAN_ID is not set and the token has 2 plans: Home (p1), Work (p2)";
    let three = "YNAB_PLAN_ID is not set and the token has 3 plans: \
                 Home (p1), Home (p3), Work (p2)";
    let cases: [(&[(&str, &str)], &str); 3] = [
        (&[], "no YNAB plan found"),
        (&[("p2", "Work"), ("p1", "Home")], two),
        (&[("p3", "Home"), ("p2", "Work"), ("p1", "Home")], three),
    ];
    let mut before = DateTime::<Utc>::UNIX_EPOCH;
    for (list, text) in cases {
        let fake = FakeYnab::start_answers(vec![ok("/plans", &plans(list))]).await;
        let err = run_sync(&pool, &cfg(&fake), user, SyncMode::Replace)
            .await
            .unwrap_err();
        assert!(matches!(&err, SyncError::Plan(t) if t == text), "{err:?}");
        assert_eq!(err.to_string(), text);
        assert_eq!(paths(&fake), ["GET /plans?"]);
        // The status, text, report, plan and knowledge of the failed run, and its times.
        let (outcome, finished, updated): (bool, bool, DateTime<Utc>) = sqlx::query_as(
            "select last_status = 'error' and last_error = $1 and last_report is null
                    and plan_id is null and server_knowledge is null,
                    last_finished_at >= last_started_at, updated_at
             from ynab_sync_state",
        )
        .bind(text)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(outcome && finished, "{text}");
        assert!(before < updated, "{text}: updated_at");
        before = updated;
    }
    let names: Vec<String> = sqlx::query_scalar("select name from accounts")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(names, ["Manual"]);
    guard.drop_db(pool).await;
}

// R-085, R-093, ST-05: a failed `GET /plans` is the YNAB error of the run, after one request.
#[tokio::test]
async fn failed_plan_list_is_a_ynab_error_without_a_second_request() {
    let (pool, guard, user) = setup().await;
    let body = r#"{"error":{"id":"401","name":"not_authorized","detail":"x"}}"#;
    let fake = FakeYnab::start(401, body).await;
    let err = run_sync(&pool, &cfg(&fake), user, SyncMode::Replace)
        .await
        .unwrap_err();
    let text = "YNAB HTTP 401 (401 not_authorized): token invalid or revoked";
    assert!(matches!(err, SyncError::Ynab(_)), "{err:?}");
    assert_eq!(err.to_string(), text);
    assert_eq!(paths(&fake), ["GET /plans?"]);
    let stored: String = sqlx::query_scalar("select last_error from ynab_sync_state")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, text);
    guard.drop_db(pool).await;
}

// D-34, A50: a listed target gets its status and body; any other request, here one with another
// query, gets 404 with an empty body and is recorded.
#[tokio::test]
async fn fake_answers_404_to_a_request_that_is_not_listed() {
    let fake = FakeYnab::start_answers(vec![("/plans/p1".to_string(), 503, "x".to_string())]).await;
    for (target, status, body) in [("/plans/p1", 503, "x"), ("/plans/p1?a=1", 404, "")] {
        let res = reqwest::get(format!("{}{target}", fake.url()))
            .await
            .unwrap();
        let got = (res.status().as_u16(), res.text().await.unwrap());
        assert_eq!(got, (status, body.to_string()), "{target}");
    }
    assert_eq!(paths(&fake), ["GET /plans/p1?", "GET /plans/p1?a=1"]);
}
