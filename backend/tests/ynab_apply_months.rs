//! Month apply (R-072, R-073, R-159).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;

use altitude_backend::config::YnabConfig;
use altitude_backend::ynab::apply::link_set;
use altitude_backend::ynab::apply_months::apply;
use altitude_backend::ynab::map_months::{AllocationDelete, AllocationRecord, MonthChanges};
use altitude_backend::ynab::model::{LinkKind, Month};
use altitude_backend::ynab::sync::status;
use serde_json::{json, Value};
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

/// An envelope without a YNAB link.
async fn envelope(pool: &PgPool, user: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar("insert into envelopes (user_id, name) values ($1, $2) returning id")
        .bind(user)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// An envelope with a YNAB link of `kind`.
async fn linked(pool: &PgPool, user: Uuid, kind: LinkKind, ynab_id: &str, name: &str) -> Uuid {
    let id = envelope(pool, user, name).await;
    let mut conn = pool.acquire().await.unwrap();
    link_set(&mut conn, user, kind, ynab_id, id, None)
        .await
        .unwrap();
    id
}

async fn allocate(pool: &PgPool, user: Uuid, month: &str, envelope: Uuid, cents: i64) {
    sqlx::query(
        "insert into allocations (user_id, month, envelope_id, amount_cents) \
         values ($1, $2, $3, $4)",
    )
    .bind(user)
    .bind(month)
    .bind(envelope)
    .bind(cents)
    .execute(pool)
    .await
    .unwrap();
}

/// The user's allocations as `(month, envelope name, cents)`.
async fn allocations(pool: &PgPool, user: Uuid) -> Vec<(String, String, i64)> {
    sqlx::query_as(
        "select a.month, e.name, a.amount_cents from allocations a \
         join envelopes e on e.id = a.envelope_id and e.user_id = a.user_id \
         where a.user_id = $1 order by a.month, e.name",
    )
    .bind(user)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn rows(expected: &[(&str, &str, i64)]) -> Vec<(String, String, i64)> {
    expected
        .iter()
        .map(|(month, name, cents)| (month.to_string(), name.to_string(), *cents))
        .collect()
}

fn month(text: &str) -> Month {
    Month::from_ynab(&format!("{text}-01")).unwrap()
}

/// A change set of upserts `(month, category id, cents)`.
fn upserts(records: &[(&str, &str, i64)]) -> MonthChanges {
    MonthChanges {
        upserts: records
            .iter()
            .map(|(m, id, cents)| AllocationRecord {
                month: month(m),
                category_ynab_id: id.to_string(),
                amount_cents: *cents,
            })
            .collect(),
        ..Default::default()
    }
}

/// A change set of delete records `(month, category id)`.
fn deletes(records: &[(&str, &str)]) -> MonthChanges {
    MonthChanges {
        deletes: records
            .iter()
            .map(|(m, id)| AllocationDelete {
                month: month(m),
                category_ynab_id: id.to_string(),
            })
            .collect(),
        ..Default::default()
    }
}

/// Applies the changes and returns the stats under their report keys.
async fn run(pool: &PgPool, user: Uuid, changes: &MonthChanges) -> Value {
    let mut conn = pool.acquire().await.unwrap();
    let stats = apply(&mut conn, user, changes).await.unwrap();
    serde_json::to_value(stats).unwrap()
}

fn counts(upserted: u32, deleted: u32, skipped: u32) -> Value {
    json!({"allocations_upserted": upserted, "allocations_deleted": deleted, "skipped": skipped})
}

// R-072, D-20, A17: an upsert writes `(user, month, envelope)` of the linked envelope, and a
// later one overwrites that row only. Negative and 0 cents are stored as given.
#[tokio::test]
async fn upserts_insert_and_update_allocations_of_linked_envelopes() {
    let (pool, guard, user) = setup().await;
    linked(&pool, user, LinkKind::Category, "c1", "Food").await;
    linked(&pool, user, LinkKind::Category, "c2", "Rent").await;

    assert_eq!(run(&pool, user, &upserts(&[])).await, counts(0, 0, 0));
    assert_eq!(allocations(&pool, user).await, rows(&[]));

    let first = upserts(&[
        ("2026-03", "c1", 25000),
        ("2026-03", "c2", -22),
        ("2026-04", "c1", 100),
    ]);
    assert_eq!(run(&pool, user, &first).await, counts(3, 0, 0));
    assert_eq!(
        allocations(&pool, user).await,
        rows(&[
            ("2026-03", "Food", 25000),
            ("2026-03", "Rent", -22),
            ("2026-04", "Food", 100),
        ])
    );

    let second = upserts(&[("2026-03", "c1", 0)]);
    assert_eq!(run(&pool, user, &second).await, counts(1, 0, 0));
    assert_eq!(
        allocations(&pool, user).await,
        rows(&[
            ("2026-03", "Food", 0),
            ("2026-03", "Rent", -22),
            ("2026-04", "Food", 100),
        ])
    );
    guard.drop_db(pool).await;
}

// R-072, ST-25: a record without an envelope link writes nothing and adds 1 to `skipped`, once
// per record. A link of another kind or of another user is no envelope link.
// R-073, D-19: the allocation of an envelope without a YNAB link stays in the same month.
#[tokio::test]
async fn records_without_an_envelope_link_are_skipped() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    linked(&pool, user, LinkKind::Category, "c1", "Food").await;
    linked(&pool, user, LinkKind::CategoryGroup, "g1", "Group id").await;
    let theirs = linked(&pool, other, LinkKind::Category, "c2", "Theirs").await;
    allocate(&pool, other, "2026-03", theirs, 700).await;
    let manual = envelope(&pool, user, "Manual").await;
    allocate(&pool, user, "2026-03", manual, 9900).await;

    let changes = upserts(&[
        ("2026-03", "c404", 1),
        ("2026-04", "c404", 2),
        ("2026-03", "g1", 3),
        ("2026-03", "c2", 4),
        ("2026-03", "c1", 25000),
    ]);
    assert_eq!(run(&pool, user, &changes).await, counts(1, 0, 4));
    assert_eq!(
        allocations(&pool, user).await,
        rows(&[("2026-03", "Food", 25000), ("2026-03", "Manual", 9900)])
    );
    assert_eq!(
        allocations(&pool, other).await,
        rows(&[("2026-03", "Theirs", 700)])
    );
    guard.drop_db(pool).await;
}

// R-159, D-47: a stored report without the month counters is read with each at 0.
#[tokio::test]
async fn stored_report_without_month_counters_reads_as_zero() {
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
    let months = serde_json::to_value(report.stats.months).unwrap();
    assert_eq!(months, counts(0, 0, 0));
    guard.drop_db(pool).await;
}

// R-072, D-20, A19: a delete record removes `(user, month, envelope)` of the linked envelope only.
// The same category id of another user keeps its row. Upserts of the same change set apply too.
#[tokio::test]
async fn delete_records_remove_only_the_named_allocation() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let food = linked(&pool, user, LinkKind::Category, "c1", "Food").await;
    let rent = linked(&pool, user, LinkKind::Category, "c2", "Rent").await;
    let theirs = linked(&pool, other, LinkKind::Category, "c1", "Theirs").await;
    allocate(&pool, user, "2026-03", food, 25000).await;
    allocate(&pool, user, "2026-04", food, 100).await;
    allocate(&pool, user, "2026-03", rent, 200).await;
    allocate(&pool, other, "2026-03", theirs, 700).await;

    let changes = MonthChanges {
        upserts: upserts(&[("2026-04", "c2", 300)]).upserts,
        ..deletes(&[("2026-03", "c1")])
    };
    assert_eq!(run(&pool, user, &changes).await, counts(1, 1, 0));
    assert_eq!(
        allocations(&pool, user).await,
        rows(&[
            ("2026-03", "Rent", 200),
            ("2026-04", "Food", 100),
            ("2026-04", "Rent", 300),
        ])
    );
    assert_eq!(
        allocations(&pool, other).await,
        rows(&[("2026-03", "Theirs", 700)])
    );
    guard.drop_db(pool).await;
}

