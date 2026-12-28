//! Category apply (effectful). Writes through `ynab_links` on the run's connection (ST-26).

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply::{link_get, link_set};
use crate::ynab::map_categories::{CategoryChanges, GroupRecord};
use crate::ynab::model::LinkKind;

/// Category group counts of one sync run. A stored report without a counter reads it as 0 (D-47).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CategoryStats {
    pub groups_upserted: u32,
    pub groups_archived: u32,
    pub skipped_internal: u32,
}

/// Inserts or updates each group record through its link (R-070, R-071, D-19). A new row gets
/// the sort hint, or the user's maximum + 1 + its index in the delta (R-069, D-18). The envelope
/// records are not applied yet.
pub async fn apply(
    conn: &mut PgConnection,
    user: Uuid,
    changes: &CategoryChanges,
) -> Result<CategoryStats, sqlx::Error> {
    let max_order: i32 = sqlx::query_scalar(
        "select coalesce(max(sort_order), -1) from category_groups where user_id = $1",
    )
    .bind(user)
    .fetch_one(&mut *conn)
    .await?;

    let mut stats = CategoryStats {
        skipped_internal: changes.skipped_internal,
        ..Default::default()
    };
    for (index, record) in changes.groups.iter().enumerate() {
        let linked = link_get(&mut *conn, user, LinkKind::CategoryGroup, &record.ynab_id).await?;
        let updated = match linked {
            Some(id) => update_group(&mut *conn, user, id, record).await?,
            None => false,
        };
        if !updated {
            let delta_order = i32::try_from(index)
                .unwrap_or(i32::MAX)
                .saturating_add(max_order)
                .saturating_add(1);
            let order = record.sort_hint.unwrap_or(delta_order);
            insert_group(&mut *conn, user, record, order).await?;
        }
        stats.groups_upserted += 1;
        if record.archived {
            stats.groups_archived += 1;
        }
    }
    Ok(stats)
}

/// Updates the YNAB fields of a linked group; `false` when the row no longer exists (D-19).
async fn update_group(
    conn: &mut PgConnection,
    user: Uuid,
    id: Uuid,
    record: &GroupRecord,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "update category_groups set name = $3, archived = $4, \
         sort_order = coalesce($5, sort_order) where id = $1 and user_id = $2",
    )
    .bind(id)
    .bind(user)
    .bind(&record.name)
    .bind(record.archived)
    .bind(record.sort_hint)
    .execute(&mut *conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Inserts a group and links it to its YNAB id (R-070).
async fn insert_group(
    conn: &mut PgConnection,
    user: Uuid,
    record: &GroupRecord,
    order: i32,
) -> Result<(), sqlx::Error> {
    let id: Uuid = sqlx::query_scalar(
        "insert into category_groups (user_id, name, archived, sort_order) \
         values ($1, $2, $3, $4) returning id",
    )
    .bind(user)
    .bind(&record.name)
    .bind(record.archived)
    .bind(order)
    .fetch_one(&mut *conn)
    .await?;
    link_set(
        &mut *conn,
        user,
        LinkKind::CategoryGroup,
        &record.ynab_id,
        id,
        None,
    )
    .await
}
