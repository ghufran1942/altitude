//! Split parts of transactions (D-15), through the HTTP API.

mod common;

use std::cell::Cell;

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

/// Create a row at `path` and return its id.
async fn id_of(app: &TestApp, t: &str, path: &str, name: &str) -> Value {
    create(app, t, path, json!({"name": name})).await["id"].clone()
}

/// A transaction of -10000 on `account` with `splits`.
fn split_body(account: &Value, splits: Value) -> Value {
    json!({"account_id": account, "date": "2026-03-05", "amount_cents": -10000,
           "splits": splits})
}

/// The number of transaction rows and of part rows in the database.
async fn counts(app: &TestApp) -> (i64, i64) {
    sqlx::query_as(
        "select (select count(*) from transactions),
                (select count(*) from transaction_splits)",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

/// The parts of `row` without their ids, and the ids, each a distinct uuid.
fn take_ids(row: &Value) -> (Value, Vec<uuid::Uuid>) {
    let mut parts = row["splits"].clone();
    let mut ids: Vec<uuid::Uuid> = Vec::new();
    for p in parts.as_array_mut().unwrap() {
        let id = p.as_object_mut().unwrap().remove("id").unwrap();
        let id = id.as_str().unwrap().parse().unwrap();
        assert!(!ids.contains(&id), "{row}");
        ids.push(id);
    }
    (parts, ids)
}

/// A part as the API shows it, without the id.
fn shown(sort_order: i32, amount_cents: i64) -> Value {
    let mut p = part(0, sort_order, amount_cents);
    p.as_object_mut().unwrap().remove("id");
    p
}

// R-121 (D-15): the answer is 201 with the row and its parts, and the totals
// count the parts under their envelopes.
#[tokio::test]
async fn create_with_parts_stores_the_row_and_its_parts() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let e1 = id_of(&app, &t, "/api/envelopes", "Food").await;
    let e2 = id_of(&app, &t, "/api/envelopes", "Fuel").await;
    let splits = json!([{"amount_cents": -6000, "envelope_id": e1},
                        {"amount_cents": -4000, "envelope_id": e2}]);

    let row = create(&app, &t, TX, split_body(&account, splits)).await;
    assert_eq!(
        (&row["amount_cents"], &row["envelope_id"]),
        (&json!(-10000), &Value::Null)
    );
    let mut expected = [shown(0, -6000), shown(1, -4000)];
    expected[0]["envelope_id"] = e1.clone();
    expected[1]["envelope_id"] = e2.clone();
    assert_eq!(take_ids(&row).0, json!(expected), "{row}");
    assert_eq!(list(&app, &t, "month=2026-03").await, [row]);

    let (status, totals) = app.get("/api/budget/monthly-totals", &t).await;
    assert_eq!(status, StatusCode::OK, "{totals}");
    let mut totals = totals.as_array().unwrap().clone();
    totals.sort_by_key(|x| x["total_cents"].as_i64());
    assert_eq!(
        json!(totals),
        json!([{"envelope_id": e1, "month": "2026-03", "total_cents": -6000},
               {"envelope_id": e2, "month": "2026-03", "total_cents": -4000}])
    );
    app.cleanup().await;
}

// R-210 (D-65, A112): each part gets a new id and its position from 0; `id`
// and `sort_order` of the body are ignored; absent fields are null.
#[tokio::test]
async fn create_numbers_the_parts_and_ignores_their_id_and_sort_order() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let sent: uuid::Uuid = "00000000-0000-0000-0000-000000000077".parse().unwrap();
    let splits = json!([{"id": sent, "sort_order": 9, "amount_cents": -6000},
                        {"sort_order": 1, "amount_cents": -4000}]);

    let row = create(&app, &t, TX, split_body(&account, splits)).await;
    let (parts, ids) = take_ids(&row);
    assert_eq!(parts, json!([shown(0, -6000), shown(1, -4000)]), "{row}");
    assert!(!ids.contains(&sent), "{row}");
    assert_eq!(list(&app, &t, "month=2026-03").await, [row]);
    app.cleanup().await;
}

