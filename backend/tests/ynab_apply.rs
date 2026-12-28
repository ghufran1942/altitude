//! `load_known` and `replace_all` against a new database per test (R-066, R-065).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;

use std::collections::{HashMap, HashSet};

use altitude_backend::ynab::apply::{load_known, replace_all};
use altitude_backend::ynab::model::Known;
use sqlx::PgPool;
use uuid::Uuid;

async fn new_user(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("insert into users (email, password_hash) values ($1, 'x') returning id")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn new_account(pool: &PgPool, user: Uuid, name: &str, kind: &str) -> Uuid {
    sqlx::query_scalar(
        "insert into accounts (user_id, name, kind) values ($1, $2, $3) returning id",
    )
    .bind(user)
    .bind(name)
    .bind(kind)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn new_link(pool: &PgPool, user: Uuid, kind: &str, ynab_id: &str, altitude_id: Uuid) {
    sqlx::query(
        "insert into ynab_links (user_id, kind, ynab_id, altitude_id) values ($1, $2, $3, $4)",
    )
    .bind(user)
    .bind(kind)
    .bind(ynab_id)
    .bind(altitude_id)
    .execute(pool)
    .await
    .unwrap();
}

async fn new_envelope(pool: &PgPool, user: Uuid, kind: &str, account: Option<Uuid>) -> Uuid {
    sqlx::query_scalar(
        "insert into envelopes (user_id, name, kind, linked_account_id) \
         values ($1, 'Card', $2, $3) returning id",
    )
    .bind(user)
    .bind(kind)
    .bind(account)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// A credit account with its account link, and a payment envelope of it with its category link.
async fn new_linked_card(pool: &PgPool, user: Uuid, category: &str, account: &str) {
    let card = new_account(pool, user, account, "credit").await;
    new_link(pool, user, "account", account, card).await;
    let envelope = new_envelope(pool, user, "payment", Some(card)).await;
    new_link(pool, user, "category", category, envelope).await;
}

async fn new_payee(pool: &PgPool, user: Uuid, ynab_id: &str, name: &str) {
    sqlx::query("insert into ynab_payees (user_id, ynab_id, name) values ($1, $2, $3)")
        .bind(user)
        .bind(ynab_id)
        .bind(name)
        .execute(pool)
        .await
        .unwrap();
}

async fn count(pool: &PgPool, table: &str, user: Uuid) -> i64 {
    sqlx::query_scalar(&format!("select count(*) from {table} where user_id = $1"))
        .bind(user)
        .fetch_one(pool)
        .await
        .unwrap()
}

// R-066: the three maps equal the rows; another user's rows are absent; accounts without a
// payment envelope and non-subtransaction links do not count.
#[tokio::test]
async fn load_known_returns_payees_and_subtransaction_ids() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    let card = new_account(&pool, a, "Visa", "credit").await;
    let bank = new_account(&pool, a, "Bank", "checking").await;
    new_account(&pool, a, "Unlinked", "credit").await;
    let b_card = new_account(&pool, b, "Other", "credit").await;
    new_payee(&pool, a, "p1", "Shop").await;
    new_payee(&pool, a, "p2", "Cafe").await;
    new_payee(&pool, b, "p9", "Theirs").await;
    new_link(&pool, a, "account", "acc-visa", card).await;
    new_link(&pool, a, "account", "acc-bank", bank).await;
    new_link(&pool, b, "account", "acc-b", b_card).await;
    new_link(&pool, a, "subtransaction", "s1", Uuid::new_v4()).await;
    new_link(&pool, a, "subtransaction", "s2", Uuid::new_v4()).await;
    new_link(&pool, a, "transaction", "t1", Uuid::new_v4()).await;
    new_link(&pool, b, "subtransaction", "s9", Uuid::new_v4()).await;

    let mut conn = pool.acquire().await.unwrap();
    let known = load_known(&mut conn, a).await.unwrap();
    drop(conn);
    assert_eq!(
        known,
        Known {
            payees: HashMap::from([
                ("p1".to_string(), "Shop".to_string()),
                ("p2".to_string(), "Cafe".to_string()),
            ]),
            subtransaction_ids: HashSet::from(["s1".to_string(), "s2".to_string()]),
            payment_categories: HashMap::new(),
        }
    );
    guard.drop_db(pool).await;
}

// R-066: a user with no rows gets three empty maps.
#[tokio::test]
async fn load_known_for_a_user_without_rows_is_empty() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    new_payee(&pool, b, "p9", "Theirs").await;
    let mut conn = pool.acquire().await.unwrap();
    let known = load_known(&mut conn, a).await.unwrap();
    drop(conn);
    assert_eq!(known, Known::default());
    guard.drop_db(pool).await;
}

// R-066, D-55, A92: each payment envelope with a category link and an account link gives
// category id -> account id, whatever the account kind and the archived flags.
#[tokio::test]
async fn load_known_maps_each_linked_payment_category_to_its_account() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    new_linked_card(&pool, a, "cat-visa", "acc-visa").await;
    new_linked_card(&pool, b, "cat-b", "acc-b").await;
    // An account that is no longer of kind credit, archived with its envelope.
    let old = new_account(&pool, a, "Old card", "checking").await;
    new_link(&pool, a, "account", "acc-old", old).await;
    let envelope = new_envelope(&pool, a, "payment", Some(old)).await;
    new_link(&pool, a, "category", "cat-old", envelope).await;
    for table in ["accounts", "envelopes"] {
        sqlx::query(&format!(
            "update {table} set archived = true where id in ($1, $2)"
        ))
        .bind(old)
        .bind(envelope)
        .execute(&pool)
        .await
        .unwrap();
    }

    let mut conn = pool.acquire().await.unwrap();
    let known = load_known(&mut conn, a).await.unwrap();
    drop(conn);
    assert_eq!(
        known.payment_categories,
        HashMap::from([
            ("cat-visa".to_string(), "acc-visa".to_string()),
            ("cat-old".to_string(), "acc-old".to_string()),
        ])
    );
    guard.drop_db(pool).await;
}

