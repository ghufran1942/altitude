//! `GET /api/allocations` (R-119), through the HTTP API.

mod common;

use common::{spawn, token, TestApp};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

const E1: &str = "11111111-1111-1111-1111-111111111111";
const E2: &str = "22222222-2222-2222-2222-222222222222";
const E3: &str = "33333333-3333-3333-3333-333333333333";
const OTHER: &str = "00000000-0000-0000-0000-000000000001";

/// One envelope with one allocation. No route writes allocations.
async fn allocate(app: &TestApp, email: &str, envelope: &str, sort: i32, month: &str, cents: i64) {
    sqlx::query(
        "insert into envelopes (id, user_id, name, sort_order)
         select $1::uuid, id, $1, $2 from users where email = $3
         on conflict (id) do nothing",
    )
    .bind(envelope)
    .bind(sort)
    .bind(email)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into allocations (user_id, month, envelope_id, amount_cents)
         select user_id, $2, id, $3 from envelopes where id = $1::uuid",
    )
    .bind(envelope)
    .bind(month)
    .bind(cents)
    .execute(&app.pool)
    .await
    .unwrap();
}

fn row(envelope: &str, month: &str, cents: i64) -> Value {
    json!({"envelope_id": envelope, "month": month, "amount_cents": cents})
}

// R-119: the caller's rows of the month only, three fields each, by envelope_id.
#[tokio::test]
async fn allocations_of_the_month_are_listed_by_envelope_id() {
    let app = spawn().await;
    let a = token(&app.signup("a@example.com", "password-1").await);
    let b = token(&app.signup("b@example.com", "password-1").await);
    // Insertion, envelope sort_order and amount all run against the id order.
    allocate(&app, "a@example.com", E3, 1, "2026-03", -250).await;
    allocate(&app, "a@example.com", E2, 2, "2026-03", 0).await;
    allocate(&app, "a@example.com", E1, 3, "2026-03", 5_000_000_000).await;
    allocate(&app, "a@example.com", E1, 3, "2026-04", 400).await;
    allocate(&app, "b@example.com", OTHER, 0, "2026-03", 700).await;
    // Without statistics the planner reads the unique index, which returns the
    // rows sorted even with no `order by`. With them it scans the table.
    sqlx::query("analyze allocations")
        .execute(&app.pool)
        .await
        .unwrap();

    let march = json!([
        row(E1, "2026-03", 5_000_000_000),
        row(E2, "2026-03", 0),
        row(E3, "2026-03", -250),
    ]);
    for (t, month, rows) in [
        (&a, "2026-03", march),
        (&a, "2026-04", json!([row(E1, "2026-04", 400)])),
        (&a, "2026-05", json!([])),
        (&b, "2026-03", json!([row(OTHER, "2026-03", 700)])),
        (&b, "2026-04", json!([])),
    ] {
        let got = app.get(&format!("/api/allocations?month={month}"), t).await;
        assert_eq!(got, (StatusCode::OK, rows), "{month}");
    }
    app.cleanup().await;
}

// R-119: a missing or invalid month is refused; so is a caller with no token.
#[tokio::test]
async fn a_missing_or_invalid_month_is_refused() {
    let app = spawn().await;
    let a = token(&app.signup("a@example.com", "password-1").await);
    let refused = (
        StatusCode::BAD_REQUEST,
        json!({"error": "month must be YYYY-MM"}),
    );
    for query in [
        "",
        "?month=",
        "?month=2026-3",
        "?month=2026-00",
        "?month=2026-13",
        "?month=2026-03-01",
        "?month=2026%2F03",
        "?month=abcd-ef",
    ] {
        let got = app.get(&format!("/api/allocations{query}"), &a).await;
        assert_eq!(got, refused, "{query:?}");
    }
    let path = "/api/allocations?month=2026-03";
    let (status, _) = app.call(Method::GET, path, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    app.cleanup().await;
}