// R-150 (A15, ST-27), R-121: payees and notes of the row and of its parts come
// back unchanged, and so does every other field of a part.
#[tokio::test]
async fn create_returns_texts_and_part_fields_unchanged() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let savings = id_of(&app, &t, "/api/accounts", "Savings").await;
    let food = id_of(&app, &t, "/api/envelopes", "Food").await;
    let payee = r#"Café "Ü" \ 💳"#;
    let start = format!("line 1\nline 2 {payee}");
    let note = format!("{start}{}", "é".repeat(10_000 - start.chars().count()));
    assert_eq!(note.chars().count(), 10_000);

    let mut first = shown(0, -6000);
    first["envelope_id"] = food;
    let mut second = shown(1, -4000);
    second["transfer_account_id"] = savings;
    for p in [&mut first, &mut second] {
        p["payee"] = json!(payee);
        p["note"] = json!(note);
    }
    let parts = json!([first, second]);
    let mut body = split_body(&account, parts.clone());
    body["payee"] = json!(payee);
    body["note"] = json!(note);

    let row = create(&app, &t, TX, body).await;
    assert_eq!((&row["payee"], &row["note"]), (&json!(payee), &json!(note)));
    assert_eq!(take_ids(&row).0, parts);
    assert_eq!(list(&app, &t, "month=2026-03").await, [row]);
    app.cleanup().await;
}

// R-124 (D-14, ST-24), R-121: a bad second part refuses the whole request, so
// neither the row nor the good first part stays. A part without an amount is a
// body that cannot be read (Defaults: the status of axum).
#[tokio::test]
async fn a_refused_part_writes_nothing() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let other = user(&app, "b@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let envelope = id_of(&app, &other, "/api/envelopes", "Theirs").await;
    let their_account = id_of(&app, &other, "/api/accounts", "Theirs").await;
    let unknown = Some(json!({"error": "unknown reference"}));

    for (second, status, error) in [
        (
            json!({"amount_cents": -4000, "envelope_id": envelope}),
            StatusCode::BAD_REQUEST,
            unknown.clone(),
        ),
        (
            json!({"amount_cents": -4000, "transfer_account_id": their_account}),
            StatusCode::BAD_REQUEST,
            unknown,
        ),
        (json!({"note": "n"}), StatusCode::UNPROCESSABLE_ENTITY, None),
    ] {
        let splits = json!([{"amount_cents": -6000}, second]);
        let (got, answer) = app.post(TX, &t, split_body(&account, splits)).await;
        assert_eq!(got, status, "{second}: {answer}");
        if let Some(error) = error {
            assert_eq!(answer, error, "{second}");
        }
        assert_eq!(counts(&app).await, (0, 0), "{second}");
    }
    app.cleanup().await;
}

// R-195 (D-15, A87): `[]` and `null` mean not split, also for a transfer.
#[tokio::test]
async fn empty_or_null_splits_create_a_row_that_is_not_split() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let savings = id_of(&app, &t, "/api/accounts", "Savings").await;
    let food = id_of(&app, &t, "/api/envelopes", "Food").await;

    for splits in [json!([]), Value::Null] {
        let mut plain = split_body(&account, splits.clone());
        plain["envelope_id"] = food.clone();
        let row = create(&app, &t, TX, plain).await;
        assert_eq!(
            (&row["splits"], &row["envelope_id"]),
            (&json!([]), &food),
            "{splits}"
        );

        let mut transfer = split_body(&account, splits.clone());
        transfer["kind"] = json!("transfer");
        transfer["transfer_account_id"] = savings.clone();
        let row = create(&app, &t, TX, transfer).await;
        assert_eq!(
            (&row["splits"], &row["transfer_account_id"]),
            (&json!([]), &savings),
            "{splits}"
        );
    }
    assert_eq!(counts(&app).await, (4, 0));
    app.cleanup().await;
}

