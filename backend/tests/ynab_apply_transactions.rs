//! Transaction and payee apply (R-073, R-074, R-075, R-076, R-077, R-080, R-150, R-159,
//! R-188, R-189, R-190, R-191, R-192), split upserts (R-078, R-193) and the parts without a link
//! (R-213, R-223), split deletes (R-079), the parts of a row of another kind (R-194) and the
//! count of split sums that differ (R-061), payee renames (R-080, R-188), a second apply (R-081)
//! and a failed run (R-085).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;
mod fake_ynab;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::apply::{link_set, load_known};
use altitude_backend::ynab::apply_transactions::{apply, TransactionStats};
use altitude_backend::ynab::map_transactions::{
    PairSide, PayeeRecord, SplitRecord, TransactionChanges, TransactionRecord, TxKind,
};
use altitude_backend::ynab::model::{LinkKind, SyncMode};
use altitude_backend::ynab::sync::{run_sync, status, SyncError};
use fake_ynab::FakeYnab;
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
    assert_eq!((stats.splits_upserted, stats.splits_skipped), (0, 0));
    guard.drop_db(pool).await;
}

async fn named(pool: &PgPool, user: Uuid, kind: LinkKind, ynab_id: &str) -> Uuid {
    let sql = match kind {
        LinkKind::Account => "insert into accounts (user_id, name) values ($1, 'A') returning id",
        _ => "insert into envelopes (user_id, name) values ($1, 'E') returning id",
    };
    let query = sqlx::query_scalar(sql).bind(user);
    let id: Uuid = query.fetch_one(pool).await.unwrap();
    let mut conn = pool.acquire().await.unwrap();
    link_set(&mut conn, user, kind, ynab_id, id, None)
        .await
        .unwrap();
    id
}

fn record(ynab_id: &str, account: &str) -> TransactionRecord {
    TransactionRecord {
        ynab_id: ynab_id.into(),
        other_ynab_id: None,
        account_ynab_id: account.into(),
        date: "2026-03-05".parse().unwrap(),
        amount_cents: -1250,
        payee: Some("Shop".into()),
        payee_ynab_id: Some("p1".into()),
        note: Some("n1".into()),
        category_ynab_id: None,
        transfer_account_ynab_id: None,
        kind: TxKind::Normal,
        cleared: true,
        only_side: None,
    }
}

async fn upsert(pool: &PgPool, user: Uuid, records: &[TransactionRecord]) -> (u32, u32) {
    let changes = TransactionChanges {
        upserts: records.to_vec(),
        ..Default::default()
    };
    let stats = run(pool, user, &changes).await;
    (stats.upserted, stats.skipped)
}

/// The row linked to a transaction id: its id, and its mapped columns with the link's payee id.
async fn linked(pool: &PgPool, user: Uuid, ynab_id: &str) -> (Uuid, Value) {
    sqlx::query_as(
        "select t.id, to_jsonb(t) - '{id,user_id,created_at}'::text[] \
           || jsonb_build_object('payee_ynab_id', l.payee_ynab_id) \
         from ynab_links l join transactions t on t.id = l.altitude_id and t.user_id = l.user_id \
         where l.user_id = $1 and l.kind = 'transaction' and l.ynab_id = $2",
    )
    .bind(user)
    .bind(ynab_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

// R-074, R-150, A15, D-19, D-33: records insert, then update, one row through the link. Account,
// transfer account and envelope come from links (none when unlinked), import_hash stays, and text
// comes back unchanged. A linked row deleted in Altitude is created again.
#[tokio::test]
async fn records_insert_and_update_rows_through_links() {
    let app = common::spawn().await;
    let session = app.signup("a@example.com", "password-123").await;
    let pool = &app.pool;
    let query = sqlx::query_scalar("select id from users");
    let user: Uuid = query.fetch_one(pool).await.unwrap();
    let a1 = named(pool, user, LinkKind::Account, "a1").await;
    let a2 = named(pool, user, LinkKind::Account, "a2").await;
    let food = named(pool, user, LinkKind::Category, "c1").await;
    let payee = "Café \"Ü\" \\ 💳";
    let note = format!("{payee}\n{}", "é".repeat(10_000));

    let first = TransactionRecord {
        category_ynab_id: Some("c1".into()),
        ..record("t1", "a1")
    };
    let moved = TransactionRecord {
        date: "2026-03-09".parse().unwrap(),
        amount_cents: 700,
        payee: None,
        payee_ynab_id: None,
        note: Some("".into()),
        category_ynab_id: Some("c-internal".into()),
        transfer_account_ynab_id: Some("a1".into()),
        kind: TxKind::Transfer,
        cleared: false,
        ..record("t1", "a2")
    };
    let last = TransactionRecord {
        payee: Some(payee.into()),
        note: Some(note.clone()),
        transfer_account_ynab_id: Some("zz".into()),
        kind: TxKind::Starting,
        ..first.clone()
    };
    let cases = [
        (
            first,
            json!({"account_id": a1, "date": "2026-03-05", "amount_cents": -1250,
            "payee": "Shop", "note": "n1", "envelope_id": food, "transfer_account_id": null,
            "kind": "normal", "cleared": true, "import_hash": null, "payee_ynab_id": "p1"}),
        ),
        (
            moved,
            json!({"account_id": a2, "date": "2026-03-09", "amount_cents": 700,
            "payee": null, "note": "", "envelope_id": null, "transfer_account_id": a1,
            "kind": "transfer", "cleared": false, "import_hash": "h1", "payee_ynab_id": null}),
        ),
        (
            last.clone(),
            json!({"account_id": a1, "date": "2026-03-05", "amount_cents": -1250,
            "payee": payee, "note": note, "envelope_id": food, "transfer_account_id": null,
            "kind": "starting", "cleared": true, "import_hash": "h1", "payee_ynab_id": "p1"}),
        ),
    ];

    let mut ids = Vec::new();
    for (change, expected) in cases {
        assert_eq!(upsert(pool, user, &[change]).await, (1, 0));
        let (id, row) = linked(pool, user, "t1").await;
        assert_eq!(row, expected);
        ids.push(id);
        let hash = sqlx::query("update transactions set import_hash = 'h1'");
        hash.execute(pool).await.unwrap();
    }
    assert_eq!(ids, vec![ids[0]; 3]);
    let token = common::token(&session);
    let (_, body) = app.get("/api/transactions?month=2026-03", &token).await;
    assert_eq!(body.as_array().map(Vec::len), Some(1));
    assert_eq!(body[0]["payee"], payee);
    assert_eq!(body[0]["note"], note.as_str());

    let delete = sqlx::query("delete from transactions");
    delete.execute(pool).await.unwrap();
    assert_eq!(upsert(pool, user, &[last]).await, (1, 0));
    assert_ne!(linked(pool, user, "t1").await.0, ids[0]);
    app.cleanup().await;
}

/// All columns of the parts, accounts, envelopes, allocations and the transactions that the
/// user has no link to.
async fn unlinked(pool: &PgPool, user: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "select t::text from transactions t where not exists \
           (select 1 from ynab_links l where l.user_id = $1 and l.altitude_id = t.id) \
         union all select s::text from transaction_splits s \
         union all select a::text from accounts a \
         union all select e::text from envelopes e \
         union all select l::text from allocations l order by 1",
    )
    .bind(user)
    .fetch_all(pool)
    .await
    .unwrap()
}

// R-073, R-075, D-19, D-20, D-33, ST-25: a record whose account has no link of this user is
// skipped and counted. Rows without a link of this user stay, also a manual row equal to a
// record, its parts, and the parts without a link of an updated row.
#[tokio::test]
async fn only_rows_linked_by_the_user_are_changed() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    named(&pool, user, LinkKind::Account, "a1").await;
    named(&pool, other, LinkKind::Account, "a1").await;
    named(&pool, other, LinkKind::Account, "a9").await;
    upsert(&pool, other, &[record("t4", "a1")]).await;
    upsert(&pool, user, &[record("t1", "a1"), record("t5", "a1")]).await;
    let skipped_row = linked(&pool, user, "t1").await;
    let updated = linked(&pool, user, "t5").await.0;
    // A manual account, envelope, allocation and transaction; 2 parts on it and 2 on `t5`.
    sqlx::query(
        "with a as (insert into accounts (user_id, name) values ($1, 'M') returning id), \
         e as (insert into envelopes (user_id, name) values ($1, 'M') returning id), \
         l as (insert into allocations (user_id, month, envelope_id, amount_cents) \
           select $1, '2026-03', id, 9900 from e), \
         t as (insert into transactions (user_id, account_id, date, amount_cents, payee, note) \
           select $1, id, '2026-03-05', -1250, 'Shop', 'n1' from a returning id) \
         insert into transaction_splits (user_id, transaction_id, amount_cents) \
           select $1, p.id, -625 from (select id from t union all select $2) p, \
           generate_series(1, 2)",
    )
    .bind(user)
    .bind(updated)
    .execute(&pool)
    .await
    .unwrap();
    let before = unlinked(&pool, user).await;

    let changes = [
        ("t1", "zz"),
        ("t2", "zz"),
        ("t3", "a9"),
        ("t4", "a1"),
        ("t5", "a1"),
    ];
    let changes = changes.map(|(id, account)| record(id, account));
    assert_eq!(upsert(&pool, user, &changes).await, (2, 3));

    assert_eq!(unlinked(&pool, user).await, before);
    assert_eq!(linked(&pool, user, "t1").await, skipped_row);
    assert_eq!(linked(&pool, user, "t5").await.0, updated);
    let counts: (i64, i64) = sqlx::query_as(
        "select (select count(*) from transactions where user_id = $1), \
           (select count(*) from ynab_links where user_id = $1 and kind = 'transaction')",
    )
    .bind(user)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (4, 3));
    guard.drop_db(pool).await;
}

