//! Transaction and payee apply (effectful). Writes on the run's connection (ST-26).

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::map_transactions::TransactionChanges;

/// Transaction and payee counts of one sync run. A stored report without a counter reads it as 0
/// (R-159, D-47).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransactionStats {
    /// Payee records written, changed or not.
    pub payees_upserted: u32,
    /// Payee rows removed; a delete of an unknown payee is not counted.
    pub payees_deleted: u32,
}

/// Writes the payee records to the `ynab_payees` cache and removes the deleted ones (R-080, D-3,
/// D-32).
pub async fn apply(
    conn: &mut PgConnection,
    user: Uuid,
    changes: &TransactionChanges,
) -> Result<TransactionStats, sqlx::Error> {
    let mut stats = TransactionStats::default();
    for payee in &changes.payees {
        sqlx::query(
            "insert into ynab_payees (user_id, ynab_id, name) values ($1, $2, $3) \
             on conflict (user_id, ynab_id) do update set name = excluded.name",
        )
        .bind(user)
        .bind(&payee.ynab_id)
        .bind(&payee.name)
        .execute(&mut *conn)
        .await?;
        stats.payees_upserted += 1;
    }
    for ynab_id in &changes.payee_deletes {
        let result = sqlx::query("delete from ynab_payees where user_id = $1 and ynab_id = $2")
            .bind(user)
            .bind(ynab_id)
            .execute(&mut *conn)
            .await?;
        if result.rows_affected() > 0 {
            stats.payees_deleted += 1;
        }
    }
    Ok(stats)
}
