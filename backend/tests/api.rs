mod common;

use std::time::Duration;

use altitude_backend::Config;
use common::{spawn, spawn_with, token};
use futures_util::{SinkExt, StreamExt};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

#[tokio::test]
async fn auth_flow() {
    let app = spawn().await;

    let s = app.signup("Ann@Example.com", "password-1").await;
    let t = token(&s);
    assert_eq!(s["token_type"], "Bearer");
    assert_eq!(s["expires_in"], 900);

    let (st, me) = app.get("/api/auth/me", &t).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["email"], "Ann@Example.com");

    // Email is unique without regard to case.
    let (st, _) = app
        .call(
            Method::POST,
            "/api/auth/signup",
            None,
            Some(json!({"email": "ann@example.COM", "password": "password-2"})),
        )
        .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Bad input.
    let (st, _) = app
        .call(
            Method::POST,
            "/api/auth/signup",
            None,
            Some(json!({"email": "nope", "password": "password-2"})),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = app
        .call(
            Method::POST,
            "/api/auth/signup",
            None,
            Some(json!({"email": "b@example.com", "password": "short"})),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Login: wrong password, unknown email, right password (any case).
    assert_eq!(
        app.login("ann@example.com", "wrong-pass").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("who@example.com", "password-1").await.0,
        StatusCode::UNAUTHORIZED
    );
    let (st, s2) = app.login("ANN@example.com", "password-1").await;
    assert_eq!(st, StatusCode::OK);

    // Refresh rotates: the old refresh token works once.
    let r1 = s2["refresh_token"].as_str().unwrap();
    let (st, s3) = app
        .call(
            Method::POST,
            "/api/auth/refresh",
            None,
            Some(json!({"refresh_token": r1})),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(app.get("/api/auth/me", &token(&s3)).await.0, StatusCode::OK);
    let (st, _) = app
        .call(
            Method::POST,
            "/api/auth/refresh",
            None,
            Some(json!({"refresh_token": r1})),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Logout ends the session.
    let r3 = s3["refresh_token"].as_str().unwrap();
    let (st, _) = app
        .call(
            Method::POST,
            "/api/auth/logout",
            None,
            Some(json!({"refresh_token": r3})),
        )
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (st, _) = app
        .call(
            Method::POST,
            "/api/auth/refresh",
            None,
            Some(json!({"refresh_token": r3})),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // No token, bad token.
    assert_eq!(
        app.call(Method::GET, "/api/auth/me", None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get("/api/auth/me", "garbage").await.0,
        StatusCode::UNAUTHORIZED
    );

    app.cleanup().await;
}

#[tokio::test]
async fn signup_can_be_turned_off() {
    let mut cfg = Config::for_tests();
    cfg.allow_signup = false;
    let app = spawn_with(cfg).await;
    let (st, _) = app
        .call(
            Method::POST,
            "/api/auth/signup",
            None,
            Some(json!({"email": "a@example.com", "password": "password-1"})),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // create_user still works.
    altitude_backend::create_user(&app.pool, "a@example.com", "password-1")
        .await
        .unwrap();
    assert_eq!(
        app.login("a@example.com", "password-1").await.0,
        StatusCode::OK
    );
    app.cleanup().await;
}

#[tokio::test]
async fn bcrypt_user_signs_in_and_is_rehashed() {
    let app = spawn().await;
    let bcrypt_hash = bcrypt::hash_with_result("old-password", 4)
        .unwrap()
        .format_for_version(bcrypt::Version::TwoA);
    sqlx::query("insert into users (email, password_hash) values ('old@example.com', $1)")
        .bind(&bcrypt_hash)
        .execute(&app.pool)
        .await
        .unwrap();

    assert_eq!(
        app.login("old@example.com", "bad-password").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("old@example.com", "old-password").await.0,
        StatusCode::OK
    );
    let stored: String =
        sqlx::query_scalar("select password_hash from users where email = 'old@example.com'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(stored.starts_with("$argon2id$"), "not rehashed: {stored}");
    assert_eq!(
        app.login("old@example.com", "old-password").await.0,
        StatusCode::OK
    );
    app.cleanup().await;
}

#[tokio::test]
async fn health_endpoints() {
    let app = spawn().await;
    let res = app
        .http
        .get(format!("{}/healthz", app.base))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let v: Value = app
        .http
        .get(format!("{}/readyz", app.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(v, json!({"db": "ok", "role": "primary"}));
    app.cleanup().await;
}

#[tokio::test]
async fn workspace_state_is_per_user() {
    let app = spawn().await;
    let a = token(&app.signup("a@example.com", "password-1").await);
    let b = token(&app.signup("b@example.com", "password-1").await);

    let (st, v) = app.get("/api/state", &a).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["data"], Value::Null);

    let doc = json!({"nodes": [{"id": "n1", "title": "Year"}], "v": 2});
    let (st, v) = app
        .put("/api/state", &a, json!({"data": doc, "writer_id": "dev-1"}))
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(v["updated_at"].is_string());

    let (_, v) = app.get("/api/state", &a).await;
    assert_eq!(v["data"], doc);
    assert_eq!(v["writer_id"], "dev-1");

    // Last write wins.
    app.put(
        "/api/state",
        &a,
        json!({"data": {"v": 3}, "writer_id": "dev-2"}),
    )
    .await;
    assert_eq!(app.get("/api/state", &a).await.1["data"], json!({"v": 3}));

    // B sees nothing of A.
    assert_eq!(app.get("/api/state", &b).await.1["data"], Value::Null);
    app.cleanup().await;
}

async fn next_json(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
) -> Value {
    let msg = tokio::time::timeout(Duration::from_secs(5), ws.next())
        .await
        .expect("no websocket message in 5 s")
        .unwrap()
        .unwrap();
    serde_json::from_str(msg.to_text().unwrap()).unwrap()
}

#[tokio::test]
async fn websocket_pushes_changes_to_other_devices() {
    let app = spawn().await;
    let a = token(&app.signup("a@example.com", "password-1").await);
    let b = token(&app.signup("b@example.com", "password-1").await);
    let ws_url = format!("{}/api/state/ws", app.base.replace("http://", "ws://"));

    // Bad token: error, then close.
    let (mut bad, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    bad.send(Message::text(
        json!({"type": "auth", "token": "x"}).to_string(),
    ))
    .await
    .unwrap();
    assert_eq!(next_json(&mut bad).await["type"], "error");

    // A's device 1 listens.
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    ws.send(Message::text(
        json!({"type": "auth", "token": a}).to_string(),
    ))
    .await
    .unwrap();
    assert_eq!(next_json(&mut ws).await["type"], "ready");

    // B writes: A's socket gets nothing for it. Then A's device 2 writes.
    app.put(
        "/api/state",
        &b,
        json!({"data": {"who": "b"}, "writer_id": "b-1"}),
    )
    .await;
    app.put(
        "/api/state",
        &a,
        json!({"data": {"who": "a"}, "writer_id": "a-2"}),
    )
    .await;

    let m = next_json(&mut ws).await;
    assert_eq!(m["type"], "state");
    assert_eq!(m["data"], json!({"who": "a"}));
    assert_eq!(m["writer_id"], "a-2");
    app.cleanup().await;
}

/// Notifications sent while the backend's LISTEN connection is down are lost.
/// After it connects again, every open socket gets its user's current state.
#[tokio::test]
async fn websocket_resyncs_after_the_listener_reconnects() {
    let app = spawn().await;
    let a = token(&app.signup("a@example.com", "password-1").await);
    app.put(
        "/api/state",
        &a,
        json!({"data": {"v": 1}, "writer_id": "a-2"}),
    )
    .await;
    let ws_url = format!("{}/api/state/ws", app.base.replace("http://", "ws://"));
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    ws.send(Message::text(
        json!({"type": "auth", "token": a}).to_string(),
    ))
    .await
    .unwrap();
    assert_eq!(next_json(&mut ws).await["type"], "ready");

    // Cut the listener's connection, as a database restart would.
    let cut: i64 = sqlx::query_scalar(
        "select count(pg_terminate_backend(pid)) from pg_stat_activity
         where datname = current_database() and query ilike 'listen%'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(cut, 1);

    let m = next_json(&mut ws).await;
    assert_eq!(m["type"], "state");
    assert_eq!(m["data"], json!({"v": 1}));
    app.cleanup().await;
}

#[tokio::test]
async fn websocket_closes_when_token_expires() {
    let mut cfg = Config::for_tests();
    cfg.access_ttl = chrono::Duration::seconds(1);
    let app = spawn_with(cfg).await;
    let a = token(&app.signup("a@example.com", "password-1").await);
    let ws_url = format!("{}/api/state/ws", app.base.replace("http://", "ws://"));
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    ws.send(Message::text(
        json!({"type": "auth", "token": a}).to_string(),
    ))
    .await
    .unwrap();
    assert_eq!(next_json(&mut ws).await["type"], "ready");
    assert_eq!(next_json(&mut ws).await["type"], "expired");
    app.cleanup().await;
}

#[tokio::test]
async fn budget_round_trip() {
    let app = spawn().await;
    let a = token(&app.signup("a@example.com", "password-1").await);
    let b = token(&app.signup("b@example.com", "password-1").await);

    // Accounts.
    let (st, checking) = app
        .post(
            "/api/accounts",
            &a,
            json!({"name": "Checking", "kind": "checking", "on_budget": true, "sort_order": 0}),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(checking["archived"], false);
    let (_, card) = app
        .post(
            "/api/accounts",
            &a,
            json!({"name": "Card", "kind": "credit", "sort_order": 1}),
        )
        .await;
    let checking_id = checking["id"].as_str().unwrap().to_string();
    let card_id = card["id"].as_str().unwrap().to_string();
    let (st, _) = app
        .post("/api/accounts", &a, json!({"name": "X", "kind": "bitcoin"}))
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, v) = app
        .patch(
            &format!("/api/accounts/{checking_id}"),
            &a,
            json!({"name": "Main"}),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["name"], "Main");
    assert_eq!(v["kind"], "checking");
    let (_, list) = app.get("/api/accounts", &a).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert_eq!(list[0]["name"], "Main");

    // Envelopes, with a limit that is set and then cleared.
    let (st, food) = app
        .post("/api/envelopes", &a, json!({"name": "Food", "icon": "🛒", "kind": "normal", "sort_order": 0, "limit_cents": 30000}))
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let food_id = food["id"].as_str().unwrap().to_string();
    let (_, v) = app
        .patch(
            &format!("/api/envelopes/{food_id}"),
            &a,
            json!({"name": "Groceries"}),
        )
        .await;
    assert_eq!(v["limit_cents"], 30000);
    assert_eq!(v["icon"], "🛒");
    let (_, v) = app
        .patch(
            &format!("/api/envelopes/{food_id}"),
            &a,
            json!({"limit_cents": null}),
        )
        .await;
    assert_eq!(v["limit_cents"], Value::Null);
    assert_eq!(v["name"], "Groceries");

    // Transactions.
    let (st, start) = app
        .post(
            "/api/transactions",
            &a,
            json!({
            "account_id": card_id, "date": "2025-12-31", "amount_cents": -2000,
            "payee": "Starting balance", "kind": "starting", "envelope_id": null, "cleared": true}),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{start}");
    let (_, groceries) = app
        .post(
            "/api/transactions",
            &a,
            json!({
            "account_id": checking_id, "date": "2026-01-05", "amount_cents": -1200,
            "payee": "Shop", "envelope_id": food_id}),
        )
        .await;
    assert_eq!(groceries["kind"], "normal");
    assert_eq!(groceries["cleared"], false);
    app.post(
        "/api/transactions",
        &a,
        json!({
        "account_id": checking_id, "date": "2026-01-10", "amount_cents": -300,
        "kind": "transfer", "transfer_account_id": card_id}),
    )
    .await;
    app.post("/api/transactions", &a, json!({
        "account_id": checking_id, "date": "2026-02-01", "amount_cents": -800, "envelope_id": food_id}))
        .await;

    let (st, jan) = app.get("/api/transactions?month=2026-01", &a).await;
    assert_eq!(st, StatusCode::OK);
    let jan = jan.as_array().unwrap();
    assert_eq!(jan.len(), 2);
    assert_eq!(jan[0]["date"], "2026-01-10", "newest first");
    assert_eq!(
        app.get("/api/transactions?month=2026-1", &a).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        app.get("/api/transactions", &a).await.0,
        StatusCode::BAD_REQUEST
    );

    let (_, starting) = app.get("/api/transactions?kind=starting", &a).await;
    assert_eq!(starting.as_array().unwrap().len(), 1);

    let (_, hist) = app
        .get(
            &format!("/api/transactions?account_id={card_id}&through=2026-01-31"),
            &a,
        )
        .await;
    assert_eq!(
        hist.as_array().unwrap().len(),
        2,
        "starting row + transfer into the card"
    );

    // Patch: change amount, clear payee, keep the rest.
    let gid = groceries["id"].as_str().unwrap();
    let (_, v) = app
        .patch(
            &format!("/api/transactions/{gid}"),
            &a,
            json!({"amount_cents": -1500, "payee": null}),
        )
        .await;
    assert_eq!(v["amount_cents"], -1500);
    assert_eq!(v["payee"], Value::Null);
    assert_eq!(v["envelope_id"], json!(food_id));

    // Totals: checking -1500 -300 -800 = -2600; card -2000 + 300 = -1700.
    let (_, totals) = app.get("/api/budget/account-totals", &a).await;
    let find = |id: &str| {
        totals
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["account_id"] == id)
            .unwrap()["total_cents"]
            .clone()
    };
    assert_eq!(find(&checking_id), -2600);
    assert_eq!(find(&card_id), -1700);
    let (_, monthly) = app.get("/api/budget/monthly-totals", &a).await;
    let jan_food = monthly
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["month"] == "2026-01" && r["envelope_id"] == json!(food_id))
        .unwrap();
    assert_eq!(jan_food["total_cents"], -1500);

    // Import: two new rows, one duplicate inside the batch, then a re-import.
    let rows = json!({"rows": [
        {"account_id": checking_id, "date": "2026-03-01", "amount_cents": 100, "import_hash": "h1"},
        {"account_id": checking_id, "date": "2026-03-02", "amount_cents": 200, "import_hash": "h2"},
        {"account_id": checking_id, "date": "2026-03-02", "amount_cents": 200, "import_hash": "h2"}
    ]});
    let (st, v) = app.post("/api/transactions/import", &a, rows.clone()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v, json!({"inserted": 2, "skipped": 1}));
    assert_eq!(
        app.post("/api/transactions/import", &a, rows).await.1,
        json!({"inserted": 0, "skipped": 3})
    );
    let (_, v) = app
        .post(
            "/api/transactions/existing-hashes",
            &a,
            json!({"hashes": ["h1", "h9"]}),
        )
        .await;
    assert_eq!(v, json!({"hashes": ["h1"]}));

    // An import with one bad row inserts nothing.
    let (st, _) = app
        .post("/api/transactions/import", &a, json!({"rows": [
            {"account_id": checking_id, "date": "2026-04-01", "amount_cents": 1, "import_hash": "ok"},
            {"account_id": checking_id, "date": "2026-04-01", "amount_cents": 1, "kind": "weird"}
        ]}))
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(
        app.post(
            "/api/transactions/existing-hashes",
            &a,
            json!({"hashes": ["ok"]})
        )
        .await
        .1,
        json!({"hashes": []})
    );

    // Paycheck.
    assert_eq!(app.get("/api/paycheck", &a).await.1, Value::Null);
    let (st, pc) = app
        .put(
            "/api/paycheck",
            &a,
            json!({
            "payee": "", "start_date": "2026-01-01",
            "pay_days": [{"day": 15, "amount_cents": 240000}],
            "splits": [{"account_id": checking_id, "percent": 100}]}),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pc["payee"], "Paycheck");
    let (_, pc2) = app
        .put("/api/paycheck", &a, json!({"payee": "Job", "pay_days": []}))
        .await;
    assert_eq!(pc2["id"], pc["id"]);
    assert_eq!(pc2["start_date"], Value::Null);
    assert_eq!(pc2["splits"], json!([]));
    assert_eq!(
        app.put("/api/paycheck", &a, json!({"splits": {}})).await.0,
        StatusCode::BAD_REQUEST
    );

    // B cannot see or touch A's rows.
    assert_eq!(app.get("/api/accounts", &b).await.1, json!([]));
    assert_eq!(
        app.get("/api/transactions?month=2026-01", &b).await.1,
        json!([])
    );
    assert_eq!(
        app.patch(
            &format!("/api/accounts/{checking_id}"),
            &b,
            json!({"name": "mine"})
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.delete(&format!("/api/transactions/{gid}"), &b).await.0,
        StatusCode::NOT_FOUND
    );
    let (st, _) = app
        .post(
            "/api/transactions",
            &b,
            json!({"account_id": checking_id, "date": "2026-01-01", "amount_cents": 1}),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "B used A's account");
    assert_eq!(
        app.delete(&format!("/api/accounts/{checking_id}/transactions"), &b)
            .await
            .1,
        json!({"deleted": 0})
    );

    // A deletes one transaction, then clears the checking account.
    assert_eq!(
        app.delete(&format!("/api/transactions/{gid}"), &a).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.delete(&format!("/api/transactions/{gid}"), &a).await.0,
        StatusCode::NOT_FOUND
    );
    let (_, v) = app
        .delete(&format!("/api/accounts/{checking_id}/transactions"), &a)
        .await;
    assert_eq!(v, json!({"deleted": 4}));
    let (_, starting) = app.get("/api/transactions?kind=starting", &a).await;
    assert_eq!(starting.as_array().unwrap().len(), 1, "card rows stay");

    app.cleanup().await;
}