// R-125 (D-15, A124): an import row ignores `splits` of any type.
#[tokio::test]
async fn import_ignores_splits() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let valid = json!([{"amount_cents": -6000}, {"amount_cents": -4000}]);
    let rows: Vec<Value> = [valid, json!("x"), Value::Null]
        .into_iter()
        .map(|splits| split_body(&account, splits))
        .collect();

    let (status, answer) = app
        .post("/api/transactions/import", &t, json!({"rows": rows}))
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer, json!({"inserted": 3, "skipped": 0}));
    assert_eq!(counts(&app).await, (3, 0));
    app.cleanup().await;
}

// R-122 (D-15, A85, A87): a create with parts is refused with the first text
// that applies, in the order count, sum, envelope, transfer, kind, and writes
// nothing. 2 and 100 parts are the limits that are accepted.
#[tokio::test]
async fn create_refuses_parts_with_the_first_text_that_applies() {
    const COUNT: &str = "a split needs 2 to 100 parts";
    const SUM: &str = "split amounts must add up to amount_cents";
    const ENVELOPE: &str = "a split transaction cannot have an envelope";
    const TRANSFER: &str = "a split transaction cannot be a transfer";
    const KIND: &str = "a split transaction must be kind normal";

    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let y = id_of(&app, &t, "/api/accounts", "Savings").await;
    let e1 = id_of(&app, &t, "/api/envelopes", "Food").await;

    // A body of -10000 with parts of `amounts`, and `parent` fields on top.
    let body = |amounts: &[i64], parent: Value| {
        let parts = amounts.iter().map(|a| json!({"amount_cents": a}));
        let mut body = split_body(&account, parts.collect());
        let fields = parent.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(fields);
        body
    };
    let (good, bad) = ([-6000, -4000], [-6000, -3999]);
    // 101 parts that add up to -10000.
    let mut too_many = vec![-100; 99];
    too_many.extend([-50, -50]);
    let all = json!({"envelope_id": e1, "transfer_account_id": y, "kind": "transfer"});
    let cases = [
        // One rule broken.
        (body(&[-10000], json!({})), COUNT),
        (body(&too_many, json!({})), COUNT),
        (body(&bad, json!({})), SUM),
        (body(&[-6000, -4001], json!({})), SUM),
        // The true sum is not -2, although it is -2 in wrapping i64.
        (
            body(&[i64::MAX, i64::MAX], json!({"amount_cents": -2})),
            SUM,
        ),
        (body(&good, json!({"envelope_id": e1})), ENVELOPE),
        (body(&good, json!({"transfer_account_id": y})), TRANSFER),
        (body(&good, json!({"kind": "transfer"})), KIND),
        (body(&good, json!({"kind": "starting"})), KIND),
        // Several rules broken: the first text wins.
        (body(&[-1], all.clone()), COUNT),
        (body(&[-1; 101], all.clone()), COUNT),
        (body(&bad, all.clone()), SUM),
        (body(&good, all.clone()), ENVELOPE),
        (
            body(&good, json!({"transfer_account_id": y, "kind": "transfer"})),
            TRANSFER,
        ),
    ];
    for (body, text) in cases {
        let (status, answer) = app.post(TX, &t, body.clone()).await;
        assert_eq!(
            (status, answer),
            (StatusCode::BAD_REQUEST, json!({"error": text})),
            "{body}"
        );
        assert_eq!(counts(&app).await, (0, 0), "{body}");
    }

    let unset = json!({"envelope_id": null, "transfer_account_id": null, "kind": "normal"});
    for amounts in [good.to_vec(), vec![-100; 100]] {
        let row = create(&app, &t, TX, body(&amounts, unset.clone())).await;
        assert_eq!(row["splits"].as_array().unwrap().len(), amounts.len());
    }
    assert_eq!(counts(&app).await, (2, 102));
    app.cleanup().await;
}

/// Parts of `amounts`, as a request body sends them.
fn parts_of(amounts: &[i64]) -> Value {
    amounts.iter().map(|a| json!({"amount_cents": a})).collect()
}

/// The row with the id of `row`, as `GET` shows it now.
async fn stored(app: &TestApp, t: &str, row: &Value) -> Value {
    let rows = list(app, t, "month=2026-03").await;
    rows.into_iter().find(|r| r["id"] == row["id"]).unwrap()
}

