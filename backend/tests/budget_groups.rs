//! Category group routes and envelope `group_id` (R-115 to R-118), through the HTTP API.

mod common;

use common::{spawn, token, TestApp};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

const GROUPS: &str = "/api/category-groups";

async fn user(app: &TestApp, email: &str) -> String {
    token(&app.signup(email, "password-1").await)
}

async fn create(app: &TestApp, t: &str, body: Value) -> Value {
    let (status, row) = app.post(GROUPS, t, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row
}

async fn list(app: &TestApp, t: &str) -> Value {
    let (status, rows) = app.get(GROUPS, t).await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    rows
}

// R-115 (D-16): the caller's groups only, by sort_order, then created_at.
#[tokio::test]
async fn groups_are_listed_by_sort_order_then_created_at() {
    let app = spawn().await;
    let a = user(&app, "a@example.com").await;
    let b = user(&app, "b@example.com").await;
    assert_eq!(list(&app, &a).await, json!([]));

    let last = create(&app, &a, json!({"name": "last", "sort_order": 2})).await;
    let t2 = create(&app, &a, json!({"name": "t2"})).await;
    let t1 = create(&app, &a, json!({"name": "t1"})).await;
    let other = create(&app, &b, json!({"name": "other"})).await;
    // The row inserted last is the older one, so insertion order does not pass.
    sqlx::query(
        "update category_groups set created_at = created_at - interval '1 day' where name = 't1'",
    )
    .execute(&app.pool)
    .await
    .unwrap();

    let rows = list(&app, &a).await;
    let names: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["t1", "t2", "last"]);
    assert_eq!((&rows[1], &rows[2]), (&t2, &last));
    assert_eq!(rows[0]["id"], t1["id"]);
    assert_eq!(list(&app, &b).await, json!([other]));

    let (status, body) = app.call(Method::GET, GROUPS, None, None).await;
    assert_eq!(
        (status, body),
        (StatusCode::UNAUTHORIZED, json!({"error": "not signed in"}))
    );
    app.cleanup().await;
}

// R-116: 201 with the row; sort_order 0 and archived false by default.
#[tokio::test]
async fn a_new_group_gets_defaults_and_keeps_given_values() {
    let app = spawn().await;
    let a = user(&app, "a@example.com").await;
    let (_, me) = app.get("/api/auth/me", &a).await;

    let row = create(&app, &a, json!({"name": "Bills"})).await;
    assert!(
        row["id"].is_string() && row["created_at"].is_string(),
        "{row}"
    );
    assert_eq!(
        row,
        json!({"id": row["id"], "user_id": me["id"], "name": "Bills", "sort_order": 0,
               "archived": false, "created_at": row["created_at"]})
    );
    let given = create(
        &app,
        &a,
        json!({"name": "Old", "sort_order": 7, "archived": true}),
    )
    .await;
    assert_eq!(
        (&given["sort_order"], &given["archived"]),
        (&json!(7), &json!(true))
    );
    assert_eq!(list(&app, &a).await, json!([row, given]));

    let (status, body) = app
        .call(Method::POST, GROUPS, None, Some(json!({"name": "x"})))
        .await;
    assert_eq!(
        (status, body),
        (StatusCode::UNAUTHORIZED, json!({"error": "not signed in"}))
    );
    assert_eq!(list(&app, &a).await, json!([row, given]));
    app.cleanup().await;
}

// R-117: only the given fields change; unknown id and another user's group are 404.
#[tokio::test]
async fn patch_changes_only_the_given_fields_of_an_own_group() {
    let app = spawn().await;
    let a = user(&app, "a@example.com").await;
    let b = user(&app, "b@example.com").await;
    let mut want = create(&app, &a, json!({"name": "Bills", "sort_order": 3})).await;
    let untouched = create(&app, &a, json!({"name": "Fun", "sort_order": 9})).await;
    let url = format!("{GROUPS}/{}", want["id"].as_str().unwrap());

    for (field, value) in [
        ("archived", json!(true)),
        ("name", json!("Home")),
        ("sort_order", json!(5)),
        ("archived", json!(false)),
    ] {
        want[field] = value.clone();
        let (status, row) = app.patch(&url, &a, json!({ field: value })).await;
        assert_eq!((status, &row), (StatusCode::OK, &want), "{field}");
    }
    let (status, row) = app.patch(&url, &a, json!({})).await;
    assert_eq!((status, &row), (StatusCode::OK, &want));

    let not_found = (StatusCode::NOT_FOUND, json!({"error": "not found"}));
    let change = json!({"name": "taken", "sort_order": 1, "archived": true});
    assert_eq!(app.patch(&url, &b, change.clone()).await, not_found);
    let unknown = format!("{GROUPS}/00000000-0000-0000-0000-000000000000");
    assert_eq!(app.patch(&unknown, &a, change).await, not_found);
    assert_eq!(list(&app, &a).await, json!([want, untouched]));
    assert_eq!(list(&app, &b).await, json!([]));
    app.cleanup().await;
}

const ENVELOPES: &str = "/api/envelopes";

// R-118 (D-16): envelope rows carry group_id; POST and PATCH set it, null
// clears it, an absent field keeps it.
#[tokio::test]
async fn envelope_group_id_is_set_kept_and_cleared() {
    let app = spawn().await;
    let a = user(&app, "a@example.com").await;
    let g = create(&app, &a, json!({"name": "Bills"})).await["id"].clone();
    let h = create(&app, &a, json!({"name": "Fun"})).await["id"].clone();

    let mut rows = Vec::new();
    for (body, group) in [
        (json!({"name": "in", "group_id": g}), &g),
        (json!({"name": "null", "group_id": null}), &Value::Null),
        (json!({"name": "absent"}), &Value::Null),
    ] {
        let (status, row) = app.post(ENVELOPES, &a, body).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        assert_eq!(row.get("group_id"), Some(group), "{row}");
        rows.push(row);
    }
    assert_eq!(app.get(ENVELOPES, &a).await.1, json!(rows));

    let mut want = rows.remove(0);
    let url = format!("{ENVELOPES}/{}", want["id"].as_str().unwrap());
    for (field, value) in [
        ("name", json!("x")),
        ("group_id", Value::Null),
        ("group_id", h),
        ("group_id", g),
    ] {
        want[field] = value.clone();
        let (status, row) = app.patch(&url, &a, json!({ field: value })).await;
        assert_eq!((status, &row), (StatusCode::OK, &want), "{field}");
    }
    assert_eq!(app.get(ENVELOPES, &a).await.1[0], want);
    app.cleanup().await;
}

// R-118: another user's group is refused and nothing is written.
#[tokio::test]
async fn an_envelope_cannot_use_another_users_group() {
    let app = spawn().await;
    let a = user(&app, "a@example.com").await;
    let b = user(&app, "b@example.com").await;
    let theirs = create(&app, &b, json!({"name": "B"})).await["id"].clone();
    let (status, row) = app.post(ENVELOPES, &a, json!({"name": "mine"})).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{ENVELOPES}/{}", row["id"].as_str().unwrap());

    let refused = (
        StatusCode::BAD_REQUEST,
        json!({"error": "unknown reference"}),
    );
    let body = json!({"name": "taken", "group_id": theirs});
    assert_eq!(app.post(ENVELOPES, &a, body.clone()).await, refused);
    assert_eq!(app.patch(&url, &a, body).await, refused);
    assert_eq!(app.get(ENVELOPES, &a).await.1, json!([row]));
    app.cleanup().await;
}
