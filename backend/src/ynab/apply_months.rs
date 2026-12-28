//! Month apply (effectful). Writes allocations of linked envelopes on the run's connection
//! (ST-26).

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply::link_get;
use crate::ynab::map_months::{AllocationRecord, MonthChanges};
use crate::ynab::model::LinkKind;

/// Allocation counts of one sync run. A stored report without a counter reads it as 0
/// (R-159, D-47).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonthStats {
    pub allocations_upserted: u32,
    pub allocations_deleted: u32,
    /// Records whose category has no envelope link.
    pub skipped: u32,
}

/// Upserts the allocation of each record whose category is linked to an envelope and counts the
/// other records as skipped (R-072, D-20). Step S27 adds `deletes` and `deleted_months`.
pub async fn apply(
    conn: &mut PgConnection,
    user: Uuid,
    changes: &MonthChanges,
) -> Result<MonthStats, sqlx::Error> {
    let mut stats = MonthStats::default();
    for record in &changes.upserts {
        let linked = link_get(
            &mut *conn,
            user,
            LinkKind::Category,
            &record.category_ynab_id,
        )
        .await?;
        match linked {
            Some(envelope) => {
                upsert(&mut *conn, user, envelope, record).await?;
                stats.allocations_upserted += 1;
            }
            None => stats.skipped += 1,
        }
    }
    Ok(stats)
}

/// Inserts or overwrites the one allocation of `(user, month, envelope)`.
async fn upsert(
    conn: &mut PgConnection,
    user: Uuid,
    envelope: Uuid,
    record: &AllocationRecord,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into allocations (user_id, month, envelope_id, amount_cents) \
         values ($1, $2, $3, $4) \
         on conflict (user_id, month, envelope_id) \
         do update set amount_cents = excluded.amount_cents",
    )
    .bind(user)
    .bind(record.month.as_str())
    .bind(envelope)
    .bind(record.amount_cents)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
