//! Account apply and the apply orchestrator (R-067, R-068, R-069).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;

use altitude_backend::ynab::apply::{apply, link_get};
use altitude_backend::ynab::apply_accounts;
use altitude_backend::ynab::map::ChangeSet;
use altitude_backend::ynab::map_accounts::{AccountChanges, AccountKind, AccountRecord};
use altitude_backend::ynab::model::LinkKind;
use sqlx::PgPool;
use uuid::Uuid;

async fn new_user(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("insert into users (email, password_hash) values ($1, 'x') returning id")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn record(id: &str, name: &str, hint: Option<i32>) -> AccountRecord {
    AccountRecord {
        ynab_id: id.to_string(),
        name: name.to_string(),
        kind: AccountKind::Savings,
        on_budget: false,
        archived: true,
        ynab_balance_cents: 0,
        sort_hint: hint,
    }
}

fn changes(records: Vec<AccountRecord>) -> AccountChanges {
    AccountChanges {
        records,
        ..Default::default()
    }
}

async fn run(pool: &PgPool, user: Uuid, c: &AccountChanges) -> apply_accounts::AccountStats {
    let mut conn = pool.acquire().await.unwrap();
    apply_accounts::apply(&mut conn, user, c).await.unwrap()
}

async fn linked(pool: &PgPool, user: Uuid, ynab_id: &str) -> Option<Uuid> {
    let mut conn = pool.acquire().await.unwrap();
    link_get(&mut conn, user, LinkKind::Account, ynab_id)
        .await
        .unwrap()
}

async fn row(pool: &PgPool, id: Uuid) -> (String, String, bool, bool, i32) {
    sqlx::query_as("select name, kind, on_budget, archived, sort_order from accounts where id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn count(pool: &PgPool, user: Uuid) -> i64 {
    sqlx::query_scalar("select count(*) from accounts where user_id = $1")
        .bind(user)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn sort_order(pool: &PgPool, user: Uuid, ynab_id: &str) -> i32 {
    let id = linked(pool, user, ynab_id).await.unwrap();
    row(pool, id).await.4
}

// R-067, A13, D-2, D-19: first apply inserts one account and one link with all fields.
#[tokio::test]
async fn first_apply_inserts_account_and_link() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let u = new_user(&pool, "a@example.com").await;
    let stats = run(&pool, u, &changes(vec![record("a1", "Bank", Some(0))])).await;
    assert_eq!((stats.upserted, stats.archived), (1, 1));
    assert_eq!(count(&pool, u).await, 1);
    let id = linked(&pool, u, "a1").await.unwrap();
    assert_eq!(
        row(&pool, id).await,
        ("Bank".to_string(), "savings".to_string(), false, true, 0)
    );
    guard.drop_db(pool).await;
}

// R-067: a second apply with a new name updates the same row; no second account.
#[tokio::test]
async fn second_apply_updates_the_linked_account() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let u = new_user(&pool, "a@example.com").await;
    run(&pool, u, &changes(vec![record("a1", "Bank", Some(0))])).await;
    let first = linked(&pool, u, "a1").await.unwrap();
    let mut second = record("a1", "Renamed", None);
    second.kind = AccountKind::Credit;
    second.on_budget = true;
    second.archived = false;
    let stats = run(&pool, u, &changes(vec![second])).await;
    assert_eq!((stats.upserted, stats.archived), (1, 0));
    assert_eq!(linked(&pool, u, "a1").await, Some(first));
    assert_eq!(count(&pool, u).await, 1);
    assert_eq!(
        row(&pool, first).await,
        ("Renamed".to_string(), "credit".to_string(), true, false, 0)
    );
    guard.drop_db(pool).await;
}

// R-068, D-19: the linked row is gone; a new row is inserted and the link points to it.
#[tokio::test]
async fn apply_after_linked_row_was_deleted_inserts_new_row_and_relinks() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let u = new_user(&pool, "a@example.com").await;
    run(&pool, u, &changes(vec![record("a1", "Bank", Some(0))])).await;
    let old = linked(&pool, u, "a1").await.unwrap();
    sqlx::query("delete from accounts where id = $1")
        .bind(old)
        .execute(&pool)
        .await
        .unwrap();
    run(&pool, u, &changes(vec![record("a1", "Bank", None)])).await;
    let new = linked(&pool, u, "a1").await.unwrap();
    assert_ne!(new, old);
    assert_eq!(count(&pool, u).await, 1);
    assert_eq!(row(&pool, new).await.0, "Bank");
    guard.drop_db(pool).await;
}

