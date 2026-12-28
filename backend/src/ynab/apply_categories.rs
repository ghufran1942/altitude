//! Category apply (effectful). Writes through `ynab_links` on the run's connection (ST-26).

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply::{link_get, link_set};
use crate::ynab::map_categories::{CategoryChanges, EnvelopeRecord, GroupRecord};
use crate::ynab::model::LinkKind;

/// Category group and envelope counts of one sync run. A stored report without a counter reads
/// it as 0 (D-47).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CategoryStats {
    pub groups_upserted: u32,
    pub groups_archived: u32,
    pub envelopes_upserted: u32,
    pub envelopes_archived: u32,
    pub skipped_internal: u32,
}

/// Inserts or updates each group record, then each envelope record, through its link (R-070,
/// R-071, D-19). A new row gets the sort hint, or the user's maximum in its table + 1 + its index
/// in the delta (R-069, D-18).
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
            let order = new_sort_order(record.sort_hint, max_order, index);
            insert_group(&mut *conn, user, record, order).await?;
        }
        stats.groups_upserted += 1;
        if record.archived {
            stats.groups_archived += 1;
        }
    }
    apply_envelopes(&mut *conn, user, &changes.envelopes, &mut stats).await?;
    Ok(stats)
}

/// The `sort_order` of a new row: the sort hint, else `max_order` + 1 + `index` (R-069, D-18).
fn new_sort_order(sort_hint: Option<i32>, max_order: i32, index: usize) -> i32 {
    let delta_order = i32::try_from(index)
        .unwrap_or(i32::MAX)
        .saturating_add(max_order)
        .saturating_add(1);
    sort_hint.unwrap_or(delta_order)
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

/// Applies the envelope records and counts them in `stats`. The groups and accounts of the run
/// are applied before, so their links exist (R-070).
async fn apply_envelopes(
    conn: &mut PgConnection,
    user: Uuid,
    records: &[EnvelopeRecord],
    stats: &mut CategoryStats,
) -> Result<(), sqlx::Error> {
    let max_order: i32 = sqlx::query_scalar(
        "select coalesce(max(sort_order), -1) from envelopes where user_id = $1",
    )
    .bind(user)
    .fetch_one(&mut *conn)
    .await?;

    for (index, record) in records.iter().enumerate() {
        let references = EnvelopeReferences {
            group_id: resolve(
                &mut *conn,
                user,
                LinkKind::CategoryGroup,
                record.group_ynab_id.as_deref(),
            )
            .await?,
            linked_account_id: resolve(
                &mut *conn,
                user,
                LinkKind::Account,
                record.linked_account_ynab_id.as_deref(),
            )
            .await?,
        };
        let linked = link_get(&mut *conn, user, LinkKind::Category, &record.ynab_id).await?;
        let updated = match linked {
            Some(id) => update_envelope(&mut *conn, user, id, record, &references).await?,
            None => false,
        };
        if !updated {
            let order = new_sort_order(record.sort_hint, max_order, index);
            insert_envelope(&mut *conn, user, record, &references, order).await?;
        }
        stats.envelopes_upserted += 1;
        if record.archived {
            stats.envelopes_archived += 1;
        }
    }
    Ok(())
}

/// The Altitude rows an envelope refers to; `None` when the record has no id or the id has no
/// link (R-070, D-16).
struct EnvelopeReferences {
    group_id: Option<Uuid>,
    linked_account_id: Option<Uuid>,
}

/// The Altitude id linked to an optional YNAB id.
async fn resolve(
    conn: &mut PgConnection,
    user: Uuid,
    kind: LinkKind,
    ynab_id: Option<&str>,
) -> Result<Option<Uuid>, sqlx::Error> {
    match ynab_id {
        Some(ynab_id) => link_get(&mut *conn, user, kind, ynab_id).await,
        None => Ok(None),
    }
}

/// Updates the YNAB fields of a linked envelope, not `icon` and `limit_cents`; `false` when the
/// row no longer exists (R-070, D-19).
async fn update_envelope(
    conn: &mut PgConnection,
    user: Uuid,
    id: Uuid,
    record: &EnvelopeRecord,
    references: &EnvelopeReferences,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "update envelopes set name = $3, group_id = $4, kind = $5, linked_account_id = $6, \
         archived = $7, sort_order = coalesce($8, sort_order) where id = $1 and user_id = $2",
    )
    .bind(id)
    .bind(user)
    .bind(&record.name)
    .bind(references.group_id)
    .bind(record.kind.as_str())
    .bind(references.linked_account_id)
    .bind(record.archived)
    .bind(record.sort_hint)
    .execute(&mut *conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Inserts an envelope and links it to its YNAB id (R-070).
async fn insert_envelope(
    conn: &mut PgConnection,
    user: Uuid,
    record: &EnvelopeRecord,
    references: &EnvelopeReferences,
    order: i32,
) -> Result<(), sqlx::Error> {
    let id: Uuid = sqlx::query_scalar(
        "insert into envelopes \
         (user_id, name, group_id, kind, linked_account_id, archived, sort_order) \
         values ($1, $2, $3, $4, $5, $6, $7) returning id",
    )
    .bind(user)
    .bind(&record.name)
    .bind(references.group_id)
    .bind(record.kind.as_str())
    .bind(references.linked_account_id)
    .bind(record.archived)
    .bind(order)
    .fetch_one(&mut *conn)
    .await?;
    link_set(
        &mut *conn,
        user,
        LinkKind::Category,
        &record.ynab_id,
        id,
        None,
    )
    .await
}
