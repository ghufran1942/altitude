//! `load_known` and `replace_all` against a new database per test (R-066, R-065 before
//! migrations 0003 and 0004). Needs the sandbox database: `sandbox/run.sh`.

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

// R-066: the three maps equal the rows; another user's rows are absent; unlinked and
// non-credit accounts and non-subtransaction links do not count.
#[tokio::test]
async fn load_known_returns_payees_subtransaction_ids_and_credit_account_names() {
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
            credit_accounts: HashMap::from([("Visa".to_string(), "acc-visa".to_string())]),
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