// R-159, D-47: a stored report without `upserted` and `skipped` reads each as 0.
#[test]
fn absent_record_counters_read_as_zero() {
    let stats: TransactionStats = serde_json::from_str("{}").unwrap();
    assert_eq!((stats.upserted, stats.skipped), (0, 0));
    assert_eq!(stats.deleted, 0);
    assert_eq!((stats.splits_upserted, stats.splits_skipped), (0, 0));
    assert_eq!(stats.splits_deleted, 0);
    assert_eq!(stats.transfer_counterparts, 0);
}

// R-091, R-057, A173: the stats hold the count of the mapping, also when nothing else changes.
#[tokio::test]
async fn transfer_counterparts_of_the_change_set_are_in_the_stats() {
    let (pool, guard, user) = setup().await;
    let changes = TransactionChanges {
        transfer_counterparts: 2,
        ..Default::default()
    };
    assert_eq!(run(&pool, user, &changes).await.transfer_counterparts, 2);
    let none = TransactionChanges::default();
    assert_eq!(run(&pool, user, &none).await.transfer_counterparts, 0);
    guard.drop_db(pool).await;
}

/// A row of the user with a transaction link per id and one split part per entry of `parts`,
/// linked when the entry names an id. Returns the row id, then the part ids.
async fn linked_row(
    pool: &PgPool,
    user: Uuid,
    account: Uuid,
    ids: &[&str],
    parts: &[Option<&str>],
) -> Vec<Uuid> {
    let mut conn = pool.acquire().await.unwrap();
    let row: Uuid = sqlx::query_scalar(
        "insert into transactions (user_id, account_id, date, amount_cents) \
         values ($1, $2, '2026-03-05', -1250) returning id",
    )
    .bind(user)
    .bind(account)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    for id in ids {
        link_set(&mut conn, user, LinkKind::Transaction, id, row, None)
            .await
            .unwrap();
    }
    let mut made = vec![row];
    for ynab_id in parts {
        let part: Uuid = sqlx::query_scalar(
            "insert into transaction_splits (user_id, transaction_id, amount_cents) \
             values ($1, $2, -625) returning id",
        )
        .bind(user)
        .bind(row)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        if let Some(id) = ynab_id {
            link_set(&mut conn, user, LinkKind::Subtransaction, id, part, None)
                .await
                .unwrap();
        }
        made.push(part);
    }
    made
}

