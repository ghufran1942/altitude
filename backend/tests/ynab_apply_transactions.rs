//! Transaction and payee apply (R-073, R-074, R-075, R-077, R-080, R-150, R-159, R-188, R-190).
//! Needs the sandbox database: `sandbox/run.sh`.

mod common;

use altitude_backend::config::YnabConfig;
use altitude_backend::ynab::apply::link_set;
use altitude_backend::ynab::apply_transactions::{apply, TransactionStats};
use altitude_backend::ynab::map_transactions::{
    PayeeRecord, TransactionChanges, TransactionRecord, TxKind,
};
use altitude_backend::ynab::model::LinkKind;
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
