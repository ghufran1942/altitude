//! Category apply (R-069, R-070, R-071, R-073, R-159, R-164).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;

use altitude_backend::config::YnabConfig;
use altitude_backend::ynab::apply::{link_get, link_set};
use altitude_backend::ynab::apply_categories::{apply, CategoryStats};
use altitude_backend::ynab::map_categories::{
    CategoryChanges, EnvelopeKind, EnvelopeRecord, GroupRecord,
};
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
    assert_eq!((stats.envelopes_upserted, stats.envelopes_archived), (0, 0));
    guard.drop_db(pool).await;
}

/// A normal envelope record without a group; `sort_hint` as in `group`.
fn envelope(id: &str, name: &str, sort_hint: Option<i32>) -> EnvelopeRecord {
    EnvelopeRecord {
        ynab_id: id.into(),
        name: name.into(),
        group_ynab_id: None,
        kind: EnvelopeKind::Normal,
        linked_account_ynab_id: None,
        archived: false,
        sort_hint,
    }
}

/// Applies envelope records only and returns `(envelopes_upserted, envelopes_archived)`.
async fn put(pool: &PgPool, user: Uuid, envelopes: &[EnvelopeRecord]) -> (u32, u32) {
    let changes = CategoryChanges {
        envelopes: envelopes.to_vec(),
        ..Default::default()
    };
    let stats = run(pool, user, &changes).await;
    (stats.envelopes_upserted, stats.envelopes_archived)
}

/// The user's envelopes as `name sort_order archived`, by name and order.
async fn envelopes(pool: &PgPool, user: Uuid) -> Vec<String> {
    let sql = "select format('%s %s %s', name, sort_order, archived) from envelopes \
               where user_id = $1 order by name, sort_order";
    let query = sqlx::query_scalar(sql).bind(user);
    query.fetch_all(pool).await.unwrap()
}

/// The id of the envelope linked to a YNAB category id.
async fn envelope_id(pool: &PgPool, user: Uuid, ynab_id: &str) -> Uuid {
    let mut conn = pool.acquire().await.unwrap();
    let id = link_get(&mut conn, user, LinkKind::Category, ynab_id).await;
    id.unwrap().unwrap()
}

/// `(name, group_id, kind, linked_account_id, icon, limit_cents)` of one envelope.
type Row = (
    String,
    Option<Uuid>,
    String,
    Option<Uuid>,
    Option<String>,
    Option<i64>,
);

async fn row(pool: &PgPool, id: Uuid) -> Row {
    let sql = "select name, group_id, kind, linked_account_id, icon, limit_cents \
               from envelopes where id = $1";
    let query = sqlx::query_as(sql).bind(id);
    query.fetch_one(pool).await.unwrap()
}

/// A new credit account linked to a YNAB account id.
async fn card(pool: &PgPool, user: Uuid, ynab_id: &str) -> Uuid {
    let sql = "insert into accounts (user_id, name, kind) values ($1, 'C', 'credit') returning id";
    let query = sqlx::query_scalar(sql).bind(user);
    let id: Uuid = query.fetch_one(pool).await.unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let link = link_set(&mut conn, user, LinkKind::Account, ynab_id, id, None);
    link.await.unwrap();
    id
}

// R-069, D-18: as for groups, with the list and the maximum of the envelopes. The maximum is
// that of all the user's envelopes, not of groups or of another user.
#[tokio::test]
async fn new_envelopes_get_sort_order_and_updated_envelopes_keep_it() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    put(&pool, other, &[envelope("x", "x", Some(50))]).await;

    let [a, b, c, d, e] = ["a", "b", "c", "d", "e"].map(|id| envelope(id, id, None));
    let changes = CategoryChanges {
        groups: vec![group("g1", "G", false, Some(100))],
        envelopes: vec![envelope("a", "a", Some(0)), envelope("b", "b", Some(1))],
        ..Default::default()
    };
    run(&pool, user, &changes).await;
    assert_eq!(envelopes(&pool, user).await, ["a 0 f", "b 1 f"]);
    let all = ["a 0 f", "b 1 f", "c 2 f", "d 3 f", "e 5 f"];
    put(&pool, user, &[c.clone(), d]).await;
    put(&pool, user, std::slice::from_ref(&a)).await;
    assert_eq!(envelopes(&pool, user).await, all[..4]);

    put(&pool, user, &[a, e]).await;
    assert_eq!(envelopes(&pool, user).await, all);
    let fresh = new_user(&pool, "c@example.com").await;
    put(&pool, fresh, &[b, c]).await;
    assert_eq!(envelopes(&pool, fresh).await, ["b 0 f", "c 1 f"]);
    guard.drop_db(pool).await;
}