/// `PATCH` the transaction `row` with `body`.
async fn update(app: &TestApp, t: &str, row: &Value, body: &Value) -> (StatusCode, Value) {
    let path = format!("{TX}/{}", row["id"].as_str().unwrap());
    app.patch(&path, t, body.clone()).await
}

// R-123, R-210 (D-15, D-65, A112): an array replaces all parts, with new ids and
// positions from 0 in input order; `id` and `sort_order` of the body are
// ignored. An absent `splits` keeps the parts.
#[tokio::test]
async fn update_replaces_the_parts_and_keeps_them_when_splits_is_absent() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let body = split_body(&account, parts_of(&[-6000, -4000]));
    let row = create(&app, &t, TX, body).await;
    let mut ids = take_ids(&row).1;

    // The parts of the answer in reverse order, with their ids and positions.
    let reversed = json!([row["splits"][1], row["splits"][0]]);
    for (splits, amounts) in [
        (reversed, vec![-4000, -6000]),
        (parts_of(&[-5000, -3000, -2000]), vec![-5000, -3000, -2000]),
        (parts_of(&[-100; 100]), vec![-100; 100]),
    ] {
        let (status, got) = update(&app, &t, &row, &json!({"splits": splits})).await;
        assert_eq!(status, StatusCode::OK, "{got}");
        let (parts, new_ids) = take_ids(&got);
        let expected: Vec<Value> = (0..).zip(&amounts).map(|(i, a)| shown(i, *a)).collect();
        assert_eq!(parts, json!(expected), "{got}");
        assert!(new_ids.iter().all(|id| !ids.contains(id)), "{got}");
        ids = new_ids;
        assert_eq!(stored(&app, &t, &row).await, got);
        assert_eq!(counts(&app).await, (1, amounts.len() as i64));

        let (status, kept) = update(&app, &t, &row, &json!({"note": "x"})).await;
        assert_eq!(status, StatusCode::OK, "{kept}");
        assert_eq!(
            (&kept["note"], &kept["splits"]),
            (&json!("x"), &got["splits"])
        );
    }
    app.cleanup().await;
}

// R-123 (D-15, A87): `[]` and `null` remove the parts, and the row is then not
// split, so it can take an envelope or become a transfer in the same update.
#[tokio::test]
async fn update_with_empty_or_null_splits_removes_the_parts() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let savings = id_of(&app, &t, "/api/accounts", "Savings").await;
    let food = id_of(&app, &t, "/api/envelopes", "Food").await;

    for patch in [
        json!({"splits": []}),
        json!({"splits": null}),
        json!({"splits": [], "envelope_id": food}),
        json!({"splits": null, "transfer_account_id": savings, "kind": "transfer"}),
    ] {
        let body = split_body(&account, parts_of(&[-6000, -4000]));
        let mut expected = create(&app, &t, TX, body).await;
        for (field, value) in patch.as_object().unwrap() {
            expected[field] = value.clone();
        }
        expected["splits"] = json!([]);

        let (status, got) = update(&app, &t, &expected, &patch).await;
        assert_eq!((status, &got), (StatusCode::OK, &expected), "{patch}");
        assert_eq!(stored(&app, &t, &expected).await, expected, "{patch}");
        assert_eq!(counts(&app).await.1, 0, "{patch}");
    }
    app.cleanup().await;
}

