//! Account balance check of a sync run (R-090). Needs the sandbox database: `sandbox/run.sh`.
//! The sync brings only accounts here, so the rows of a balance are inserted directly.

mod common;
mod fake_ynab;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::model::SyncMode;
use altitude_backend::ynab::sync::{run_sync, status, BalanceDifference, SyncReport};
use fake_ynab::FakeYnab;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// YNAB id, name, balance in milliunits, closed, deleted.
type Acc = (&'static str, &'static str, i64, bool, bool);

fn cfg(fake: &FakeYnab) -> YnabConfig {
    YnabConfig {
        token: Secret::new("tok"),
        user_email: "ann@example.com".to_string(),
        plan_id: Some("p1".to_string()),
        interval_minutes: 30,
        base_url: fake.url(),
        timeout: std::time::Duration::from_secs(5),
    }
}

/// A plan export that holds only these accounts.
fn export(accounts: &[Acc]) -> String {
    let accounts: Vec<_> = accounts
        .iter()
        .map(|&(id, name, balance, closed, deleted)| {
            json!({"id": id, "name": name, "type": "checking", "on_budget": true,
                   "closed": closed, "balance": balance, "cleared_balance": 0,
                   "uncleared_balance": 0, "deleted": deleted})
        })
        .collect();
    let format = json!({"iso_code": "USD", "example_format": "123,456.78", "decimal_digits": 2,
        "decimal_separator": ".", "symbol_first": true, "group_separator": ",",
        "currency_symbol": "$", "display_symbol": true});
    json!({"data": {"server_knowledge": 5, "plan":
        {"id": "p1", "name": "P", "currency_format": format, "accounts": accounts}}})
    .to_string()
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

/// One run against a fake that exports `accounts`.
async fn sync(pool: &PgPool, user: Uuid, mode: SyncMode, accounts: &[Acc]) -> SyncReport {
    let fake = FakeYnab::start(200, &export(accounts)).await;
    run_sync(pool, &cfg(&fake), user, mode).await.unwrap()
}

/// The Altitude id of a synced account.
async fn linked(pool: &PgPool, ynab_id: &str) -> Uuid {
    sqlx::query_scalar("select altitude_id from ynab_links where kind = 'account' and ynab_id = $1")
        .bind(ynab_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Inserts one transaction and returns its id.
async fn row(
    pool: &PgPool,
    user: Uuid,
    account: Uuid,
    cents: i64,
    kind: &str,
    to: Option<Uuid>,
) -> Uuid {
    sqlx::query_scalar(
        "insert into transactions (user_id, account_id, date, amount_cents, kind,
           transfer_account_id) values ($1, $2, '2026-03-02', $3, $4, $5) returning id",
    )
    .bind(user)
    .bind(account)
    .bind(cents)
    .bind(kind)
    .bind(to)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn diff(account_id: Uuid, name: &str, altitude_cents: i64, ynab_cents: i64) -> BalanceDifference {
    BalanceDifference {
        account_id,
        name: name.to_string(),
        altitude_cents,
        ynab_cents,
    }
}

// R-090, R-040, D-28, A20, S3-I110: an account without rows has the Altitude balance 0. The list
// is sorted by name, then id, not in export order. 20005 milliunits are 2001 cents.
#[tokio::test]
async fn accounts_without_rows_are_listed_by_name_then_id() {
    let (pool, guard, user) = setup().await;
    let accounts: [Acc; 7] = [
        ("t1", "Twin", 1000, false, false),
        ("t2", "Twin", 2000, false, false),
        ("t3", "Twin", 3000, false, false),
        ("t4", "Twin", 4000, false, false),
        ("t5", "Twin", 5000, false, false),
        ("n", "Nil", 0, false, false),
        ("a", "Alpha", 20005, false, false),
    ];
    let report = sync(&pool, user, SyncMode::Replace, &accounts).await;
    let mut twins = Vec::new();
    for (n, id) in (1..).zip(["t1", "t2", "t3", "t4", "t5"]) {
        twins.push(diff(linked(&pool, id).await, "Twin", 0, n * 100));
    }
    twins.sort_by_key(|d| d.account_id);
    let mut expected = vec![diff(linked(&pool, "a").await, "Alpha", 0, 2001)];
    expected.extend(twins);
    assert_eq!(report.balance_differences, expected);
    guard.drop_db(pool).await;
}

// R-090, D-28, A20, S3-I110: the Altitude balance counts plain and starting rows, both sides of a
// transfer and a transfer part of a split. Only non-deleted accounts of the export are compared,
// closed ones too. The stored report holds the list. Equal balances give an empty list.
#[tokio::test]
async fn difference_is_between_the_rows_and_the_exported_balance() {
    let (pool, guard, user) = setup().await;
    let first: [Acc; 5] = [
        ("c", "Checking", 100_000, false, false),
        ("s", "Savings", 30_000, false, false),
        ("x", "Closed", 0, false, false),
        ("g", "Gone", 7000, false, false),
        ("u", "Unsent", 8000, false, false),
    ];
    sync(&pool, user, SyncMode::Replace, &first).await;
    let checking = linked(&pool, "c").await;
    let savings = linked(&pool, "s").await;
    let closed = linked(&pool, "x").await;
    row(&pool, user, checking, 2900, "starting", None).await;
    row(&pool, user, checking, 10_000, "normal", None).await;
    row(&pool, user, checking, -1000, "transfer", Some(savings)).await;
    let parent = row(&pool, user, checking, -2000, "normal", None).await;
    sqlx::query(
        "insert into transaction_splits (user_id, transaction_id, amount_cents,
           transfer_account_id) values ($1, $2, -2000, $3)",
    )
    .bind(user)
    .bind(parent)
    .bind(savings)
    .execute(&pool)
    .await
    .unwrap();
    row(&pool, user, closed, -500, "normal", None).await;
    // An account that no export holds.
    let manual: Uuid = sqlx::query_scalar(
        "insert into accounts (user_id, name) values ($1, 'Manual') returning id",
    )
    .bind(user)
    .fetch_one(&pool)
    .await
    .unwrap();
    row(&pool, user, manual, 100, "normal", None).await;

    let delta: [Acc; 4] = [
        ("c", "Checking", 100_000, false, false),
        ("s", "Savings", 30_000, false, false),
        ("x", "Closed", 0, true, false),
        ("g", "Gone", 7000, false, true),
    ];
    let report = sync(&pool, user, SyncMode::Delta, &delta).await;
    let expected = [
        diff(checking, "Checking", 9900, 10_000),
        diff(closed, "Closed", -500, 0),
    ];
    assert_eq!(report.balance_differences, expected);
    let fake = FakeYnab::start(200, "").await;
    let stored = status(&pool, &cfg(&fake), user).await.unwrap();
    let stored = stored.last_run.unwrap().report.unwrap();
    assert_eq!(stored.balance_differences, expected);

    row(&pool, user, checking, 100, "normal", None).await;
    let report = sync(&pool, user, SyncMode::Delta, &delta[..2]).await;
    assert_eq!(report.balance_differences, []);
    guard.drop_db(pool).await;
}