// R-070, D-16, D-17, D-19, A94: group and card account are resolved through the user's links,
// null without a link. `icon` and `limit_cents` stay. A deleted envelope is created again.
#[tokio::test]
async fn envelope_records_resolve_links_and_keep_icon_and_limit() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    card(&pool, other, "a9").await;
    let theirs = CategoryChanges {
        groups: vec![group("g7", "Theirs", false, Some(0))],
        envelopes: vec![envelope("c1", "Theirs", Some(0))],
        ..Default::default()
    };
    run(&pool, other, &theirs).await;
    let mut pay = envelope("c1", "Visa", Some(0));
    pay.group_ynab_id = Some("g7".into());
    pay.kind = EnvelopeKind::Payment;
    pay.linked_account_ynab_id = Some("a9".into());
    assert_eq!(put(&pool, user, std::slice::from_ref(&pay)).await, (1, 0));
    let id = envelope_id(&pool, user, "c1").await;
    let expected: Row = ("Visa".into(), None, "payment".into(), None, None, None);
    assert_eq!(row(&pool, id).await, expected);

    // The group record of the same change set is applied first.
    let account = card(&pool, user, "a9").await;
    let sql = "update envelopes set icon = '🛒', limit_cents = 5000 where id = $1";
    sqlx::query(sql).bind(id).execute(&pool).await.unwrap();
    pay.name = String::new();
    pay.sort_hint = None;
    let changes = CategoryChanges {
        groups: vec![group("g7", "Cards", false, None)],
        envelopes: vec![pay.clone()],
        ..Default::default()
    };
    run(&pool, user, &changes).await;
    let (group_id, name) = (Some(linked(&pool, user, "g7").await), String::new());
    let (icon, limit) = (Some("🛒".to_string()), Some(5000));
    let expected: Row = (name, group_id, "payment".into(), Some(account), icon, limit);
    assert_eq!(row(&pool, id).await, expected);
    assert_eq!(envelope_id(&pool, user, "c1").await, id);
    // A group id and an account id without a link clear both references.
    pay.group_ynab_id = Some("g8".into());
    pay.linked_account_ynab_id = Some("a8".into());
    put(&pool, user, &[pay]).await;
    let cleared = row(&pool, id).await;
    assert_eq!((cleared.1, cleared.3, cleared.5), (None, None, Some(5000)));
    let mut normal = envelope("c1", "Food", None);
    normal.group_ynab_id = Some("g7".into());
    put(&pool, user, std::slice::from_ref(&normal)).await;
    let after = row(&pool, id).await;
    assert_eq!((after.1, after.3), (group_id, None));
    assert_eq!(after.2, "normal");
    let their_row = row(&pool, envelope_id(&pool, other, "c1").await).await;
    assert_eq!(their_row.0, "Theirs");

    let sql = "delete from envelopes where id = $1";
    sqlx::query(sql).bind(id).execute(&pool).await.unwrap();
    assert_eq!(put(&pool, user, &[normal]).await, (1, 0));
    assert_eq!(envelopes(&pool, user).await, ["Food 0 f"]);
    assert_ne!(envelope_id(&pool, user, "c1").await, id);
    guard.drop_db(pool).await;
}

// R-071, R-164, D-46: an archived record sets `archived` and keeps the row and its
// transactions. Each applied archived record counts, new or updated.
#[tokio::test]
async fn archived_envelopes_keep_their_rows_and_are_counted() {
    let (pool, guard, user) = setup().await;
    let [mut a, mut b, c] = ["a", "b", "c"].map(|id| envelope(id, id, None));
    b.archived = true;
    let first = [a.clone(), b.clone(), c.clone()];
    assert_eq!(put(&pool, user, &first).await, (3, 1));
    let id = envelope_id(&pool, user, "a").await;
    let account = card(&pool, user, "a9").await;
    let sql = "insert into transactions (user_id, account_id, date, amount_cents, envelope_id) \
               values ($1, $2, '2026-03-01', -100, $3) returning id";
    let query = sqlx::query_scalar(sql).bind(user).bind(account).bind(id);
    let transaction: Uuid = query.fetch_one(&pool).await.unwrap();

    // One updated to archived, one new archived, one updated and not archived.
    a.archived = true;
    let mut d = envelope("d", "d", None);
    d.archived = true;
    assert_eq!(put(&pool, user, &[a, d, c]).await, (3, 2));
    let all = ["a 0 t", "b 1 t", "c 2 f", "d 4 t"];
    assert_eq!(envelopes(&pool, user).await, all);
    assert_eq!(envelope_id(&pool, user, "a").await, id);
    let sql = "select envelope_id from transactions where id = $1";
    let query = sqlx::query_scalar(sql).bind(transaction);
    let kept: Option<Uuid> = query.fetch_one(&pool).await.unwrap();
    assert_eq!(kept, Some(id));
    b.archived = false;
    assert_eq!(put(&pool, user, &[b]).await, (1, 0));
    assert_eq!(envelopes(&pool, user).await[1], "b 1 f");
    guard.drop_db(pool).await;
}

// R-073, D-19: an envelope without a link stays, also when a record has its name. An empty
// change set writes nothing.
#[tokio::test]
async fn envelopes_without_a_link_are_not_changed() {
    let (pool, guard, user) = setup().await;
    let sql = "insert into envelopes (user_id, name, icon, limit_cents, sort_order) \
               values ($1, 'Food', 'i', 9900, 7) returning id";
    let query = sqlx::query_scalar(sql).bind(user);
    let manual: Uuid = query.fetch_one(&pool).await.unwrap();
    let before = row(&pool, manual).await;

    assert_eq!(put(&pool, user, &[]).await, (0, 0));
    assert_eq!(envelopes(&pool, user).await, ["Food 7 f"]);
    let mut record = envelope("c1", "Food", None);
    record.archived = true;
    put(&pool, user, &[record]).await;
    assert_eq!(envelopes(&pool, user).await, ["Food 7 f", "Food 8 t"]);
    assert_eq!(row(&pool, manual).await, before);
    assert_ne!(envelope_id(&pool, user, "c1").await, manual);
    guard.drop_db(pool).await;
}