// R-072, ST-25: a delete record without an envelope link removes nothing and adds 1 to `skipped`.
// R-073: the allocation of an envelope without a YNAB link stays.
#[tokio::test]
async fn delete_records_without_an_envelope_link_are_skipped() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    linked(&pool, user, LinkKind::CategoryGroup, "g1", "Group id").await;
    let theirs = linked(&pool, other, LinkKind::Category, "c2", "Theirs").await;
    allocate(&pool, other, "2026-03", theirs, 700).await;
    let manual = envelope(&pool, user, "Manual").await;
    allocate(&pool, user, "2026-03", manual, 9900).await;

    let changes = deletes(&[("2026-03", "c404"), ("2026-03", "g1"), ("2026-03", "c2")]);
    assert_eq!(run(&pool, user, &changes).await, counts(0, 0, 3));
    assert_eq!(
        allocations(&pool, user).await,
        rows(&[("2026-03", "Manual", 9900)])
    );
    assert_eq!(
        allocations(&pool, other).await,
        rows(&[("2026-03", "Theirs", 700)])
    );
    guard.drop_db(pool).await;
}

// R-072, D-20: a month delete removes that month's allocations of every YNAB-linked envelope.
// R-073, D-19: the manual envelope's 9900, other months and other users stay.
// `allocations_deleted` counts removed rows: 2 of 2026-03, 1 of 2026-05, none of 2026-06. A delete
// record of a linked envelope without an allocation (`c2` in 2026-04) counts 0 and is not skipped.
#[tokio::test]
async fn month_delete_removes_allocations_of_linked_envelopes_only() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let food = linked(&pool, user, LinkKind::Category, "c1", "Food").await;
    let rent = linked(&pool, user, LinkKind::Category, "c2", "Rent").await;
    let theirs = linked(&pool, other, LinkKind::Category, "c1", "Theirs").await;
    let manual = envelope(&pool, user, "Manual").await;
    for month in ["2026-03", "2026-04", "2026-05"] {
        allocate(&pool, user, month, food, 100).await;
    }
    allocate(&pool, user, "2026-03", rent, 200).await;
    allocate(&pool, user, "2026-03", manual, 9900).await;
    allocate(&pool, other, "2026-03", theirs, 700).await;

    let changes = MonthChanges {
        deleted_months: vec![month("2026-03"), month("2026-05"), month("2026-06")],
        ..deletes(&[("2026-04", "c2")])
    };
    assert_eq!(run(&pool, user, &changes).await, counts(0, 3, 0));
    // Nothing is left to remove.
    assert_eq!(run(&pool, user, &changes).await, counts(0, 0, 0));
    assert_eq!(
        allocations(&pool, user).await,
        rows(&[("2026-03", "Manual", 9900), ("2026-04", "Food", 100)])
    );
    assert_eq!(
        allocations(&pool, other).await,
        rows(&[("2026-03", "Theirs", 700)])
    );
    guard.drop_db(pool).await;
}