// R-122, R-124, R-210 (D-14, D-15, A85, ST-24): an update with parts is checked
// against the row after the update, with the first text that applies. A refused
// update changes neither the row nor its parts.
#[tokio::test]
async fn update_refuses_bad_parts_and_changes_nothing() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let other = user(&app, "b@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let y = id_of(&app, &t, "/api/accounts", "Savings").await;
    let e1 = id_of(&app, &t, "/api/envelopes", "Food").await;
    let their_envelope = id_of(&app, &other, "/api/envelopes", "Theirs").await;
    let their_account = id_of(&app, &other, "/api/accounts", "Theirs").await;

    let base = split_body(&account, Value::Null);
    let with = |fields: Value| {
        let mut body = base.clone();
        let fields = fields.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(fields);
        body
    };
    let split_row = json!({"splits": parts_of(&[-7000, -3000])});
    let split = create(&app, &t, TX, with(split_row)).await;
    let enveloped = create(&app, &t, TX, with(json!({"envelope_id": e1}))).await;
    let transfer = json!({"kind": "transfer", "transfer_account_id": y});
    let transfer = create(&app, &t, TX, with(transfer)).await;
    let starting = create(&app, &t, TX, with(json!({"kind": "starting"}))).await;

    let good = parts_of(&[-6000, -4000]);
    let second = |part: Value| json!([{"amount_cents": -6000}, part]);
    let bad_envelope = second(json!({"amount_cents": -4000, "envelope_id": their_envelope}));
    let bad_account = second(json!({"amount_cents": -4000,
                                    "transfer_account_id": their_account}));
    let cases = [
        (
            &split,
            json!({"splits": parts_of(&[-1]), "envelope_id": e1, "kind": "transfer"}),
            "a split needs 2 to 100 parts",
        ),
        (
            &split,
            json!({"splits": parts_of(&[[-100; 99].as_slice(), &[-50, -50]].concat())}),
            "a split needs 2 to 100 parts",
        ),
        (
            &split,
            json!({"splits": parts_of(&[-6000, -3999])}),
            "split amounts must add up to amount_cents",
        ),
        (
            &split,
            json!({"splits": good, "amount_cents": -9000, "envelope_id": e1}),
            "split amounts must add up to amount_cents",
        ),
        (
            &enveloped,
            json!({"splits": good}),
            "a split transaction cannot have an envelope",
        ),
        (
            &transfer,
            json!({"splits": good}),
            "a split transaction cannot be a transfer",
        ),
        (
            &transfer,
            json!({"splits": good, "transfer_account_id": null}),
            "a split transaction must be kind normal",
        ),
        (
            &starting,
            json!({"splits": good}),
            "a split transaction must be kind normal",
        ),
        (&split, json!({"splits": bad_envelope}), "unknown reference"),
        (
            &enveloped,
            json!({"splits": bad_account, "envelope_id": null}),
            "unknown reference",
        ),
    ];
    for (row, mut patch, text) in cases {
        patch["note"] = json!("changed");
        let before = (stored(&app, &t, row).await, counts(&app).await);
        let (status, answer) = update(&app, &t, row, &patch).await;
        assert_eq!(
            (status, answer),
            (StatusCode::BAD_REQUEST, json!({"error": text})),
            "{patch}"
        );
        let after = (stored(&app, &t, row).await, counts(&app).await);
        assert_eq!(after, before, "{patch}");
    }

    // A body that cannot be read, and the row of another user.
    let before = (stored(&app, &t, &split).await, counts(&app).await);
    let unreadable = json!({"splits": second(json!({"note": "n"})), "note": "changed"});
    let (status, answer) = update(&app, &t, &split, &unreadable).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    let (status, answer) = update(&app, &other, &split, &json!({"splits": good})).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
    let after = (stored(&app, &t, &split).await, counts(&app).await);
    assert_eq!(after, before);
    app.cleanup().await;
}

// R-122 (D-15, A87): the values after the update count, not the stored ones, so
// an update can clear what forbids a split, or set the amount, with the parts.
#[tokio::test]
async fn update_accepts_parts_that_fit_the_row_after_the_update() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let y = id_of(&app, &t, "/api/accounts", "Savings").await;
    let e1 = id_of(&app, &t, "/api/envelopes", "Food").await;

    for (field, value, mut patch) in [
        ("envelope_id", e1, json!({"envelope_id": null})),
        (
            "transfer_account_id",
            y,
            json!({"transfer_account_id": null}),
        ),
        ("kind", json!("starting"), json!({"kind": "normal"})),
        ("amount_cents", json!(-1), json!({"amount_cents": -10000})),
    ] {
        let mut body = split_body(&account, Value::Null);
        body[field] = value;
        let row = create(&app, &t, TX, body).await;
        patch["splits"] = parts_of(&[-6000, -4000]);

        let (status, got) = update(&app, &t, &row, &patch).await;
        assert_eq!(status, StatusCode::OK, "{patch}: {got}");
        assert_eq!(got[field], patch[field], "{got}");
        assert_eq!(take_ids(&got).0, json!([shown(0, -6000), shown(1, -4000)]));
        assert_eq!(stored(&app, &t, &row).await, got);
    }
    assert_eq!(counts(&app).await, (4, 8));
    app.cleanup().await;
}

