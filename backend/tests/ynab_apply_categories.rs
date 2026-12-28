//! Category apply (R-069, R-070, R-071, R-073, R-159, R-164).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;

use altitude_backend::config::YnabConfig;
use altitude_backend::ynab::apply::link_get;
use altitude_backend::ynab::apply_categories::{apply, CategoryStats};
use altitude_backend::ynab::map_categories::{CategoryChanges, GroupRecord};
use altitude_backend::ynab::model::LinkKind;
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

async fn run(pool: &PgPool, user: Uuid, changes: &CategoryChanges) -> CategoryStats {
    let mut conn = pool.acquire().await.unwrap();
    apply(&mut conn, user, changes).await.unwrap()
}

/// A group record; `sort_hint` is `Some` in replace mode and `None` in delta mode.
fn group(id: &str, name: &str, archived: bool, sort_hint: Option<i32>) -> GroupRecord {
    GroupRecord {
        ynab_id: id.into(),
        name: name.into(),
        archived,
        sort_hint,
    }
}

/// Applies group records only and returns `(groups_upserted, groups_archived)`.
async fn upsert(pool: &PgPool, user: Uuid, groups: &[GroupRecord]) -> (u32, u32) {
    let changes = CategoryChanges {
        groups: groups.to_vec(),
        ..Default::default()
    };
    let stats = run(pool, user, &changes).await;
    (stats.groups_upserted, stats.groups_archived)
}

/// The user's groups as `name sort_order archived` (`t` or `f`), by name and order.
async fn groups(pool: &PgPool, user: Uuid) -> Vec<String> {
    let sql = "select format('%s %s %s', name, sort_order, archived) from category_groups \
               where user_id = $1 order by name, sort_order";
    let query = sqlx::query_scalar(sql).bind(user);
    query.fetch_all(pool).await.unwrap()
}

/// The id of the group linked to a YNAB category group id.
async fn linked(pool: &PgPool, user: Uuid, ynab_id: &str) -> Uuid {
    let mut conn = pool.acquire().await.unwrap();
    let id = link_get(&mut conn, user, LinkKind::CategoryGroup, ynab_id).await;
    id.unwrap().unwrap()
}

// R-069, D-18: replace rows take the sort hint, also with a gap. A delta row gets the maximum
// before the run + 1 + its index in the full list; an updated row keeps its value. The maximum
// is that of the user's groups, not of envelopes or of another user.
#[tokio::test]
async fn new_groups_get_sort_order_and_updated_groups_keep_it() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    upsert(&pool, other, &[group("x", "x", false, Some(50))]).await;
    sqlx::query("insert into envelopes (user_id, name, sort_order) values ($1, 'E', 100)")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    let [a, b, c, d, e] = ["a", "b", "c", "d", "e"].map(|id| group(id, id, false, None));
    let first = [
        group("a", "a", false, Some(0)),
        group("b", "b", false, Some(1)),
    ];
    upsert(&pool, user, &first).await;
    assert_eq!(groups(&pool, user).await, ["a 0 f", "b 1 f"]);

    let all = ["a 0 f", "b 1 f", "c 2 f", "d 3 f", "e 5 f"];
    upsert(&pool, user, &[c.clone(), d]).await;
    upsert(&pool, user, std::slice::from_ref(&a)).await;
    assert_eq!(groups(&pool, user).await, all[..4]);

    upsert(&pool, user, &[a, e]).await;
    assert_eq!(groups(&pool, user).await, all);

    let fresh = new_user(&pool, "c@example.com").await;
    upsert(&pool, fresh, &[b, c]).await;
    assert_eq!(groups(&pool, fresh).await, ["b 0 f", "c 1 f"]);
    guard.drop_db(pool).await;
}

// R-070, D-16, D-19, ST-25: a record inserts a row and a link, then updates that row through the
// link. Another user's link with the same YNAB id is not used. A linked row deleted in Altitude
// is created again.
#[tokio::test]
async fn group_records_insert_and_update_rows_through_links() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    upsert(&pool, other, &[group("g1", "Theirs", false, Some(0))]).await;

    let stats = upsert(&pool, user, &[group("g1", "Bills", false, Some(0))]).await;
    assert_eq!(stats, (1, 0));
    let id = linked(&pool, user, "g1").await;

    let stats = upsert(&pool, user, &[group("g1", "", false, None)]).await;
    assert_eq!(stats, (1, 0));
    assert_eq!(groups(&pool, user).await, [" 0 f"]);
    assert_eq!(linked(&pool, user, "g1").await, id);
    assert_eq!(groups(&pool, other).await, ["Theirs 0 f"]);

    sqlx::query("delete from category_groups where id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let stats = upsert(&pool, user, &[group("g1", "Again", false, None)]).await;
    assert_eq!(stats, (1, 0));
    assert_eq!(groups(&pool, user).await, ["Again 0 f"]);
    assert_ne!(linked(&pool, user, "g1").await, id);
    guard.drop_db(pool).await;
}

