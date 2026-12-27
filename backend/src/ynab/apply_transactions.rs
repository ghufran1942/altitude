//! Transaction and payee apply (effectful). Writes on the run's connection (ST-26).

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply::{link_get, link_set};
use crate::ynab::map_transactions::{TransactionChanges, TransactionRecord};
use crate::ynab::model::LinkKind;

/// Transaction and payee counts of one sync run. A stored report without a counter reads it as 0
/// (R-159, D-47).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransactionStats {
    /// Transaction records written, new or updated.
    pub upserted: u32,
    /// Transaction records not written because their account has no link (R-075, D-33).
    pub skipped: u32,
    /// Payee records written, changed or not.
    pub payees_upserted: u32,
    /// Payee rows removed; a delete of an unknown payee is not counted.
    pub payees_deleted: u32,
}

/// The Altitude ids that a transaction record refers to, found through links.
struct LinkedIds {
    account: Uuid,
    transfer_account: Option<Uuid>,
    envelope: Option<Uuid>,
}

/// Writes the payee records to the `ynab_payees` cache and removes the deleted ones (R-080, D-3,
/// D-32), then inserts or updates each transaction record through its link (R-074, D-19).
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
    for record in &changes.upserts {
        match linked_ids(&mut *conn, user, record).await? {
            Some(ids) => {
                upsert(&mut *conn, user, record, &ids).await?;
                stats.upserted += 1;
            }
            None => stats.skipped += 1,
        }
    }
    Ok(stats)
}

/// Resolves the ids of a record; `None` when its account has no link (R-075). A transfer account
/// or category without a link gives no id (R-074, D-33).
async fn linked_ids(
    conn: &mut PgConnection,
    user: Uuid,
    record: &TransactionRecord,
) -> Result<Option<LinkedIds>, sqlx::Error> {
    let account = link_get(&mut *conn, user, LinkKind::Account, &record.account_ynab_id).await?;
    let Some(account) = account else {
        return Ok(None);
    };
    let transfer_account = match &record.transfer_account_ynab_id {
        Some(ynab_id) => link_get(&mut *conn, user, LinkKind::Account, ynab_id).await?,
        None => None,
    };
    let envelope = match &record.category_ynab_id {
        Some(ynab_id) => link_get(&mut *conn, user, LinkKind::Category, ynab_id).await?,
        None => None,
    };
    Ok(Some(LinkedIds {
        account,
        transfer_account,
        envelope,
    }))
}

/// Updates the linked row, or inserts one when there is no link or its row is gone (D-19). The
/// link is written in both cases, because the payee id can change (D-3).
async fn upsert(
    conn: &mut PgConnection,
    user: Uuid,
    record: &TransactionRecord,
    ids: &LinkedIds,
) -> Result<(), sqlx::Error> {
    let linked = link_get(&mut *conn, user, LinkKind::Transaction, &record.ynab_id).await?;
    let updated = match linked {
        Some(id) => update(&mut *conn, user, id, record, ids).await?,
        None => None,
    };
    let id = match updated {
        Some(id) => id,
        None => insert(&mut *conn, user, record, ids).await?,
    };
    link_set(
        &mut *conn,
        user,
        LinkKind::Transaction,
        &record.ynab_id,
        id,
        record.payee_ynab_id.as_deref(),
    )
    .await
}

/// Updates the YNAB fields of a row and returns its id; `None` when the row no longer exists.
/// `import_hash` stays (D-19).
async fn update(
    conn: &mut PgConnection,
    user: Uuid,
    id: Uuid,
    record: &TransactionRecord,
    ids: &LinkedIds,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "update transactions set account_id = $3, date = $4, amount_cents = $5, payee = $6, \
         note = $7, envelope_id = $8, transfer_account_id = $9, kind = $10, cleared = $11 \
         where id = $1 and user_id = $2 returning id",
    )
    .bind(id)
    .bind(user)
    .bind(ids.account)
    .bind(record.date)
    .bind(record.amount_cents)
    .bind(&record.payee)
    .bind(&record.note)
    .bind(ids.envelope)
    .bind(ids.transfer_account)
    .bind(record.kind.as_str())
    .bind(record.cleared)
    .fetch_optional(&mut *conn)
    .await
}

/// Inserts a row and returns its id.
async fn insert(
    conn: &mut PgConnection,
    user: Uuid,
    record: &TransactionRecord,
    ids: &LinkedIds,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "insert into transactions (user_id, account_id, date, amount_cents, payee, note, \
         envelope_id, transfer_account_id, kind, cleared) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) returning id",
    )
    .bind(user)
    .bind(ids.account)
    .bind(record.date)
    .bind(record.amount_cents)
    .bind(&record.payee)
    .bind(&record.note)
    .bind(ids.envelope)
    .bind(ids.transfer_account)
    .bind(record.kind.as_str())
    .bind(record.cleared)
    .fetch_one(&mut *conn)
    .await
}