// R-066: a normal envelope, a missing category link, a missing linked account or a missing
// account link gives no entry. Links of another kind or of another user do not count.
#[tokio::test]
async fn load_known_leaves_out_envelopes_without_both_links() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    let linked = new_account(&pool, a, "Visa", "credit").await;
    new_link(&pool, a, "account", "acc-visa", linked).await;
    let unlinked = new_account(&pool, a, "Unlinked", "credit").await;
    new_link(&pool, a, "transaction", "t1", unlinked).await;
    new_link(&pool, b, "account", "acc-theirs", unlinked).await;

    let normal = new_envelope(&pool, a, "normal", Some(linked)).await;
    new_link(&pool, a, "category", "cat-normal", normal).await;
    let no_category = new_envelope(&pool, a, "payment", Some(linked)).await;
    new_link(&pool, a, "category_group", "group", no_category).await;
    new_link(&pool, b, "category", "cat-theirs", no_category).await;
    let no_account = new_envelope(&pool, a, "payment", None).await;
    new_link(&pool, a, "category", "cat-no-account", no_account).await;
    let no_account_link = new_envelope(&pool, a, "payment", Some(unlinked)).await;
    new_link(&pool, a, "category", "cat-unlinked", no_account_link).await;

    let mut conn = pool.acquire().await.unwrap();
    let known = load_known(&mut conn, a).await.unwrap();
    drop(conn);
    assert_eq!(known.payment_categories, HashMap::new());
    guard.drop_db(pool).await;
}

// R-065 (part before migrations 0003 and 0004): rows of user A go, rows of user B stay,
// users stay.
#[tokio::test]
async fn replace_all_deletes_the_users_rows_and_keeps_other_users_rows() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    for user in [a, b] {
        let acc = new_account(&pool, user, "Bank", "checking").await;
        let env: Uuid = sqlx::query_scalar(
            "insert into envelopes (user_id, name) values ($1, 'Food') returning id",
        )
        .bind(user)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into transactions (user_id, account_id, date, amount_cents, envelope_id) \
             values ($1, $2, '2026-03-01', -500, $3)",
        )
        .bind(user)
        .bind(acc)
        .bind(env)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into allocations (user_id, month, envelope_id, amount_cents) \
             values ($1, '2026-03', $2, 100)",
        )
        .bind(user)
        .bind(env)
        .execute(&pool)
        .await
        .unwrap();
        new_payee(&pool, user, "p", "N").await;
        new_link(&pool, user, "account", "a", acc).await;
    }

    let mut conn = pool.acquire().await.unwrap();
    replace_all(&mut conn, a).await.unwrap();
    drop(conn);
    for table in [
        "transactions",
        "allocations",
        "envelopes",
        "accounts",
        "ynab_links",
        "ynab_payees",
    ] {
        assert_eq!(count(&pool, table, a).await, 0, "{table} of A");
        assert_eq!(count(&pool, table, b).await, 1, "{table} of B");
    }
    let users: i64 = sqlx::query_scalar("select count(*) from users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 2);
    guard.drop_db(pool).await;
}