/// Every row of every user in the tables that a transaction delete could touch.
async fn everything(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "select 'transaction ' || t::text from transactions t \
         union all select 'part ' || s::text from transaction_splits s \
         union all select 'link ' || k::text from ynab_links k \
         union all select 'account ' || a::text from accounts a \
         union all select 'envelope ' || e::text from envelopes e \
         union all select 'allocation ' || l::text from allocations l \
         union all select 'payee ' || p::text from ynab_payees p order by 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

fn deletes(ids: &[&str]) -> TransactionChanges {
    TransactionChanges {
        deletes: ids.iter().map(|id| id.to_string()).collect(),
        ..Default::default()
    }
}

// R-077, R-190, R-073, D-54, A95, ST-25: a delete of a transaction id removes its row, every
// transaction link of the row, its parts and their links, and counts the rows that existed.
// Every other row stays: manual, linked, of another user, and links of other kinds.
#[tokio::test]
async fn deletes_remove_only_the_linked_row_its_parts_and_their_links() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let theirs = named(&pool, other, LinkKind::Account, "a1").await;
    // Links of another kind with the id of a deleted transaction.
    named(&pool, user, LinkKind::Account, "t1").await;
    named(&pool, user, LinkKind::Category, "b").await;
    let parts = [Some("s1"), Some("s2"), None];
    linked_row(&pool, other, theirs, &["a", "b"], &[]).await;
    linked_row(&pool, other, theirs, &["t1"], &parts).await;
    linked_row(&pool, user, account, &[], &[None]).await;
    linked_row(&pool, user, account, &["t5"], &[Some("s9"), None]).await;
    let pair = linked_row(&pool, user, account, &["a", "b"], &[]).await;
    let second = linked_row(&pool, user, account, &["c", "d"], &[]).await;
    let split = linked_row(&pool, user, account, &["t1"], &parts).await;
    let lost = linked_row(&pool, user, account, &["t7"], &[]).await;
    sqlx::query("delete from transactions where id = $1")
        .bind(lost[0])
        .execute(&pool)
        .await
        .unwrap();

    // The delete ids, the count, and the row and part ids whose lines must disappear.
    type Case<'a> = (&'a [&'a str], u32, Vec<Uuid>);
    let cases: [Case; 5] = [
        (&["t404", "s9"], 0, vec![]),
        (&["b"], 1, pair),
        (&["b", "a"], 0, vec![]),
        (&["c", "d", "t1"], 2, [second, split].concat()),
        (&["t7"], 0, lost),
    ];
    for (ids, count, gone) in cases {
        let mut expected = everything(&pool).await;
        expected.retain(|line| !gone.iter().any(|id| line.contains(&id.to_string())));
        let stats = run(&pool, user, &deletes(ids)).await;
        assert_eq!(stats.deleted, count, "deletes {ids:?}");
        assert_eq!(everything(&pool).await, expected, "deletes {ids:?}");
    }
    guard.drop_db(pool).await;
}

// R-188, D-54, A95: the deletes apply before the upserts, so a delete of one side of a pair
// leaves the row that the upsert of the other side writes in the same change set.
#[tokio::test]
async fn deletes_apply_before_upserts() {
    let (pool, guard, user) = setup().await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    linked_row(&pool, user, account, &["a", "b"], &[]).await;
    linked_row(&pool, user, account, &["u"], &[]).await;

    let live = TransactionRecord {
        other_ynab_id: Some("b".into()),
        amount_cents: -900,
        ..record("a", "a1")
    };
    let changes = TransactionChanges {
        upserts: vec![live, record("t1", "a1")],
        ..deletes(&["b", "u"])
    };
    let stats = run(&pool, user, &changes).await;
    assert_eq!((stats.upserted, stats.deleted), (2, 2));

    let a = linked(&pool, user, "a").await;
    let t1 = linked(&pool, user, "t1").await;
    assert_eq!(a.1["amount_cents"], -900);
    // R-188: both ids of the pair link to the row that the upsert wrote.
    assert_eq!(linked(&pool, user, "b").await, a);
    let mut rows: Vec<Uuid> = sqlx::query_scalar("select id from transactions order by id")
        .fetch_all(&pool)
        .await
        .unwrap();
    let mut expected = vec![a.0, t1.0];
    expected.sort();
    assert_eq!(rows, expected);
    // No transaction link names a deleted row.
    rows = sqlx::query_scalar(
        "select distinct altitude_id from ynab_links where kind = 'transaction' order by 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows, expected);
    guard.drop_db(pool).await;
}

/// The `(ynab_id, row id)` transaction links of the user, by YNAB id.
async fn links(pool: &PgPool, user: Uuid) -> Vec<(String, Uuid)> {
    sqlx::query_as(
        "select ynab_id, altitude_id from ynab_links \
         where user_id = $1 and kind = 'transaction' order by ynab_id",
    )
    .bind(user)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn row_ids(pool: &PgPool, user: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar("select id from transactions where user_id = $1 order by id")
        .bind(user)
        .fetch_all(pool)
        .await
        .unwrap()
}

fn transfer(ynab_id: &str, other: Option<&str>, account: &str) -> TransactionRecord {
    TransactionRecord {
        other_ynab_id: other.map(Into::into),
        kind: TxKind::Transfer,
        ..record(ynab_id, account)
    }
}

// R-076, R-077, D-54: both ids of a transfer link to one row, a record keyed by the other id
// updates that row, and a delete of either id removes the row and both links. A transfer without
// a counterpart id has 1 link.
#[tokio::test]
async fn transfer_ids_share_one_row() {
    let (pool, guard, user) = setup().await;
    named(&pool, user, LinkKind::Account, "a1").await;
    let a2 = named(&pool, user, LinkKind::Account, "a2").await;

    for deleted_id in ["a", "b"] {
        let first = transfer("a", Some("b"), "a1");
        assert_eq!(upsert(&pool, user, &[first]).await, (1, 0));
        let made = linked(&pool, user, "a").await;
        assert_eq!(linked(&pool, user, "b").await, made);
        assert_eq!(row_ids(&pool, user).await, vec![made.0]);

        let flipped = TransactionRecord {
            amount_cents: 1250,
            ..transfer("b", Some("a"), "a2")
        };
        assert_eq!(upsert(&pool, user, &[flipped]).await, (1, 0));
        let updated = linked(&pool, user, "b").await;
        assert_eq!(updated.0, made.0);
        assert_eq!(updated.1["amount_cents"], 1250);
        assert_eq!(updated.1["account_id"], json!(a2));
        assert_eq!(linked(&pool, user, "a").await, updated);
        assert_eq!(row_ids(&pool, user).await, vec![made.0]);

        let stats = run(&pool, user, &deletes(&[deleted_id])).await;
        assert_eq!(stats.deleted, 1, "delete {deleted_id}");
        assert_eq!(links(&pool, user).await, vec![], "delete {deleted_id}");
        assert!(row_ids(&pool, user).await.is_empty(), "delete {deleted_id}");
    }

    let alone = transfer("c", None, "a1");
    assert_eq!(upsert(&pool, user, &[alone]).await, (1, 0));
    let made = linked(&pool, user, "c").await.0;
    assert_eq!(links(&pool, user).await, vec![("c".to_string(), made)]);
    guard.drop_db(pool).await;
}

struct Relink {
    name: &'static str,
    /// The ids of each row before the run.
    before: &'static [&'static [&'static str]],
    /// Whether the last row of `before` is deleted in SQL, so that its links stay.
    gone: bool,
    changes: Vec<TransactionRecord>,
    /// The ids of each row after the run.
    after: &'static [&'static [&'static str]],
    /// Whether `a` must still link to the first row.
    keeps: bool,
    deleted: u32,
}

// R-076, R-189, R-190, R-075, D-54, A95: after an upsert only the record's own id and its other
// id link to the row. The own row of the other id is deleted and counted. A skipped record
// changes nothing, and another user's links with the same ids stay.
#[tokio::test]
async fn only_the_ids_of_a_record_link_to_its_row() {
    let (pool, guard, other) = setup().await;
    let theirs = named(&pool, other, LinkKind::Account, "a1").await;
    linked_row(&pool, other, theirs, &["a", "b", "c"], &[]).await;
    let other_links = links(&pool, other).await;

    let plain = |id, amount_cents| TransactionRecord {
        amount_cents,
        ..record(id, "a1")
    };
    let pair = |other_id, account| transfer("a", Some(other_id), account);
    let case = |name, before, changes, after, deleted| Relink {
        name,
        before,
        gone: false,
        changes,
        after,
        keeps: true,
        deleted,
    };
    const PAIR: &[&[&str]] = &[&["a", "b"]];
    const TWO: &[&[&str]] = &[&["a"], &["b"]];
    let cases = [
        case("plain a", PAIR, vec![plain("a", -1)], &[&["a"]], 0),
        Relink {
            keeps: false,
            ..case(
                "a then b",
                PAIR,
                vec![plain("a", -1), plain("b", -2)],
                TWO,
                0,
            )
        },
        Relink {
            keeps: false,
            ..case(
                "b then a",
                PAIR,
                vec![plain("b", -2), plain("a", -1)],
                TWO,
                0,
            )
        },
        case(
            "new other id",
            PAIR,
            vec![pair("c", "a1")],
            &[&["a", "c"]],
            0,
        ),
        // R-076: `a` has no link, so the record takes the row of its other id.
        case("only b", &[&["b"]], vec![pair("b", "a1")], PAIR, 0),
        case("two rows", TWO, vec![pair("b", "a1")], PAIR, 1),
        Relink {
            gone: true,
            ..case("other row gone", TWO, vec![pair("b", "a1")], PAIR, 0)
        },
        case("skipped", TWO, vec![pair("b", "zz")], TWO, 0),
    ];

    for case in cases {
        let name = case.name;
        let user = new_user(&pool, &format!("{name}@example.com")).await;
        let account = named(&pool, user, LinkKind::Account, "a1").await;
        let mut seeded = Vec::new();
        for ids in case.before {
            seeded.push(linked_row(&pool, user, account, ids, &[]).await[0]);
        }
        if case.gone {
            sqlx::query("delete from transactions where id = $1")
                .bind(seeded[seeded.len() - 1])
                .execute(&pool)
                .await
                .unwrap();
        }
        let changes = TransactionChanges {
            upserts: case.changes.clone(),
            ..Default::default()
        };
        assert_eq!(
            run(&pool, user, &changes).await.deleted,
            case.deleted,
            "{name}"
        );

        let found = links(&pool, user).await;
        let row_of = |id: &str| found.iter().find(|link| link.0 == id).map(|link| link.1);
        let mut expected = Vec::new();
        let mut rows = Vec::new();
        for ids in case.after {
            let row = row_of(ids[0]).unwrap_or_else(|| panic!("{name}: no link {}", ids[0]));
            expected.extend(ids.iter().map(|id| (id.to_string(), row)));
            rows.push(row);
        }
        expected.sort();
        assert_eq!(found, expected, "{name}");
        rows.sort();
        assert_eq!(row_ids(&pool, user).await, rows, "{name}");
        if case.keeps {
            assert_eq!(row_of("a"), Some(seeded[0]), "{name}");
        }
        for record in case.changes.iter().filter(|r| r.account_ynab_id == "a1") {
            let row = linked(&pool, user, &record.ynab_id).await.1;
            assert_eq!(row["amount_cents"], record.amount_cents, "{name}");
        }
    }
    assert_eq!(links(&pool, other).await, other_links);
    guard.drop_db(pool).await;
}

const KEPT: Option<PairSide> = Some(PairSide::Kept);
const OTHER: Option<PairSide> = Some(PairSide::Other);

/// The record of the pair `a`/`b`, written from `from` to `to`.
fn side(from: &str, to: &str, only_side: Option<PairSide>) -> TransactionRecord {
    TransactionRecord {
        transfer_account_ynab_id: Some(to.into()),
        only_side,
        ..transfer("a", Some("b"), from)
    }
}

// R-191, D-57, A96, S3-D36, S3-D37: the lone side of a record is `account` when it is `Kept` and
// `transfer account` when it is `Other`. An existing row takes the category, also none, only when
// that side's account is on budget. A new row takes the record category. X is on budget, Y is a
// tracking account, and the existing row has the envelope of `c1`.
#[tokio::test]
async fn a_lone_side_changes_the_envelope_only_when_its_account_is_on_budget() {
    // Name, record from and to, only side, record category, existing row, envelope after.
    type Category = Option<&'static str>;
    type Case = (
        &'static str,
        [&'static str; 2],
        Option<PairSide>,
        Category,
        bool,
        Category,
    );
    const XY: [&str; 2] = ["x", "y"];
    const YX: [&str; 2] = ["y", "x"];
    let (c1, c2) = (Some("c1"), Some("c2"));
    #[rustfmt::skip]
    let cases: [Case; 11] = [
        ("only a", XY, KEPT, c2, true, c2),
        ("only a, none", XY, KEPT, None, true, None),
        ("only b", XY, OTHER, None, true, c1),
        ("only b, category", XY, OTHER, c2, true, c1),
        ("only b, new", XY, OTHER, None, false, None),
        ("only b, new, category", XY, OTHER, c2, false, c2),
        ("both sides, none", XY, None, None, true, None),
        ("swapped, only a", YX, KEPT, c2, true, c1),
        ("swapped, only a, new", YX, KEPT, c2, false, c2),
        ("swapped, only b", YX, OTHER, c2, true, c2),
        ("swapped, only b, none", YX, OTHER, None, true, None),
    ];
    let (pool, guard, _) = setup().await;

    for (name, [from, to], only_side, category, existing, after) in cases {
        let user = new_user(&pool, &format!("{name}@example.com")).await;
        named(&pool, user, LinkKind::Account, "x").await;
        let tracking = named(&pool, user, LinkKind::Account, "y").await;
        sqlx::query("update accounts set on_budget = false where id = $1")
            .bind(tracking)
            .execute(&pool)
            .await
            .unwrap();
        let e1 = named(&pool, user, LinkKind::Category, "c1").await;
        let e2 = named(&pool, user, LinkKind::Category, "c2").await;
        let envelope = |id: Category| id.map(|id| if id == "c1" { e1 } else { e2 });
        if existing {
            let seed = TransactionRecord {
                category_ynab_id: c1.map(Into::into),
                ..side(from, to, None)
            };
            assert_eq!(upsert(&pool, user, &[seed]).await, (1, 0), "{name}");
        }

        let change = TransactionRecord {
            category_ynab_id: category.map(Into::into),
            amount_cents: -900,
            ..side(from, to, only_side)
        };
        assert_eq!(upsert(&pool, user, &[change]).await, (1, 0), "{name}");

        let row = linked(&pool, user, "a").await.1;
        assert_eq!(row["envelope_id"], json!(envelope(after)), "{name}");
        assert_eq!(row["amount_cents"], -900, "{name}");
    }
    guard.drop_db(pool).await;
}

// R-192, D-57, A96, D-3: a record with `only_side` `Other` leaves `payee`, `note`, `cleared` and
// the payee id of the links of an existing row, and changes the date and amount. Other records
// change all of them. A new row, also one in place of a row deleted in Altitude, takes all
// values from the record.
#[tokio::test]
async fn the_other_side_alone_leaves_payee_note_and_cleared() {
    #[derive(Clone, Copy, PartialEq)]
    enum Row {
        Exists,
        Absent,
        Gone,
    }
    // Name, only side, the row before, whether the row keeps its old values.
    type Case = (&'static str, Option<PairSide>, Row, bool);
    let cases: [Case; 5] = [
        ("other", OTHER, Row::Exists, true),
        ("kept", KEPT, Row::Exists, false),
        ("both", None, Row::Exists, false),
        ("other, new", OTHER, Row::Absent, false),
        ("other, gone", OTHER, Row::Gone, false),
    ];
    let (pool, guard, _) = setup().await;

    for (name, only_side, before, keeps) in cases {
        let user = new_user(&pool, &format!("{name}@example.com")).await;
        named(&pool, user, LinkKind::Account, "x").await;
        named(&pool, user, LinkKind::Account, "y").await;
        if before != Row::Absent {
            let seed = TransactionRecord {
                payee: Some("Transfer : Y".into()),
                ..side("x", "y", None)
            };
            assert_eq!(upsert(&pool, user, &[seed]).await, (1, 0), "{name}");
        }
        if before == Row::Gone {
            sqlx::query("delete from transactions where user_id = $1")
                .bind(user)
                .execute(&pool)
                .await
                .unwrap();
        }

        let change = TransactionRecord {
            date: "2026-03-09".parse().unwrap(),
            amount_cents: -900,
            payee: Some("Other".into()),
            payee_ynab_id: Some("p2".into()),
            note: Some("n2".into()),
            cleared: false,
            ..side("x", "y", only_side)
        };
        assert_eq!(upsert(&pool, user, &[change]).await, (1, 0), "{name}");

        let (payee, note, cleared, payee_id) = if keeps {
            ("Transfer : Y", "n1", true, "p1")
        } else {
            ("Other", "n2", false, "p2")
        };
        for id in ["a", "b"] {
            let row = linked(&pool, user, id).await.1;
            let got = json!([
                row["date"],
                row["amount_cents"],
                row["payee"],
                row["note"],
                row["cleared"],
                row["payee_ynab_id"],
            ]);
            let expected = json!(["2026-03-09", -900, payee, note, cleared, payee_id]);
            assert_eq!(got, expected, "{name}, link {id}");
        }
    }
    guard.drop_db(pool).await;
}

fn split(ynab_id: &str, parent: &str) -> SplitRecord {
    SplitRecord {
        ynab_id: ynab_id.into(),
        parent_ynab_id: parent.into(),
        amount_cents: -625,
        category_ynab_id: None,
        transfer_account_ynab_id: None,
        payee: None,
        payee_ynab_id: None,
        note: None,
        sort_hint: None,
    }
}

/// Applies the records and parts in one run; returns `(splits_upserted, splits_skipped)`.
async fn apply_parts(
    pool: &PgPool,
    user: Uuid,
    upserts: &[TransactionRecord],
    splits: &[SplitRecord],
) -> (u32, u32) {
    let changes = TransactionChanges {
        upserts: upserts.to_vec(),
        splits: splits.to_vec(),
        ..Default::default()
    };
    let stats = run(pool, user, &changes).await;
    assert_eq!(stats.upserted as usize, upserts.len());
    (stats.splits_upserted, stats.splits_skipped)
}

/// The part linked to a subtransaction id: its id, and its columns with the link's payee id.
async fn part(pool: &PgPool, user: Uuid, ynab_id: &str) -> (Uuid, Value) {
    sqlx::query_as(
        "select s.id, to_jsonb(s) - '{id,user_id,created_at}'::text[] \
           || jsonb_build_object('payee_ynab_id', l.payee_ynab_id) \
         from ynab_links l \
           join transaction_splits s on s.id = l.altitude_id and s.user_id = l.user_id \
         where l.user_id = $1 and l.kind = 'subtransaction' and l.ynab_id = $2",
    )
    .bind(user)
    .bind(ynab_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

// R-078, D-19, D-33: a split record writes every field of a part under the row linked to its
// parent, then updates that part through its own link. An unlinked category or transfer account
// gives none. The link holds the payee id.
#[tokio::test]
async fn split_records_insert_and_update_parts_through_links() {
    let (pool, guard, user) = setup().await;
    named(&pool, user, LinkKind::Account, "a1").await;
    let a2 = named(&pool, user, LinkKind::Account, "a2").await;
    let food = named(&pool, user, LinkKind::Category, "c1").await;
    let full = SplitRecord {
        category_ynab_id: Some("c1".into()),
        transfer_account_ynab_id: Some("a2".into()),
        payee: Some("Café".into()),
        payee_ynab_id: Some("p9".into()),
        note: Some("".into()),
        ..split("s1", "t1")
    };
    let counts = apply_parts(&pool, user, &[record("t1", "a1")], &[full]).await;
    assert_eq!(counts, (1, 0));
    let parent = linked(&pool, user, "t1").await.0;
    let made = part(&pool, user, "s1").await;
    let expected = json!({"transaction_id": parent, "amount_cents": -625, "envelope_id": food,
        "transfer_account_id": a2, "payee": "Café", "note": "", "sort_order": 0,
        "payee_ynab_id": "p9"});
    assert_eq!(made.1, expected);

    let bare = SplitRecord {
        amount_cents: 300,
        category_ynab_id: Some("zz".into()),
        transfer_account_ynab_id: Some("zz".into()),
        ..split("s1", "t1")
    };
    assert_eq!(apply_parts(&pool, user, &[], &[bare]).await, (1, 0));
    let expected = json!({"transaction_id": parent, "amount_cents": 300, "envelope_id": null,
        "transfer_account_id": null, "payee": null, "note": null, "sort_order": 0,
        "payee_ynab_id": null});
    assert_eq!(part(&pool, user, "s1").await, (made.0, expected));
    guard.drop_db(pool).await;
}

// R-078, D-56, A98: a new part gets the highest `sort_order` of its parent's parts (-1 with none)
// + 1 in export order, an existing part keeps its own, and `sort_hint` is not read. A part
// deleted in SQL is made again. Another user's parts with the same ids stay (ST-25).
#[tokio::test]
async fn parts_keep_their_order_and_new_parts_go_last() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    named(&pool, other, LinkKind::Account, "a1").await;
    named(&pool, user, LinkKind::Account, "a1").await;
    let parents = [record("t1", "a1"), record("t2", "a1")];
    apply_parts(&pool, other, &parents[..1], &[split("s1", "t1")]).await;
    let theirs = part(&pool, other, "s1").await;
    let hinted = |id, parent, hint| SplitRecord {
        sort_hint: Some(hint),
        ..split(id, parent)
    };
    let order = |id| {
        let pool = &pool;
        async move { part(pool, user, id).await.1["sort_order"].clone() }
    };

    let first = [
        hinted("s1", "t1", 9),
        hinted("u1", "t2", 9),
        hinted("s2", "t1", 3),
    ];
    assert_eq!(apply_parts(&pool, user, &parents, &first).await, (3, 0));
    assert_eq!(
        (order("s1").await, order("s2").await, order("u1").await),
        (json!(0), json!(1), json!(0))
    );

    let changed = SplitRecord {
        amount_cents: -100,
        ..hinted("s2", "t1", 0)
    };
    let counts = apply_parts(&pool, user, &[], &[changed]).await;
    assert_eq!(counts, (1, 0));
    assert_eq!(order("s2").await, 1);
    assert_eq!(part(&pool, user, "s2").await.1["amount_cents"], -100);

    let more = [hinted("s2", "t1", 0), hinted("s3", "t1", 0)];
    assert_eq!(apply_parts(&pool, user, &[], &more).await, (2, 0));
    assert_eq!((order("s2").await, order("s3").await), (json!(1), json!(2)));

    let lost = part(&pool, user, "s1").await.0;
    sqlx::query("delete from transaction_splits where id = $1")
        .bind(lost)
        .execute(&pool)
        .await
        .unwrap();
    let again = [split("s1", "t1")];
    assert_eq!(apply_parts(&pool, user, &[], &again).await, (1, 0));
    assert_ne!(part(&pool, user, "s1").await.0, lost);
    assert_eq!(order("s1").await, 3);
    assert_eq!(part(&pool, other, "s1").await, theirs);
    guard.drop_db(pool).await;
}

// R-193, R-073, D-33, D-58, A99, ST-28: a part whose parent has no link of this user, no row, or
// a row of kind `transfer` or `starting` is skipped and counted. Nothing changes, also not a
// manual transaction with parts. A good part of the same run is stored.
#[tokio::test]
async fn parts_without_a_normal_parent_are_skipped_and_counted() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let theirs = named(&pool, other, LinkKind::Account, "a1").await;
    linked_row(&pool, other, theirs, &["t404"], &[]).await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    linked_row(&pool, user, account, &[], &[None, None]).await;
    let gone = linked_row(&pool, user, account, &["g"], &[]).await;
    sqlx::query("delete from transactions where id = $1")
        .bind(gone[0])
        .execute(&pool)
        .await
        .unwrap();
    let pair = transfer("a", Some("b"), "a1");
    let starting = TransactionRecord {
        kind: TxKind::Starting,
        ..record("r", "a1")
    };
    let rows = [pair, starting, record("n", "a1")];
    upsert(&pool, user, &rows).await;

    let before = everything(&pool).await;
    // Parent id, and the number of its parts in the change set.
    for (parent, count) in [("t404", 1), ("g", 1), ("a", 2), ("r", 1), ("b", 1)] {
        let parts: Vec<SplitRecord> = (0..count)
            .map(|n| split(&format!("s{n}"), parent))
            .collect();
        let counts = apply_parts(&pool, user, &[], &parts).await;
        assert_eq!(counts, (0, count), "parent {parent}");
        assert_eq!(everything(&pool).await, before, "parent {parent}");
    }
    // The transfer record and its 2 parts in one change set: the row stays with its amount.
    let parts = [split("s1", "a"), split("s2", "a")];
    assert_eq!(apply_parts(&pool, user, &rows[..1], &parts).await, (0, 2));
    assert_eq!(everything(&pool).await, before);

    let mixed = [split("s1", "t404"), split("s2", "n")];
    assert_eq!(apply_parts(&pool, user, &[], &mixed).await, (1, 1));
    let parent = linked(&pool, user, "n").await.0;
    assert_eq!(
        part(&pool, user, "s2").await.1["transaction_id"],
        json!(parent)
    );
    guard.drop_db(pool).await;
}

/// The ids of the parts of a row, by `sort_order`.
async fn part_ids(pool: &PgPool, row: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar(
        "select id from transaction_splits where transaction_id = $1 order by sort_order, id",
    )
    .bind(row)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn delete_by_id(pool: &PgPool, table: &str, id: Uuid) {
    let sql = format!("delete from {table} where id = $1");
    sqlx::query(&sql).bind(id).execute(pool).await.unwrap();
}

/// Applies a change set; returns `(splits_deleted, splits_upserted, splits_skipped)`.
async fn part_counts(pool: &PgPool, user: Uuid, changes: &TransactionChanges) -> (u32, u32, u32) {
    let s = run(pool, user, changes).await;
    (s.splits_deleted, s.splits_upserted, s.splits_skipped)
}

// R-213, R-073, D-64, A118, A153, ST-25: parts for a row replace its parts without a link, which
// are deleted before the upserts and counted. The same change set again deletes nothing. Parts
// without a link of other rows and of another user stay.
#[tokio::test]
async fn parts_of_a_run_replace_the_parts_without_a_link() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let theirs = named(&pool, other, LinkKind::Account, "a1").await;
    let parts = [Some("s1"), Some("s2"), None, None];
    let made = linked_row(&pool, user, account, &["t1"], &parts).await;
    delete_by_id(&pool, "transaction_splits", made[1]).await;
    delete_by_id(&pool, "transaction_splits", made[2]).await;
    let kept = [
        linked_row(&pool, user, account, &["t2"], &[None]).await,
        linked_row(&pool, user, account, &[], &[None]).await,
        linked_row(&pool, other, theirs, &["t1"], &[None, None]).await,
    ];

    let amount = |id, amount_cents| SplitRecord {
        amount_cents,
        ..split(id, "t1")
    };
    let changes = TransactionChanges {
        upserts: vec![record("t1", "a1")],
        splits: vec![amount("s1", -700), amount("s2", -550)],
        ..Default::default()
    };
    assert_eq!(part_counts(&pool, user, &changes).await, (2, 2, 0));
    let s1 = part(&pool, user, "s1").await;
    let s2 = part(&pool, user, "s2").await;
    for (got, amount_cents, sort_order) in [(&s1, -700, 0), (&s2, -550, 1)] {
        assert_eq!(got.1["transaction_id"], json!(made[0]));
        assert_eq!(got.1["amount_cents"], amount_cents);
        assert_eq!(got.1["sort_order"], sort_order);
    }
    assert_eq!(part_ids(&pool, made[0]).await, vec![s1.0, s2.0]);

    assert_eq!(part_counts(&pool, user, &changes).await, (0, 2, 0));
    assert_eq!(part_ids(&pool, made[0]).await, vec![s1.0, s2.0]);
    for row in kept {
        let mut expected = row[1..].to_vec();
        expected.sort();
        assert_eq!(part_ids(&pool, row[0]).await, expected);
    }
    guard.drop_db(pool).await;
}

// R-213, A153: a part record alone, its row not among the upserts, keeps the linked part, deletes
// the part without a link and leaves the link of a part that is gone.
#[tokio::test]
async fn a_part_record_alone_keeps_its_part_and_the_links_of_gone_parts() {
    let (pool, guard, user) = setup().await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let parts = [Some("s1"), None, Some("s3")];
    let made = linked_row(&pool, user, account, &["t1"], &parts).await;
    delete_by_id(&pool, "transaction_splits", made[3]).await;

    let changes = TransactionChanges {
        splits: vec![split("s1", "t1")],
        ..Default::default()
    };
    assert_eq!(part_counts(&pool, user, &changes).await, (1, 1, 0));
    assert_eq!(part_ids(&pool, made[0]).await, vec![made[1]]);
    let links: Vec<(String, Uuid)> = sqlx::query_as(
        "select ynab_id, altitude_id from ynab_links \
         where kind = 'subtransaction' order by ynab_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let expected = vec![("s1".to_string(), made[1]), ("s3".to_string(), made[3])];
    assert_eq!(links, expected);
    guard.drop_db(pool).await;
}

// R-213, R-073, D-58: a run that applies no part to a row leaves its parts without a link: the row
// alone, only a split delete, or a part that is skipped because the row is a transfer.
#[tokio::test]
async fn parts_without_a_link_stay_when_the_run_brings_no_part_for_their_row() {
    let (pool, guard, user) = setup().await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let parts = [Some("s1"), None, None];
    let made = linked_row(&pool, user, account, &["t1"], &parts).await;
    let pair = linked_row(&pool, user, account, &["tr"], &[None, None]).await;
    sqlx::query("update transactions set kind = 'transfer' where id = $1")
        .bind(pair[0])
        .execute(&pool)
        .await
        .unwrap();
    let before = part_ids(&pool, made[0]).await;

    let row_only = TransactionChanges {
        upserts: vec![record("t1", "a1")],
        ..Default::default()
    };
    assert_eq!(part_counts(&pool, user, &row_only).await, (0, 0, 0));
    assert_eq!(part_ids(&pool, made[0]).await, before);

    let skipped = TransactionChanges {
        splits: vec![split("s9", "tr")],
        ..Default::default()
    };
    assert_eq!(part_counts(&pool, user, &skipped).await, (0, 0, 1));
    assert_eq!(part_ids(&pool, pair[0]).await.len(), 2);

    let delete_only = TransactionChanges {
        split_deletes: vec!["s1".into()],
        ..Default::default()
    };
    run(&pool, user, &delete_only).await;
    let left = part_ids(&pool, made[0]).await;
    assert!(left.contains(&made[2]) && left.contains(&made[3]));
    guard.drop_db(pool).await;
}

async fn known_part_ids(pool: &PgPool, user: Uuid) -> Vec<String> {
    let mut conn = pool.acquire().await.unwrap();
    let known = load_known(&mut conn, user).await.unwrap();
    let mut ids: Vec<String> = known.subtransaction_ids.into_iter().collect();
    ids.sort();
    ids
}

// R-223, D-72, A153, D-13: the id of a linked part stays known when the part is replaced, or its
// row deleted, outside the sync, also after an applied change set with the row only.
#[tokio::test]
async fn ids_of_parts_that_are_gone_stay_known() {
    let (pool, guard, user) = setup().await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let parts = [Some("s1"), Some("s2"), None, None];
    let made = linked_row(&pool, user, account, &["t1"], &parts).await;
    delete_by_id(&pool, "transaction_splits", made[1]).await;
    delete_by_id(&pool, "transaction_splits", made[2]).await;
    assert_eq!(known_part_ids(&pool, user).await, ["s1", "s2"]);

    assert_eq!(upsert(&pool, user, &[record("t1", "a1")]).await, (1, 0));
    assert_eq!(known_part_ids(&pool, user).await, ["s1", "s2"]);

    delete_by_id(&pool, "transactions", made[0]).await;
    assert_eq!(known_part_ids(&pool, user).await, ["s1", "s2"]);
    assert_eq!(upsert(&pool, user, &[record("t1", "a1")]).await, (1, 0));
    assert_eq!(known_part_ids(&pool, user).await, ["s1", "s2"]);
    guard.drop_db(pool).await;
}

// R-079, R-073, A19, D-54, A153, ST-25: a split delete removes the named part and its link and
// counts it. An unknown id and a deleted id change nothing. The link of a part that is gone is
// removed and not counted. Every other row stays: the parent, the other parts, a transaction link
// with the same id and another user's part with the same id.
#[tokio::test]
async fn split_deletes_remove_only_the_named_part_and_its_link() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let theirs = named(&pool, other, LinkKind::Account, "a1").await;
    let parts = [Some("s1"), Some("s2"), None, Some("s3")];
    linked_row(&pool, other, theirs, &["t1"], &parts).await;
    let made = linked_row(&pool, user, account, &["t1", "s1"], &parts).await;
    delete_by_id(&pool, "transaction_splits", made[4]).await;

    let mut expected = everything(&pool).await;
    // The id to delete, the part that goes with it, its rows and links, and the count.
    let cases = [
        ("s404", None, 0, 0),
        ("s1", Some(made[1]), 2, 1),
        ("s3", Some(made[4]), 1, 0),
        ("s1", None, 0, 0),
    ];
    for (ynab_id, gone, lines, count) in cases {
        let changes = TransactionChanges {
            split_deletes: vec![ynab_id.into()],
            ..Default::default()
        };
        let counts = part_counts(&pool, user, &changes).await;
        assert_eq!(counts, (count, 0, 0), "delete {ynab_id}");
        let total = expected.len();
        if let Some(part) = gone {
            expected.retain(|line| !line.contains(&part.to_string()));
        }
        assert_eq!(total - expected.len(), lines, "delete {ynab_id}");
        assert_eq!(everything(&pool).await, expected, "delete {ynab_id}");
    }
    guard.drop_db(pool).await;
}

// R-188, R-079, R-213, D-54, D-56: split deletes come before the split upserts. A new part goes
// after the parts that stay, not after a deleted one, and a part deleted and brought by one change
// set is made again. `splits_deleted` adds the deleted part and the part without a link.
#[tokio::test]
async fn split_deletes_are_applied_before_split_upserts() {
    let (pool, guard, user) = setup().await;
    named(&pool, user, LinkKind::Account, "a1").await;
    let parts = [split("s1", "t1"), split("s2", "t1")];
    apply_parts(&pool, user, &[record("t1", "a1")], &parts).await;
    let row = linked(&pool, user, "t1").await.0;
    let first = part(&pool, user, "s1").await.0;
    sqlx::query(
        "insert into transaction_splits (user_id, transaction_id, amount_cents, sort_order) \
         values ($1, $2, -625, 5)",
    )
    .bind(user)
    .bind(row)
    .execute(&pool)
    .await
    .unwrap();

    let changes = TransactionChanges {
        split_deletes: vec!["s2".into()],
        splits: vec![split("s3", "t1")],
        ..Default::default()
    };
    assert_eq!(part_counts(&pool, user, &changes).await, (2, 1, 0));
    let third = part(&pool, user, "s3").await;
    assert_eq!(third.1["sort_order"], 1);
    assert_eq!(part_ids(&pool, row).await, vec![first, third.0]);

    let again = TransactionChanges {
        split_deletes: vec!["s3".into()],
        splits: vec![split("s3", "t1")],
        ..Default::default()
    };
    assert_eq!(part_counts(&pool, user, &again).await, (1, 1, 0));
    let remade = part(&pool, user, "s3").await;
    assert_ne!(remade.0, third.0);
    assert_eq!(part_ids(&pool, row).await, vec![first, remade.0]);
    guard.drop_db(pool).await;
}

// R-188, R-079, D-54, A95: transaction deletes and upserts come before the split deletes, so a
// part that went with its row is not counted again. The split upserts find a new parent.
#[tokio::test]
async fn transaction_changes_are_applied_before_split_changes() {
    let (pool, guard, user) = setup().await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let gone = linked_row(&pool, user, account, &["u"], &[Some("su")]).await;
    linked_row(&pool, user, account, &["a"], &[]).await;
    linked_row(&pool, user, account, &["b"], &[Some("sb")]).await;

    let changes = TransactionChanges {
        deletes: vec!["u".into()],
        upserts: vec![transfer("a", Some("b"), "a1"), record("t1", "a1")],
        split_deletes: vec!["su".into(), "sb".into()],
        splits: vec![split("s1", "t1")],
        ..Default::default()
    };
    let stats = run(&pool, user, &changes).await;
    assert_eq!((stats.deleted, stats.upserted), (2, 2));
    assert_eq!((stats.splits_deleted, stats.splits_upserted), (0, 1));
    assert_eq!(part_ids(&pool, gone[0]).await, Vec::<Uuid>::new());
    let parent = linked(&pool, user, "t1").await.0;
    let made = part(&pool, user, "s1").await.0;
    assert_eq!(part_ids(&pool, parent).await, vec![made]);
    let left: i64 = sqlx::query_scalar("select count(*) from transactions where id = $1")
        .bind(gone[0])
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    guard.drop_db(pool).await;
}

// R-194, D-58, D-54, A99, ST-25: an upsert that gives an existing row kind `transfer` or
// `starting` deletes all its parts and their links and counts the parts, also when the row is
// found by the other id. A normal record, a skipped record and another user's parts keep theirs.
#[tokio::test]
async fn a_row_that_gets_another_kind_loses_its_parts_and_their_links() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let theirs = named(&pool, other, LinkKind::Account, "a1").await;
    let foreign = linked_row(&pool, other, theirs, &["t1"], &[Some("s1"), None]).await;
    let pair = linked_row(&pool, user, account, &["t1"], &[Some("s1"), Some("s2")]).await;
    let start = linked_row(&pool, user, account, &["r"], &[Some("s3"), None]).await;
    let keyed = linked_row(&pool, user, account, &["d"], &[Some("s4")]).await;
    let normal = linked_row(&pool, user, account, &["n"], &[Some("s5"), None]).await;
    let unmapped = linked_row(&pool, user, account, &["z"], &[Some("s6")]).await;
    let parts_of = |row: &[Uuid]| {
        let mut ids = row[1..].to_vec();
        ids.sort();
        ids
    };
    let kind_of = |id| {
        let pool = &pool;
        async move { linked(pool, user, id).await.1["kind"].clone() }
    };

    // The split records of the row come in the same change set and are skipped.
    let changes = TransactionChanges {
        upserts: vec![transfer("t1", None, "a1")],
        splits: vec![split("s1", "t1"), split("s2", "t1")],
        ..Default::default()
    };
    assert_eq!(part_counts(&pool, user, &changes).await, (2, 0, 2));
    assert_eq!(kind_of("t1").await, "transfer");
    assert_eq!(part_ids(&pool, pair[0]).await, Vec::<Uuid>::new());

    let starting = TransactionRecord {
        kind: TxKind::Starting,
        ..record("r", "a1")
    };
    let changes = TransactionChanges {
        upserts: vec![
            starting,
            transfer("c", Some("d"), "a1"),
            record("n", "a1"),
            transfer("z", None, "a-unlinked"),
        ],
        ..Default::default()
    };
    let stats = run(&pool, user, &changes).await;
    assert_eq!((stats.upserted, stats.skipped), (3, 1));
    assert_eq!(stats.splits_deleted, 3);
    assert_eq!(kind_of("r").await, "starting");
    assert_eq!(part_ids(&pool, start[0]).await, Vec::<Uuid>::new());
    assert_eq!(part_ids(&pool, keyed[0]).await, Vec::<Uuid>::new());
    for row in [&normal, &unmapped] {
        assert_eq!(part_ids(&pool, row[0]).await, parts_of(row));
    }

    let links: Vec<(String, Uuid)> = sqlx::query_as(
        "select ynab_id, altitude_id from ynab_links \
         where user_id = $1 and kind = 'subtransaction' order by ynab_id",
    )
    .bind(user)
    .fetch_all(&pool)
    .await
    .unwrap();
    let expected = vec![("s5".into(), normal[1]), ("s6".into(), unmapped[1])];
    assert_eq!(links, expected);
    assert_eq!(part_ids(&pool, foreign[0]).await, parts_of(&foreign));
    assert_eq!(part(&pool, other, "s1").await.0, foreign[1]);

    assert_eq!(part_counts(&pool, user, &changes).await, (0, 0, 0));
    guard.drop_db(pool).await;
}

// R-061, D-27, A99: `split_sum_mismatches` is counted in the database after the split changes of
// the run, also for a row that the run does not change.
#[tokio::test]
async fn split_sum_mismatches_counts_the_stored_sums_after_the_split_changes() {
    let (pool, guard, user) = setup().await;
    named(&pool, user, LinkKind::Account, "a1").await;
    let parent = TransactionRecord {
        amount_cents: -1000,
        ..record("t1", "a1")
    };
    let amount = |id, amount_cents| SplitRecord {
        amount_cents,
        ..split(id, "t1")
    };
    let parts = |splits: Vec<SplitRecord>| TransactionChanges {
        splits,
        ..Default::default()
    };

    let first = TransactionChanges {
        upserts: vec![parent],
        ..parts(vec![amount("s1", -600), amount("s2", -300)])
    };
    assert_eq!(run(&pool, user, &first).await.split_sum_mismatches, 1);
    let none = TransactionChanges::default();
    assert_eq!(run(&pool, user, &none).await.split_sum_mismatches, 1);
    let fix = parts(vec![amount("s2", -400)]);
    assert_eq!(run(&pool, user, &fix).await.split_sum_mismatches, 0);
    let one = parts(vec![amount("s1", -600)]);
    assert_eq!(run(&pool, user, &one).await.split_sum_mismatches, 0);
    let delete = TransactionChanges {
        split_deletes: vec!["s2".into()],
        ..Default::default()
    };
    assert_eq!(run(&pool, user, &delete).await.split_sum_mismatches, 1);
    guard.drop_db(pool).await;
}

// R-061, ST-25: only rows of the user with a YNAB link and at least one part count, each once,
// also with two links. A sum below or above the amount differs.
#[tokio::test]
async fn split_sum_mismatches_counts_only_linked_rows_of_the_user_with_parts() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    let account = named(&pool, user, LinkKind::Account, "a1").await;
    let theirs = named(&pool, other, LinkKind::Account, "a1").await;
    let none = TransactionChanges::default();
    // Each row has amount -1250 and each part -625, so only 2 parts give an equal sum.
    let (short, equal, over) = ([None], [None, None], [None, None, None]);
    linked_row(&pool, user, account, &["e1", "e2"], &equal).await;
    linked_row(&pool, user, account, &["n"], &[]).await;
    linked_row(&pool, user, account, &[], &short).await;
    linked_row(&pool, other, theirs, &["t1"], &short).await;
    assert_eq!(run(&pool, user, &none).await.split_sum_mismatches, 0);

    linked_row(&pool, user, account, &["s1", "s2"], &short).await;
    linked_row(&pool, user, account, &["o"], &over).await;
    assert_eq!(run(&pool, user, &none).await.split_sum_mismatches, 2);
    assert_eq!(run(&pool, other, &none).await.split_sum_mismatches, 1);
    guard.drop_db(pool).await;
}

/// The payee texts of all transactions and parts of all users, as sorted `table amount payee`.
async fn payee_texts(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "select concat_ws(' ', 'row', amount_cents, coalesce(payee, '-')) from transactions \
         union all select concat_ws(' ', 'part', amount_cents, coalesce(payee, '-')) \
         from transaction_splits order by 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

fn paid(ynab_id: &str, amount_cents: i64, payee: &str, payee_id: &str) -> TransactionRecord {
    TransactionRecord {
        amount_cents,
        payee: Some(payee.into()),
        payee_ynab_id: Some(payee_id.into()),
        ..record(ynab_id, "a1")
    }
}

fn paid_part(ynab_id: &str, parent: &str, amount_cents: i64, payee_id: &str) -> SplitRecord {
    SplitRecord {
        amount_cents,
        payee: Some("Shop".into()),
        payee_ynab_id: Some(payee_id.into()),
        ..split(ynab_id, parent)
    }
}

// R-080, D-3, D-32, ST-25: a changed name, also an empty one, reaches each transaction and part
// linked to the payee id, and no other. An unchanged name or a payee delete keeps the text.
#[tokio::test]
async fn a_changed_payee_name_updates_linked_transactions_and_parts() {
    let (pool, guard, user) = setup().await;
    let other = new_user(&pool, "b@example.com").await;
    for (owner, amount_cents) in [(other, -90), (user, -10)] {
        named(&pool, owner, LinkKind::Account, "a1").await;
        let changes = TransactionChanges {
            upserts: vec![paid("t1", amount_cents, "Shop", "p1")],
            ..payees(&[("p1", "Shop")], &[])
        };
        run(&pool, owner, &changes).await;
    }
    let changes = TransactionChanges {
        upserts: vec![paid("t2", -20, "Shop", "p1"), paid("t3", -30, "Shop", "p2")],
        splits: vec![
            paid_part("s1", "t3", -1, "p1"),
            paid_part("s2", "t3", -2, "p2"),
        ],
        ..Default::default()
    };
    run(&pool, user, &changes).await;
    sqlx::query(
        "insert into transactions (user_id, account_id, date, amount_cents, payee) \
         select user_id, account_id, date, -40, 'Shop' from transactions \
         where user_id = $1 and amount_cents = -10",
    )
    .bind(user)
    .execute(&pool)
    .await
    .unwrap();
    let texts = |name: &str| {
        [
            "part -1 *",
            "part -2 Shop",
            "row -10 *",
            "row -20 *",
            "row -30 Shop",
            "row -40 Shop",
            "row -90 Shop",
        ]
        .map(|row| row.replace('*', name))
    };
    run(&pool, user, &payees(&[("p1", "Shop & Co")], &[])).await;
    assert_eq!(payee_texts(&pool).await, texts("Shop & Co"));
    sqlx::query("update transactions set payee = 'Mine' where amount_cents = -20")
        .execute(&pool)
        .await
        .unwrap();
    run(&pool, user, &payees(&[("p1", "Shop & Co")], &[])).await;
    assert_eq!(linked(&pool, user, "t2").await.1["payee"], "Mine");
    run(&pool, user, &payees(&[("p1", "")], &[])).await;
    assert_eq!(payee_texts(&pool).await, texts(""));
    run(&pool, user, &payees(&[], &["p1"])).await;
    assert_eq!(payee_texts(&pool).await, texts(""));
    guard.drop_db(pool).await;
}

// R-188, R-080, R-081, D-54, A95, ST-27: the renames come after the transaction and split
// upserts, so a new row and a new part with the old text show the new name, and a row that
// leaves the payee in the run keeps the text of its record. A second apply of an export's change
// set, which holds the new name, changes nothing.
#[tokio::test]
async fn payee_renames_are_applied_after_the_split_upserts() {
    let (pool, guard, user) = setup().await;
    named(&pool, user, LinkKind::Account, "a1").await;
    let seed = TransactionChanges {
        upserts: vec![
            paid("old", -10, "Shop", "p1"),
            paid("moved", -20, "Shop", "p1"),
            paid("u", -30, "Shop", "p1"),
        ],
        ..payees(&[("p1", "Shop"), ("p9", "Gone")], &[])
    };
    run(&pool, user, &seed).await;
    let mut changes = TransactionChanges {
        deletes: vec!["u".into()],
        upserts: vec![
            paid("moved", -20, "Cafe", "p2"),
            paid("t1", -40, "Shop", "p1"),
        ],
        splits: vec![paid_part("s1", "t1", -1, "p1")],
        ..payees(&[("p1", "Shop & Co"), ("p2", "Cafe")], &["p9"])
    };
    run(&pool, user, &changes).await;
    let expected = [
        "part -1 Shop & Co",
        "row -10 Shop & Co",
        "row -20 Cafe",
        "row -40 Shop & Co",
    ];
    assert_eq!(payee_texts(&pool).await, expected);
    changes.upserts[1].payee = Some("Shop & Co".into());
    changes.splits[0].payee = Some("Shop & Co".into());
    run(&pool, user, &changes).await;
    let once = everything(&pool).await;
    run(&pool, user, &changes).await;
    assert_eq!(everything(&pool).await, once);
    assert_eq!(payee_texts(&pool).await, expected);
    guard.drop_db(pool).await;
}

// R-085, R-080, A8, D-9: a run that fails at the 3rd transaction insert or at the payee rename
// leaves rows, links, payees and `server_knowledge` as they were and stores the error. The same
// delta without the trigger renames the payee.
#[tokio::test]
async fn a_failed_run_leaves_no_row_and_no_rename() {
    let (pool, guard, user) = setup().await;
    let body = include_str!("fixtures/ynab/plan_small.json");
    let first = FakeYnab::start(200, body).await;
    let mut delta: Value = serde_json::from_str(body).unwrap();
    delta["data"]["server_knowledge"] = json!(43);
    let plan = &mut delta["data"]["plan"];
    plan["payees"][0]["name"] = json!("Shop & Co");
    let tx = plan["transactions"][0].clone();
    plan["transactions"] = ["n1", "n2", "n3"]
        .map(|id| {
            let mut new = tx.clone();
            new["id"] = json!(id);
            new
        })
        .to_vec()
        .into();
    let next = FakeYnab::start(200, &delta.to_string()).await;
    let config = |fake: &FakeYnab| YnabConfig {
        token: Secret::new("tok"),
        user_email: "a@example.com".to_string(),
        plan_id: Some("11111111-1111-4111-8111-111111111111".to_string()),
        interval_minutes: 30,
        base_url: fake.url(),
        timeout: std::time::Duration::from_secs(5),
    };
    run_sync(&pool, &config(&first), user, SyncMode::Replace)
        .await
        .unwrap();
    let state = "select server_knowledge, last_status, last_error from ynab_sync_state";
    type State = (i64, String, Option<String>);
    let before = everything(&pool).await;
    sqlx::raw_sql(
        "create sequence inserts;
         create function boom() returns trigger language plpgsql as
           $$ begin
             if tg_op = 'UPDATE' or nextval('inserts') = 3 then raise exception 'boom'; end if;
             return new;
           end $$;",
    )
    .execute(&pool)
    .await
    .unwrap();
    for trigger in [
        "before insert on transactions for each row",
        "before update on transactions for each row when (old.payee is distinct from new.payee)",
    ] {
        let sql = format!("create trigger boom {trigger} execute function boom()");
        sqlx::query(&sql).execute(&pool).await.unwrap();
        let err = run_sync(&pool, &config(&next), user, SyncMode::Delta)
            .await
            .expect_err(trigger);
        assert!(matches!(err, SyncError::Db(_)), "{err:?}");
        assert_eq!(everything(&pool).await, before, "{trigger}");
        let found: State = sqlx::query_as(state).fetch_one(&pool).await.unwrap();
        assert_eq!(found, (42, "error".into(), Some(err.to_string())));
        assert!(err.to_string().contains("boom"), "{err}");
        let drop = sqlx::query("drop trigger boom on transactions");
        drop.execute(&pool).await.unwrap();
    }
    run_sync(&pool, &config(&next), user, SyncMode::Delta)
        .await
        .unwrap();
    assert_eq!(payee_texts(&pool).await, ["row -22 Shop & Co"; 4]);
    let found: State = sqlx::query_as(state).fetch_one(&pool).await.unwrap();
    assert_eq!(found, (43, "ok".into(), None));
    guard.drop_db(pool).await;
}