// R-069, D-18: replace uses the hint; delta appends after the maximum; an update keeps its order.
#[tokio::test]
async fn sort_order_follows_hint_then_maximum_plus_one_and_update_keeps_it() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let u = new_user(&pool, "a@example.com").await;
    let replace = changes(vec![record("a", "A", Some(0)), record("b", "B", Some(1))]);
    run(&pool, u, &replace).await;
    assert_eq!(sort_order(&pool, u, "a").await, 0);
    assert_eq!(sort_order(&pool, u, "b").await, 1);
    let delta = changes(vec![record("c", "C", None), record("d", "D", None)]);
    run(&pool, u, &delta).await;
    assert_eq!(sort_order(&pool, u, "c").await, 2);
    assert_eq!(sort_order(&pool, u, "d").await, 3);
    let delta = changes(vec![record("a", "A2", None), record("e", "E", None)]);
    run(&pool, u, &delta).await;
    assert_eq!(sort_order(&pool, u, "a").await, 0);
    assert_eq!(sort_order(&pool, u, "e").await, 5);
    run(&pool, u, &changes(vec![record("f", "F", None)])).await;
    assert_eq!(sort_order(&pool, u, "f").await, 6);
    guard.drop_db(pool).await;
}

// R-067, ST-25: another user's link with the same YNAB id is neither read nor changed.
#[tokio::test]
async fn apply_ignores_another_users_link_with_the_same_ynab_id() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let a = new_user(&pool, "a@example.com").await;
    let b = new_user(&pool, "b@example.com").await;
    run(&pool, a, &changes(vec![record("a1", "Mine", Some(0))])).await;
    run(&pool, b, &changes(vec![record("a1", "Theirs", None)])).await;
    let (ia, ib) = (
        linked(&pool, a, "a1").await.unwrap(),
        linked(&pool, b, "a1").await.unwrap(),
    );
    assert_ne!(ia, ib);
    assert_eq!(row(&pool, ia).await.0, "Mine");
    assert_eq!(row(&pool, ib).await.0, "Theirs");
    // R-069: the maximum is that of user b, who had no account.
    assert_eq!(sort_order(&pool, b, "a1").await, 0);
    guard.drop_db(pool).await;
}

// R-067: the orchestrator applies the accounts area and returns its stats; the empty
// category, month and transaction areas write no account.
#[tokio::test]
async fn orchestrator_applies_accounts_and_reports_stats() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let u = new_user(&pool, "a@example.com").await;
    let cs = ChangeSet {
        plan_id: "p".to_string(),
        plan_name: "Plan".to_string(),
        server_knowledge: 1,
        accounts: AccountChanges {
            records: vec![record("a1", "Bank", Some(0)), record("a2", "Cash", Some(1))],
            unknown_types: vec!["weird".to_string()],
            rounded: 0,
        },
        categories: Default::default(),
        months: Default::default(),
        transactions: Default::default(),
    };
    let mut conn = pool.acquire().await.unwrap();
    let stats = apply(&mut conn, u, &cs).await.unwrap();
    drop(conn);
    assert_eq!(stats.accounts.upserted, 2);
    assert_eq!(stats.accounts.archived, 2);
    assert_eq!(stats.accounts.unknown_types, vec!["weird".to_string()]);
    assert_eq!(count(&pool, u).await, 2);
    assert!(linked(&pool, u, "a1").await.is_some());
    assert!(linked(&pool, u, "a2").await.is_some());
    guard.drop_db(pool).await;
}