const COUNT: &str = "a split needs 2 to 100 parts";
const SUM: &str = "split amounts must add up to amount_cents";

/// `PATCH` `row` with `body`: 400 with `text`, the row and all parts unchanged.
async fn refused(app: &TestApp, t: &str, row: &Value, body: Value, text: &str) {
    let before = (stored(app, t, row).await, counts(app).await);
    let (status, answer) = update(app, t, row, &body).await;
    assert_eq!(
        (status, answer),
        (StatusCode::BAD_REQUEST, json!({"error": text})),
        "{body}"
    );
    let after = (stored(app, t, row).await, counts(app).await);
    assert_eq!(after, before, "{body}");
}

/// `PATCH` `row` with `body`: 200, only the fields of `body` differ, the parts
/// stay. Returns the new row.
async fn accepted(app: &TestApp, t: &str, row: &Value, body: Value) -> Value {
    let mut expected = stored(app, t, row).await;
    for (field, value) in body.as_object().unwrap() {
        // `null` keeps the value of a field that cannot be null.
        if !(value.is_null() && (field == "amount_cents" || field == "kind")) {
            expected[field] = value.clone();
        }
    }
    let (status, got) = update(app, t, row, &body).await;
    assert_eq!((status, &got), (StatusCode::OK, &expected), "{body}");
    assert_eq!(stored(app, t, row).await, expected, "{body}");
    got
}

// R-196 (D-15, A86): on a row that keeps its parts, an update of the amount,
// envelope, transfer account or kind is checked on the resulting row, with the
// first text that applies. The same bodies pass on a row without parts.
#[tokio::test]
async fn update_of_a_split_row_that_keeps_its_parts_is_checked() {
    const ENVELOPE: &str = "a split transaction cannot have an envelope";
    const TRANSFER: &str = "a split transaction cannot be a transfer";
    const KIND: &str = "a split transaction must be kind normal";

    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let y = id_of(&app, &t, "/api/accounts", "Savings").await;
    let e1 = id_of(&app, &t, "/api/envelopes", "Food").await;
    let body = split_body(&account, parts_of(&[-6000, -4000]));
    let split = create(&app, &t, TX, body).await;

    for (patch, text) in [
        (json!({"amount_cents": -1}), SUM),
        (json!({"envelope_id": e1}), ENVELOPE),
        (json!({"transfer_account_id": y}), TRANSFER),
        (json!({"kind": "transfer"}), KIND),
        (json!({"kind": "starting"}), KIND),
        (
            json!({"amount_cents": -1, "envelope_id": e1, "kind": "transfer"}),
            SUM,
        ),
        (
            json!({"envelope_id": e1, "transfer_account_id": y, "kind": "transfer"}),
            ENVELOPE,
        ),
        (
            json!({"transfer_account_id": y, "kind": "transfer"}),
            TRANSFER,
        ),
    ] {
        let plain = split_body(&account, Value::Null);
        let plain = create(&app, &t, TX, plain).await;
        accepted(&app, &t, &plain, patch.clone()).await;
        refused(&app, &t, &split, patch, text).await;
    }

    let fits = json!({"amount_cents": -10000, "envelope_id": null,
                      "transfer_account_id": null, "kind": "normal"});
    accepted(&app, &t, &split, fits).await;
    app.cleanup().await;
}

