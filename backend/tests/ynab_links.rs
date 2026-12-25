//! Link helpers `link_get` and `link_set` (R-154).

mod common;

use altitude_backend::ynab::apply::{link_get, link_set};
use altitude_backend::ynab::model::LinkKind;
use sqlx::PgPool;
use uuid::Uuid;

const KINDS: [(LinkKind, &str); 5] = [
    (LinkKind::Account, "account"),
    (LinkKind::CategoryGroup, "category_group"),
    (LinkKind::Category, "category"),
    (LinkKind::Transaction, "transaction"),
    (LinkKind::Subtransaction, "subtransaction"),
];

async fn new_user(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("insert into users (email, password_hash) values ($1, 'x') returning id")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

// R-154: as_str gives the ynab_links.kind check value of each kind.
#[test]
fn link_kind_as_str_gives_the_check_values() {
    for (kind, text) in KINDS {
        assert_eq!(kind.as_str(), text);
    }
}

// R-154: link_set with each kind inserts a row (no check_violation).
#[tokio::test]
async fn link_set_stores_a_row_of_each_kind_and_link_get_reads_it() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let user = new_user(&pool, "a@example.com").await;
    let mut conn = pool.acquire().await.unwrap();
    for (kind, text) in KINDS {
        let id = Uuid::new_v4();
        link_set(&mut conn, user, kind, "y-1", id, None)
            .await
            .unwrap();
        assert_eq!(
            link_get(&mut conn, user, kind, "y-1").await.unwrap(),
            Some(id)
        );
        let (stored, payee): (String, Option<String>) = sqlx::query_as(
            "select kind, payee_ynab_id from ynab_links where user_id = $1 and altitude_id = $2",
        )
        .bind(user)
        .bind(id)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        assert_eq!(stored, text);
        assert_eq!(payee, None);
    }
    drop(conn);
    guard.drop_db(pool).await;
}

// R-154: the payee id is stored for a transaction link.
#[tokio::test]
async fn link_set_stores_the_payee_ynab_id() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let user = new_user(&pool, "a@example.com").await;
    let mut conn = pool.acquire().await.unwrap();
    let id = Uuid::new_v4();
    link_set(
        &mut conn,
        user,
        LinkKind::Transaction,
        "t-1",
        id,
        Some("p-9"),
    )
    .await
    .unwrap();
    let payee: Option<String> =
        sqlx::query_scalar("select payee_ynab_id from ynab_links where altitude_id = $1")
            .bind(id)
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(payee.as_deref(), Some("p-9"));
    drop(conn);
    guard.drop_db(pool).await;
}

// R-154: link_get is keyed by (user, kind, ynab id); link_set upserts on that key.
#[tokio::test]
async fn link_get_is_keyed_by_user_kind_and_id_and_link_set_overwrites() {
    let (pool, guard) = common::new_database(&common::admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let user = new_user(&pool, "a@example.com").await;
    let other = new_user(&pool, "b@example.com").await;
    let mut conn = pool.acquire().await.unwrap();
    let (first, second) = (Uuid::new_v4(), Uuid::new_v4());

    assert_eq!(
        link_get(&mut conn, user, LinkKind::Account, "y-1")
            .await
            .unwrap(),
        None
    );
    link_set(&mut conn, user, LinkKind::Account, "y-1", first, None)
        .await
        .unwrap();
    assert_eq!(
        link_get(&mut conn, user, LinkKind::Account, "y-1")
            .await
            .unwrap(),
        Some(first)
    );
    // A different user, kind or ynab id finds nothing.
    assert_eq!(
        link_get(&mut conn, other, LinkKind::Account, "y-1")
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        link_get(&mut conn, user, LinkKind::Category, "y-1")
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        link_get(&mut conn, user, LinkKind::Account, "y-2")
            .await
            .unwrap(),
        None
    );

    // Same key again: the row is replaced, not duplicated, and no error.
    link_set(
        &mut conn,
        user,
        LinkKind::Account,
        "y-1",
        second,
        Some("p-1"),
    )
    .await
    .unwrap();
    assert_eq!(
        link_get(&mut conn, user, LinkKind::Account, "y-1")
            .await
            .unwrap(),
        Some(second)
    );
    let rows: i64 = sqlx::query_scalar("select count(*) from ynab_links where user_id = $1")
        .bind(user)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    let payee: Option<String> =
        sqlx::query_scalar("select payee_ynab_id from ynab_links where user_id = $1")
            .bind(user)
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(payee.as_deref(), Some("p-1"));
    drop(conn);
    guard.drop_db(pool).await;
}
