//! Account apply (effectful). Writes through `ynab_links` on the run's connection (ST-26).

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply::{link_get, link_set};
use crate::ynab::map_accounts::{AccountChanges, AccountRecord};
use crate::ynab::model::LinkKind;

/// Account counts of one sync run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AccountStats {
    pub upserted: u32,
    pub archived: u32,
    pub unknown_types: Vec<String>,
}

/// Inserts or updates each record through its link (R-067, R-068, D-19). A new row gets the
/// sort hint, or the user's maximum + 1 + its index in the delta (R-069, D-18).
pub async fn apply(
    conn: &mut PgConnection,
    user: Uuid,
    changes: &AccountChanges,
) -> Result<AccountStats, sqlx::Error> {
    let max_order: i32 =
        sqlx::query_scalar("select coalesce(max(sort_order), -1) from accounts where user_id = $1")
            .bind(user)
            .fetch_one(&mut *conn)
            .await?;

    let mut stats = AccountStats {
        unknown_types: changes.unknown_types.clone(),
        ..Default::default()
    };
    for (index, record) in changes.records.iter().enumerate() {
        let linked = link_get(&mut *conn, user, LinkKind::Account, &record.ynab_id).await?;
        let updated = match linked {
            Some(id) => update(&mut *conn, user, id, record).await?,
            None => false,
        };
        if !updated {
            let delta_order = i32::try_from(index)
                .unwrap_or(i32::MAX)
                .saturating_add(max_order)
                .saturating_add(1);
            let order = record.sort_hint.unwrap_or(delta_order);
            let id: Uuid = sqlx::query_scalar(
                "insert into accounts (user_id, name, kind, on_budget, archived, sort_order) \
                 values ($1, $2, $3, $4, $5, $6) returning id",
            )
            .bind(user)
            .bind(&record.name)
            .bind(record.kind.as_str())
            .bind(record.on_budget)
            .bind(record.archived)
            .bind(order)
            .fetch_one(&mut *conn)
            .await?;
            link_set(
                &mut *conn,
                user,
                LinkKind::Account,
                &record.ynab_id,
                id,
                None,
            )
            .await?;
        }
        stats.upserted += 1;
        if record.archived {
            stats.archived += 1;
        }
    }
    Ok(stats)
}

/// Updates the YNAB fields of a linked row; `false` when the row no longer exists (R-068).
async fn update(
    conn: &mut PgConnection,
    user: Uuid,
    id: Uuid,
    record: &AccountRecord,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "update accounts set name = $3, kind = $4, on_budget = $5, archived = $6, \
         sort_order = coalesce($7, sort_order) where id = $1 and user_id = $2",
    )
    .bind(id)
    .bind(user)
    .bind(&record.name)
    .bind(record.kind.as_str())
    .bind(record.on_budget)
    .bind(record.archived)
    .bind(record.sort_hint)
    .execute(&mut *conn)
    .await?;
    Ok(result.rows_affected() > 0)
}