// R-197 (D-15, A90, A111, E6): after an account is deleted in SQL the other
// parts stay. An unchecked update passes; a checked one gets the count text for
// 1 part left and the sum text for 2 parts with another sum.
#[tokio::test]
async fn a_split_row_that_lost_a_part_refuses_only_checked_updates() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let other = id_of(&app, &t, "/api/accounts", "Other").await;
    let y = id_of(&app, &t, "/api/accounts", "Savings").await;
    let e1 = id_of(&app, &t, "/api/envelopes", "Food").await;
    let e2 = id_of(&app, &t, "/api/envelopes", "Fuel").await;
    let transfer = json!({"amount_cents": -3000, "transfer_account_id": y});

    let two = json!([{"amount_cents": -7000, "envelope_id": e1}, transfer]);
    let one_left = create(&app, &t, TX, split_body(&account, two)).await;
    let three = json!([{"amount_cents": -5000, "envelope_id": e1},
                       {"amount_cents": -2000, "envelope_id": e2}, transfer]);
    let two_left = create(&app, &t, TX, split_body(&account, three)).await;
    sqlx::query("delete from accounts where id = $1::uuid")
        .bind(y.as_str().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(counts(&app).await, (2, 3));

    // None of the four checked fields; `null` does not set an amount or a kind.
    for patch in [
        json!({"note": "x"}),
        json!({"account_id": other, "date": "2026-03-06", "payee": "p", "cleared": true}),
        json!({"amount_cents": null, "kind": null}),
    ] {
        accepted(&app, &t, &one_left, patch.clone()).await;
        accepted(&app, &t, &two_left, patch).await;
    }
    // Each row needs its own hash.
    accepted(&app, &t, &one_left, json!({"import_hash": "h1"})).await;
    accepted(&app, &t, &two_left, json!({"import_hash": "h2"})).await;

    for patch in [
        json!({"amount_cents": -10000}),
        json!({"amount_cents": -7000}),
        json!({"envelope_id": null}),
        json!({"envelope_id": e1}),
        json!({"transfer_account_id": null}),
        json!({"kind": "normal"}),
    ] {
        refused(&app, &t, &one_left, patch, COUNT).await;
    }
    for patch in [
        json!({"amount_cents": -10000}),
        json!({"envelope_id": e1}),
        json!({"transfer_account_id": null}),
        json!({"kind": "transfer"}),
    ] {
        refused(&app, &t, &two_left, patch, SUM).await;
    }
    accepted(&app, &t, &two_left, json!({"amount_cents": -7000})).await;

    let (status, got) = update(&app, &t, &one_left, &json!({"splits": []})).await;
    assert_eq!((status, &got["splits"]), (StatusCode::OK, &json!([])));
    assert_eq!(counts(&app).await, (2, 2));
    app.cleanup().await;
}

fn by_id(mut rows: Vec<Value>) -> Vec<Value> {
    rows.sort_by_key(|r| r["id"].to_string());
    rows
}

// R-211 (D-63, D-14, A110): the history of an account through a date also has
// each split row of the caller with a part that is a transfer to the account,
// once and with all its parts. The order of the rows is not fixed.
#[tokio::test]
async fn account_history_has_split_rows_with_a_transfer_part_to_the_account() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let other = user(&app, "b@example.com").await;
    let x = id_of(&app, &t, "/api/accounts", "Main").await;
    let y = id_of(&app, &t, "/api/accounts", "Savings").await;
    let z = id_of(&app, &t, "/api/accounts", "Cash").await;
    let e1 = id_of(&app, &t, "/api/envelopes", "Food").await;
    let their_x = id_of(&app, &other, "/api/accounts", "Theirs").await;
    let their_y = id_of(&app, &other, "/api/accounts", "Theirs too").await;

    let dated = |account: &Value, fields: Value| {
        let mut body = split_body(account, Value::Null);
        body["date"] = json!("2026-03-10");
        let fields = fields.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(fields);
        body
    };
    let to = |account: &Value, amount: i64| json!({"amount_cents": amount, "transfer_account_id": account});
    let food = json!({"amount_cents": -7000, "envelope_id": e1});

    let one = json!({"splits": [food, to(&y, -3000)]});
    let one = create(&app, &t, TX, dated(&x, one)).await;
    let two = json!({"splits": [to(&y, -6000), to(&y, -4000)]});
    let two = create(&app, &t, TX, dated(&x, two)).await;
    let elsewhere = json!({"splits": parts_of(&[-7000, -3000])});
    let elsewhere = create(&app, &t, TX, dated(&x, elsewhere)).await;
    let whole = json!({"kind": "transfer", "transfer_account_id": y});
    let whole = create(&app, &t, TX, dated(&x, whole)).await;
    let on_y = create(&app, &t, TX, dated(&y, json!({}))).await;
    let theirs = json!({"splits": [to(&their_y, -7000), to(&their_y, -3000)]});
    let theirs = create(&app, &other, TX, dated(&their_x, theirs)).await;
    assert_eq!(one["splits"].as_array().unwrap().len(), 2, "{one}");

    let through = |account: &Value, day: &str| {
        let account = account.as_str().unwrap();
        format!("account_id={account}&through={day}")
    };
    let of_y = [&one, &two, &whole, &on_y];
    let of_x = [&one, &two, &elsewhere, &whole];
    for (token, account, day, expected) in [
        (&t, &y, "2026-03-10", of_y.as_slice()),
        (&t, &y, "2026-03-31", of_y.as_slice()),
        (&t, &y, "2026-03-09", &[]),
        (&t, &x, "2026-03-10", of_x.as_slice()),
        (&t, &z, "2026-03-10", &[]),
        (&t, &their_y, "2026-03-10", &[]),
        (&other, &y, "2026-03-10", &[]),
        (&other, &their_y, "2026-03-10", &[&theirs]),
    ] {
        let query = through(account, day);
        let rows = by_id(list(&app, token, &query).await);
        let expected = by_id(expected.iter().map(|&r| r.clone()).collect());
        assert_eq!(rows, expected, "{query}");
    }
    app.cleanup().await;
}

