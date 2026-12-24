//! Apply a change set to the database (effectful).
//!
//! Every function takes the one connection of the sync run; only `sync.rs` opens and commits
//! the transaction (ST-26). Every statement is limited by `user_id` (ST-25).

use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::model::LinkKind;

/// The Altitude id linked to a YNAB id of one kind, if any (D-2).
pub async fn link_get(
    conn: &mut PgConnection,
    user: Uuid,
    kind: LinkKind,
    ynab_id: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "select altitude_id from ynab_links \
         where user_id = $1 and kind = $2 and ynab_id = $3",
    )
    .bind(user)
    .bind(kind.as_str())
    .bind(ynab_id)
    .fetch_optional(&mut *conn)
    .await
}

/// Insert or replace the link of a YNAB id of one kind (D-2, R-154).
pub async fn link_set(
    conn: &mut PgConnection,
    user: Uuid,
    kind: LinkKind,
    ynab_id: &str,
    altitude_id: Uuid,
    payee: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into ynab_links (user_id, kind, ynab_id, altitude_id, payee_ynab_id) \
         values ($1, $2, $3, $4, $5) \
         on conflict (user_id, kind, ynab_id) \
         do update set altitude_id = excluded.altitude_id, payee_ynab_id = excluded.payee_ynab_id",
    )
    .bind(user)
    .bind(kind.as_str())
    .bind(ynab_id)
    .bind(altitude_id)
    .bind(payee)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
