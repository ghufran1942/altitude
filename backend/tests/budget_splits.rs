//! Split parts of transactions (D-15), through the HTTP API.

mod common;

use common::{spawn, token, TestApp};
use reqwest::StatusCode;
use serde_json::{json, Value};

const TX: &str = "/api/transactions";

async fn user(app: &TestApp, email: &str) -> String {
    token(&app.signup(email, "password-1").await)
}

async fn create(app: &TestApp, t: &str, path: &str, body: Value) -> Value {
    let (status, row) = app.post(path, t, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row
}

async fn list(app: &TestApp, t: &str, query: &str) -> Vec<Value> {
    let (status, rows) = app.get(&format!("{TX}?{query}"), t).await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    rows.as_array().unwrap().clone()
}

/// A part as the API shows it. The id ends in `n`.
fn part(n: u8, sort_order: i32, amount_cents: i64) -> Value {
    json!({"id": format!("00000000-0000-0000-0000-{n:012}"), "amount_cents": amount_cents,
           "envelope_id": null, "transfer_account_id": null, "payee": null, "note": null,
           "sort_order": sort_order})
}

/// Put a part of the transaction `tx` into the database, without the API.
async fn insert_part(app: &TestApp, tx: &Value, part: &Value) {
    let done = sqlx::query(
        "insert into transaction_splits (id, user_id, transaction_id, amount_cents,
           envelope_id, transfer_account_id, payee, note, sort_order)
         select p.id, t.user_id, t.id, p.amount_cents, p.envelope_id,
           p.transfer_account_id, p.payee, p.note, p.sort_order
         from transactions t, jsonb_populate_record(null::transaction_splits, $2) p
         where t.id = $1::uuid",
    )
    .bind(tx["id"].as_str().unwrap())
    .bind(part)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(done.rows_affected(), 1);
}

// R-120 (D-15): a row that is not split has `splits: []` in every answer.
#[tokio::test]
async fn a_row_without_parts_has_empty_splits() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = create(&app, &t, "/api/accounts", json!({"name": "Main"})).await;
    let a = account["id"].as_str().unwrap();

    let body = json!({"account_id": a, "date": "2026-03-05", "amount_cents": -500,
                      "kind": "starting"});
    let row = create(&app, &t, TX, body).await;
    assert_eq!(row["splits"], json!([]), "{row}");

    let path = format!("{TX}/{}", row["id"].as_str().unwrap());
    let (status, patched) = app.patch(&path, &t, json!({"note": "n"})).await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["splits"], json!([]), "{patched}");

    for query in [
        "month=2026-03".to_string(),
        "kind=starting".to_string(),
        format!("account_id={a}&through=2026-03-31"),
    ] {
        let rows = list(&app, &t, &query).await;
        assert_eq!(rows, std::slice::from_ref(&patched), "{query}");
    }
    app.cleanup().await;
}

// `starting` is the only kind that GET filters by; another kind is refused, not read as `starting`.
#[tokio::test]
async fn a_filter_by_another_kind_is_refused() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let (status, body) = app.get(&format!("{TX}?kind=normal"), &t).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(
        body["error"],
        "give month, or kind=starting, or account_id and through"
    );
    app.cleanup().await;
}

// R-120 (D-15): a split row carries its parts, each with exactly the part
// fields, on the GET filters and on PATCH. Other rows do not get them.
#[tokio::test]
async fn a_split_row_carries_its_parts() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let other_user = user(&app, "b@example.com").await;
    let account = create(&app, &t, "/api/accounts", json!({"name": "Main"})).await;
    let savings = create(&app, &t, "/api/accounts", json!({"name": "Savings"})).await;
    let food = create(&app, &t, "/api/envelopes", json!({"name": "Food"})).await;
    let a = account["id"].as_str().unwrap();
    let body = json!({"account_id": a, "date": "2026-03-05", "amount_cents": -10000});
    let split = create(&app, &t, TX, body.clone()).await;
    let plain = create(&app, &t, TX, body).await;

    let mut first = part(1, 0, -6000);
    first["envelope_id"] = food["id"].clone();
    first["payee"] = json!("Shop");
    first["note"] = json!("bread");
    let mut second = part(2, 1, -4000);
    second["transfer_account_id"] = savings["id"].clone();
    insert_part(&app, &split, &second).await;
    insert_part(&app, &split, &first).await;
    let parts = json!([first, second]);

    for query in [
        "month=2026-03".to_string(),
        format!("account_id={a}&through=2026-03-31"),
    ] {
        let rows = list(&app, &t, &query).await;
        assert_eq!(rows.len(), 2, "{query}");
        for row in rows {
            let expected = if row["id"] == split["id"] {
                &parts
            } else {
                assert_eq!(row["id"], plain["id"]);
                &plain["splits"]
            };
            assert_eq!(&row["splits"], expected, "{query}: {row}");
        }
        assert_eq!(list(&app, &other_user, &query).await, [] as [Value; 0]);
    }
    assert_eq!(plain["splits"], json!([]), "{plain}");

    let path = format!("{TX}/{}", split["id"].as_str().unwrap());
    let (status, patched) = app.patch(&path, &t, json!({"note": "n"})).await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(
        (&patched["note"], &patched["splits"]),
        (&json!("n"), &parts)
    );
    app.cleanup().await;
}

// R-120, R-152 (E5, D-15): the month order stays `date desc, created_at desc`,
// and the parts of each row are ordered by sort_order, then id, also for two
// rows with equal date and creation time.
#[tokio::test]
async fn month_order_stays_and_parts_are_ordered_by_sort_order_then_id() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = create(&app, &t, "/api/accounts", json!({"name": "Main"})).await;
    // (date, hour of creation); the two "tie" rows are equal in both.
    let mut made = Vec::new();
    for (name, day, hour) in [
        ("newer", "2026-03-09", 1),
        ("older", "2026-03-01", 3),
        ("late", "2026-03-05", 2),
        ("tie-a", "2026-03-05", 1),
        ("tie-b", "2026-03-05", 1),
    ] {
        let body = json!({"account_id": account["id"], "date": day, "amount_cents": -6,
                          "payee": name});
        let row = create(&app, &t, TX, body).await;
        sqlx::query("update transactions set created_at = $2::timestamptz where id = $1::uuid")
            .bind(row["id"].as_str().unwrap())
            .bind(format!("2026-01-01T0{hour}:00:00Z"))
            .execute(&app.pool)
            .await
            .unwrap();
        made.push(row);
    }
    // Inserted against the expected order; id order differs from sort_order.
    let mut expected = Vec::new();
    for (i, row) in made.iter().enumerate() {
        let n = 10 * i as u8;
        let parts = [part(n + 3, 0, -1), part(n + 1, 1, -2), part(n + 2, 1, -3)];
        for p in parts.iter().rev() {
            insert_part(&app, row, p).await;
        }
        expected.push(json!(parts));
    }

    let rows = list(&app, &t, "month=2026-03").await;
    let mut names: Vec<&str> = rows.iter().map(|r| r["payee"].as_str().unwrap()).collect();
    assert_eq!(names.len(), 5, "{names:?}");
    // The order of the two tied rows is not fixed.
    names[2..4].sort_unstable();
    assert_eq!(names, ["newer", "late", "tie-a", "tie-b", "older"]);
    for row in &rows {
        let i = made.iter().position(|m| m["id"] == row["id"]).unwrap();
        assert_eq!(row["splits"], expected[i], "{}", row["payee"]);
    }
    app.cleanup().await;
}
