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