async fn new_group(pool: &PgPool, user: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar("insert into category_groups (user_id, name) values ($1, $2) returning id")
        .bind(user)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The user's `app_state` and `sessions` rows, every column.
async fn login_rows(pool: &PgPool, user: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "select to_jsonb(s)::text from app_state s where user_id = $1 \
         union all select to_jsonb(s)::text from sessions s where user_id = $1",
    )
    .bind(user)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// A paycheck row in which every column that has a default holds another value, `splits` not empty.
async fn new_paycheck(pool: &PgPool, user: Uuid) {
    sqlx::query(
        "insert into paychecks (user_id, payee, start_date, pay_days, splits) \
         values ($1, 'Acme', '2026-02-01', '[{\"day\": 15, \"amount_cents\": 240000}]', \
         jsonb_build_array(jsonb_build_object('account_id', gen_random_uuid(), 'percent', 60)))",
    )
    .bind(user)
    .execute(pool)
    .await
    .unwrap();
}

/// The user's paycheck row: every column but `splits`, then `splits`.
async fn paycheck(pool: &PgPool, user: Uuid) -> (String, String) {
    sqlx::query_as(
        "select (to_jsonb(p) - 'splits')::text, splits::text from paychecks p where user_id = $1",
    )
    .bind(user)
    .fetch_one(pool)
    .await
    .unwrap()
}

// R-065, D-6: category groups (with and without envelopes) and split parts of user A go, and
// A's paycheck `splits` becomes `[]` with the other columns unchanged. The groups, grouped
// envelope, split part and paycheck row of user B stay, as do A's app_state and sessions.
#[tokio::test]
async fn replace_all_deletes_the_users_category_groups_and_split_parts() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    let mut kept = Vec::new();
    for user in [a, b] {
        let account = new_account(&pool, user, "Bank", "checking").await;
        let group = new_group(&pool, user, "Bills").await;
        new_group(&pool, user, "").await;
        let envelope = new_envelope(&pool, user, "normal", None).await;
        sqlx::query("update envelopes set group_id = $1 where id = $2")
            .bind(group)
            .bind(envelope)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "with t as (insert into transactions (user_id, account_id, date, amount_cents) \
             values ($1, $2, '2026-03-01', -500) returning id) \
             insert into transaction_splits (user_id, transaction_id, amount_cents, envelope_id) \
             select $1, id, -500, $3 from t",
        )
        .bind(user)
        .bind(account)
        .bind(envelope)
        .execute(&pool)
        .await
        .unwrap();
        for sql in [
            "insert into app_state (user_id, data) values ($1, '{\"k\": 1}')",
            "insert into sessions (user_id, refresh_token_hash, expires_at) \
             values ($1, uuid_send($1), '2027-01-01T00:00:00Z')",
        ] {
            sqlx::query(sql).bind(user).execute(&pool).await.unwrap();
        }
        new_paycheck(&pool, user).await;
        kept.push(group);
    }
    let (columns_of_a, splits_of_a) = paycheck(&pool, a).await;
    assert_ne!(splits_of_a, "[]");
    let paycheck_of_b = paycheck(&pool, b).await;
    let before = login_rows(&pool, a).await;
    assert_eq!(before.len(), 2);

    let mut conn = pool.acquire().await.unwrap();
    replace_all(&mut conn, a).await.unwrap();
    drop(conn);

    for (table, of_b) in [
        ("category_groups", 2),
        ("transaction_splits", 1),
        ("envelopes", 1),
        ("transactions", 1),
        ("accounts", 1),
    ] {
        assert_eq!(count(&pool, table, a).await, 0, "{table} of A");
        assert_eq!(count(&pool, table, b).await, of_b, "{table} of B");
    }
    let b_group: Option<Uuid> =
        sqlx::query_scalar("select group_id from envelopes where user_id = $1")
            .bind(b)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(b_group, Some(kept[1]));
    assert_eq!(login_rows(&pool, a).await, before);
    assert_eq!(paycheck(&pool, a).await, (columns_of_a, "[]".to_string()));
    assert_eq!(paycheck(&pool, b).await, paycheck_of_b);
    guard.drop_db(pool).await;
}

// R-065: a user without a paycheck row is replaced without error and gets no paycheck row.
#[tokio::test]
async fn replace_all_for_a_user_without_a_paycheck_creates_none() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    new_account(&pool, a, "Bank", "checking").await;
    new_paycheck(&pool, b).await;
    let paycheck_of_b = paycheck(&pool, b).await;

    let mut conn = pool.acquire().await.unwrap();
    replace_all(&mut conn, a).await.unwrap();
    drop(conn);

    assert_eq!(count(&pool, "accounts", a).await, 0);
    assert_eq!(count(&pool, "paychecks", a).await, 0);
    assert_eq!(paycheck(&pool, b).await, paycheck_of_b);
    guard.drop_db(pool).await;
}
