//! Transaction and payee apply (R-080, R-159).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;

use altitude_backend::config::YnabConfig;
use altitude_backend::ynab::apply_transactions::{apply, TransactionStats};
use altitude_backend::ynab::map_transactions::{PayeeRecord, TransactionChanges};
use altitude_backend::ynab::sync::status;
use sqlx::PgPool;
use uuid::Uuid;

/// A new migrated database with one user.
async fn setup() -> (PgPool, common::DbGuard, Uuid) {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let user = new_user(&pool, "a@example.com").await;
    (pool, guard, user)
}

async fn new_user(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("insert into users (email, password_hash) values ($1, 'x') returning id")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn run(pool: &PgPool, user: Uuid, changes: &TransactionChanges) -> TransactionStats {
    let mut conn = pool.acquire().await.unwrap();
    apply(&mut conn, user, changes).await.unwrap()
}

fn payees(upserts: &[(&str, &str)], deletes: &[&str]) -> TransactionChanges {
    TransactionChanges {
        payees: upserts
            .iter()
            .map(|(id, name)| PayeeRecord {
                ynab_id: id.to_string(),
                name: name.to_string(),
            })
            .collect(),
        payee_deletes: deletes.iter().map(|id| id.to_string()).collect(),
        ..Default::default()
    }
}

/// The `(ynab_id, name)` rows of the user's payee cache, by id.
async fn cache(pool: &PgPool, user: Uuid) -> Vec<(String, String)> {
    sqlx::query_as("select ynab_id, name from ynab_payees where user_id = $1 order by ynab_id")
        .bind(user)
        .fetch_all(pool)
        .await
        .unwrap()
}

fn rows(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(id, name)| (id.to_string(), name.to_string()))
        .collect()
}

// R-080, D-3, D-32, ST-25: an upsert inserts a cache row, and a changed name overwrites it.
// An empty name stays empty. Another user's row with the same id stays.
#[tokio::test]
async fn payee_upserts_insert_and_rename_cache_rows() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    run(&pool, other, &payees(&[("p1", "Theirs")], &[])).await;

    let stats = run(&pool, user, &payees(&[("p1", "Shop"), ("p2", "")], &[])).await;
    assert_eq!((stats.payees_upserted, stats.payees_deleted), (2, 0));
    assert_eq!(
        cache(&pool, user).await,
        rows(&[("p1", "Shop"), ("p2", "")])
    );

    let stats = run(&pool, user, &payees(&[("p1", "Shop & Co")], &[])).await;
    assert_eq!((stats.payees_upserted, stats.payees_deleted), (1, 0));
    assert_eq!(
        cache(&pool, user).await,
        rows(&[("p1", "Shop & Co"), ("p2", "")])
    );
    assert_eq!(cache(&pool, other).await, rows(&[("p1", "Theirs")]));
    guard.drop_db(pool).await;
}

// R-080, D-32, ST-25: a payee delete removes only the named row of this user. A delete of an
// unknown payee is no error, changes nothing and is not counted.
#[tokio::test]
async fn payee_deletes_remove_cache_rows() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let both = payees(&[("p1", "Shop"), ("p2", "Cafe")], &[]);
    run(&pool, user, &both).await;
    run(&pool, other, &both).await;

    let stats = run(&pool, user, &payees(&[], &["p1"])).await;
    assert_eq!((stats.payees_upserted, stats.payees_deleted), (0, 1));
    assert_eq!(cache(&pool, user).await, rows(&[("p2", "Cafe")]));
    assert_eq!(
        cache(&pool, other).await,
        rows(&[("p1", "Shop"), ("p2", "Cafe")])
    );

    let stats = run(&pool, user, &payees(&[], &["p404"])).await;
    assert_eq!((stats.payees_upserted, stats.payees_deleted), (0, 0));
    assert_eq!(cache(&pool, user).await, rows(&[("p2", "Cafe")]));
    guard.drop_db(pool).await;
}

// R-159, D-47: a stored report without the transaction counters is read with each at 0.
#[tokio::test]
async fn stored_report_without_transaction_counters_reads_as_zero() {
    let (pool, guard, user) = setup().await;
    sqlx::query(
        "insert into ynab_sync_state (user_id, plan_id, plan_name, server_knowledge, \
           last_started_at, last_finished_at, last_status, last_report) \
         values ($1, 'p', 'P', 5, now(), now(), 'ok', $2::jsonb)",
    )
    .bind(user)
    .bind(
        r#"{"mode":"delta","plan_id":"p","plan_name":"P","server_knowledge":5,
            "accounts":{"upserted":0,"archived":0,"unknown_types":[]},
            "categories":{},"months":{},"transactions":{},
            "rounded_amounts":0,"balance_differences":[]}"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let config = YnabConfig::from_values(
        Some("token".to_string()),
        Some("a@example.com".to_string()),
        None,
        None,
    )
    .unwrap()
    .unwrap();

    let last_run = status(&pool, &config, user).await.unwrap().last_run;
    let report = last_run.and_then(|run| run.report).unwrap();
    let stats = report.stats.transactions;
    assert_eq!((stats.payees_upserted, stats.payees_deleted), (0, 0));
    guard.drop_db(pool).await;
}