// R-071, R-164, D-46, A19: an archived record sets `archived` and keeps the row and its
// envelopes. Each applied archived record counts, new or updated.
#[tokio::test]
async fn archived_groups_keep_their_rows_and_are_counted() {
    let (pool, guard, user) = setup().await;
    let first = [
        group("g1", "a", false, Some(0)),
        group("g2", "b", true, Some(1)),
        group("g3", "c", false, Some(2)),
    ];
    assert_eq!(upsert(&pool, user, &first).await, (3, 1));
    let id = linked(&pool, user, "g1").await;
    let envelope: Uuid = sqlx::query_scalar(
        "insert into envelopes (user_id, name, group_id) values ($1, 'E', $2) returning id",
    )
    .bind(user)
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();

    // One updated to archived, one new archived, one updated and not archived.
    let second = [
        group("g1", "a", true, None),
        group("g4", "d", true, None),
        group("g3", "c", false, None),
    ];
    assert_eq!(upsert(&pool, user, &second).await, (3, 2));
    let all = ["a 0 t", "b 1 t", "c 2 f", "d 4 t"];
    assert_eq!(groups(&pool, user).await, all);
    assert_eq!(linked(&pool, user, "g1").await, id);
    let kept: Option<Uuid> = sqlx::query_scalar("select group_id from envelopes where id = $1")
        .bind(envelope)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept, Some(id));

    let stats = upsert(&pool, user, &[group("g2", "b", false, None)]).await;
    assert_eq!(stats, (1, 0));
    assert_eq!(groups(&pool, user).await[1], "b 1 f");
    guard.drop_db(pool).await;
}

// R-073, D-19: a group without a link stays, also when a record has its name. An empty change
// set writes nothing. ST-28, R-042: the skipped internal entries of the mapping are counted.
#[tokio::test]
async fn groups_without_a_link_are_not_changed() {
    let (pool, guard, user) = setup().await;
    sqlx::query("insert into category_groups (user_id, name, sort_order) values ($1, 'Bills', 7)")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let changes = CategoryChanges {
        skipped_internal: 3,
        ..Default::default()
    };
    let stats = run(&pool, user, &changes).await;
    assert_eq!((stats.groups_upserted, stats.skipped_internal), (0, 3));
    assert_eq!(groups(&pool, user).await, ["Bills 7 f"]);

    upsert(&pool, user, &[group("g1", "Bills", true, None)]).await;
    assert_eq!(groups(&pool, user).await, ["Bills 7 f", "Bills 8 t"]);
    guard.drop_db(pool).await;
}

// R-159, D-47: a stored report without the category counters is read with each at 0.
#[tokio::test]
async fn stored_report_without_category_counters_reads_as_zero() {
    let (pool, guard, user) = setup().await;
    let report = r#"{"mode":"delta","plan_id":"p","plan_name":"P","server_knowledge":5,
        "accounts":{"upserted":0,"archived":0,"unknown_types":[]},
        "categories":{},"months":{},"transactions":{},
        "rounded_amounts":0,"balance_differences":[]}"#;
    let sql = "insert into ynab_sync_state (user_id, last_started_at, last_finished_at, \
               last_status, last_report) values ($1, now(), now(), 'ok', $2::jsonb)";
    let query = sqlx::query(sql).bind(user).bind(report);
    query.execute(&pool).await.unwrap();
    let email = Some("a@example.com".into());
    let config = YnabConfig::from_values(Some("t".into()), email, None, None);
    let config = config.unwrap().unwrap();

    let run = status(&pool, &config, user).await.unwrap().last_run;
    let stats = run.unwrap().report.unwrap().stats.categories;
    assert_eq!((stats.groups_upserted, stats.groups_archived), (0, 0));
    assert_eq!(stats.skipped_internal, 0);
    guard.drop_db(pool).await;
}