// R-222 (D-15, A86, E4, E5): of two updates of one split row, the second waits
// for the first and is checked on the row and the parts that the first wrote.
// The first update is a second connection that holds its change until the
// database shows that the `PATCH` waits for it.
#[tokio::test]
async fn a_second_update_of_a_split_row_waits_and_is_checked_on_the_first() {
    let app = spawn().await;
    let t = user(&app, "a@example.com").await;
    let account = id_of(&app, &t, "/api/accounts", "Main").await;
    let body = split_body(&account, parts_of(&[-6000, -4000]));
    let row = create(&app, &t, TX, body).await;

    let mut first = app.pool.begin().await.unwrap();
    let first_pid: i32 = sqlx::query_scalar("select pg_backend_pid()")
        .fetch_one(&mut *first)
        .await
        .unwrap();
    for sql in [
        "update transactions set amount_cents = -9000 where id = $1::uuid",
        "update transaction_splits set amount_cents = -5000
         where transaction_id = $1::uuid and amount_cents = -6000",
    ] {
        let done = sqlx::query(sql)
            .bind(row["id"].as_str().unwrap())
            .execute(&mut *first)
            .await
            .unwrap();
        assert_eq!(done.rows_affected(), 1, "{sql}");
    }

    let patch = json!({"amount_cents": -10000});
    let ended = Cell::new(false);
    let second = async {
        let answer = update(&app, &t, &row, &patch).await;
        ended.set(true);
        answer
    };
    // Commits when a session waits for the first connection, or when the `PATCH`
    // has ended without a wait. True in the first case.
    let release = async {
        let mut waited = false;
        while !waited && !ended.get() {
            waited = sqlx::query_scalar(
                "select exists (select 1 from pg_locks
                 where not granted and $1 = any(pg_blocking_pids(pid)))",
            )
            .bind(first_pid)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        }
        first.commit().await.unwrap();
        waited
    };
    let (answer, waited) = tokio::join!(second, release);

    assert_eq!(
        answer,
        (StatusCode::BAD_REQUEST, json!({"error": SUM})),
        "waited: {waited}"
    );
    assert!(waited, "the PATCH did not wait for the first update");
    let after = stored(&app, &t, &row).await;
    assert_eq!(after["amount_cents"], json!(-9000), "{after}");
    assert_eq!(
        take_ids(&after).0,
        json!([shown(0, -5000), shown(1, -4000)]),
        "{after}"
    );
    assert_eq!(counts(&app).await, (1, 2));
    app.cleanup().await;
}
