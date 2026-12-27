//! Transaction and payee apply (effectful). Writes on the run's connection (ST-26).

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply::{link_get, link_set};
use crate::ynab::map_transactions::{PairSide, TransactionChanges, TransactionRecord};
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
    /// Transaction rows removed by a delete, or because the transfer of the row is now on another
    /// row (R-189); a delete without a link or whose row is gone is not counted (R-190).
    pub deleted: u32,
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
/// D-32), then applies the transaction deletes (R-077), then inserts or updates each transaction
/// record through its link (R-074, D-19). The deletes come first, so that a delete of one side of
/// a pair does not remove the row of the live side (R-188, D-54).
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
    for ynab_id in &changes.deletes {
        let linked = link_get(&mut *conn, user, LinkKind::Transaction, ynab_id).await?;
        if let Some(id) = linked {
            if delete(&mut *conn, user, id).await? {
                stats.deleted += 1;
            }
        }
    }
    for record in &changes.upserts {
        match linked_ids(&mut *conn, user, record).await? {
            Some(ids) => {
                if upsert(&mut *conn, user, record, &ids).await? {
                    stats.deleted += 1;
                }
                stats.upserted += 1;
            }
            None => stats.skipped += 1,
        }
    }
    Ok(stats)
}

/// Deletes a linked row with its parts, the links of its parts and all its transaction links
/// (R-077, D-54); `false` when the row no longer exists. The part links go first, because the
/// parts that name them go with the row (`on delete cascade`).
async fn delete(conn: &mut PgConnection, user: Uuid, id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "delete from ynab_links where user_id = $1 and kind = $2 and altitude_id in \
         (select id from transaction_splits where user_id = $1 and transaction_id = $3)",
    )
    .bind(user)
    .bind(LinkKind::Subtransaction.as_str())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    let result = sqlx::query("delete from transactions where user_id = $1 and id = $2")
        .bind(user)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("delete from ynab_links where user_id = $1 and kind = $2 and altitude_id = $3")
        .bind(user)
        .bind(LinkKind::Transaction.as_str())
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(result.rows_affected() > 0)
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

/// Updates the row linked to the record's own id, else the row linked to its other id (R-076),
/// or inserts one when neither link names a row that exists (D-19). Then only the ids of the
/// record link to the row; another row of the other id is deleted (R-189, D-54). Returns `true`
/// when it deleted such a row. The links are written in every case, because the payee id can
/// change (D-3). They keep their payee id when the only live side is not the kept one (R-192).
async fn upsert(
    conn: &mut PgConnection,
    user: Uuid,
    record: &TransactionRecord,
    ids: &LinkedIds,
) -> Result<bool, sqlx::Error> {
    let own = link_get(&mut *conn, user, LinkKind::Transaction, &record.ynab_id).await?;
    let other = match &record.other_ynab_id {
        Some(ynab_id) => link_get(&mut *conn, user, LinkKind::Transaction, ynab_id).await?,
        None => None,
    };
    let mut updated = match own {
        Some(id) => update(&mut *conn, user, id, record, ids).await?,
        None => None,
    };
    if let (None, Some(id)) = (updated, other) {
        updated = update(&mut *conn, user, id, record, ids).await?;
    }
    let (id, payee_ynab_id) = match updated {
        Some(id) if record.only_side == Some(PairSide::Other) => {
            (id, link_payee(&mut *conn, user, id).await?)
        }
        Some(id) => (id, record.payee_ynab_id.clone()),
        None => {
            let id = insert(&mut *conn, user, record, ids).await?;
            (id, record.payee_ynab_id.clone())
        }
    };
    let other_deleted = match other {
        Some(other) if other != id => delete(&mut *conn, user, other).await?,
        _ => false,
    };
    delete_other_links(&mut *conn, user, id, record).await?;
    for ynab_id in std::iter::once(&record.ynab_id).chain(&record.other_ynab_id) {
        link_set(
            &mut *conn,
            user,
            LinkKind::Transaction,
            ynab_id,
            id,
            payee_ynab_id.as_deref(),
        )
        .await?;
    }
    Ok(other_deleted)
}

/// The YNAB payee id of a row's transaction links, if any. All links of a row hold the same one.
async fn link_payee(
    conn: &mut PgConnection,
    user: Uuid,
    id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    let payee: Option<Option<String>> = sqlx::query_scalar(
        "select payee_ynab_id from ynab_links \
         where user_id = $1 and kind = $2 and altitude_id = $3 order by ynab_id limit 1",
    )
    .bind(user)
    .bind(LinkKind::Transaction.as_str())
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(payee.flatten())
}

/// Deletes the transaction links of a row whose YNAB id is not one of the record's ids (R-189).
async fn delete_other_links(
    conn: &mut PgConnection,
    user: Uuid,
    id: Uuid,
    record: &TransactionRecord,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "delete from ynab_links where user_id = $1 and kind = $2 and altitude_id = $3 \
         and ynab_id <> $4 and ynab_id is distinct from $5",
    )
    .bind(user)
    .bind(LinkKind::Transaction.as_str())
    .bind(id)
    .bind(&record.ynab_id)
    .bind(&record.other_ynab_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Whether an existing row takes the category of the record, also none (R-191, D-57). When only
/// one side of a pair is live, only a side on an on-budget account tells the category.
async fn takes_category(
    conn: &mut PgConnection,
    user: Uuid,
    record: &TransactionRecord,
    ids: &LinkedIds,
) -> Result<bool, sqlx::Error> {
    let side_account = match record.only_side {
        None => return Ok(true),
        Some(PairSide::Kept) => Some(ids.account),
        Some(PairSide::Other) => ids.transfer_account,
    };
    let on_budget: Option<bool> =
        sqlx::query_scalar("select on_budget from accounts where user_id = $1 and id = $2")
            .bind(user)
            .bind(side_account)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(on_budget == Some(true))
}

/// Updates the YNAB fields of a row and returns its id; `None` when the row no longer exists.
/// `import_hash` stays (D-19). The values that the only live side of a pair does not carry stay
/// too: the envelope (R-191), and the payee, note and cleared flag of the kept side (R-192).
async fn update(
    conn: &mut PgConnection,
    user: Uuid,
    id: Uuid,
    record: &TransactionRecord,
    ids: &LinkedIds,
) -> Result<Option<Uuid>, sqlx::Error> {
    let takes_category = takes_category(&mut *conn, user, record, ids).await?;
    let takes_details = record.only_side != Some(PairSide::Other);
    sqlx::query_scalar(
        "update transactions set account_id = $3, date = $4, amount_cents = $5, \
         payee = case when $13 then $6 else payee end, \
         note = case when $13 then $7 else note end, \
         envelope_id = case when $12 then $8 else envelope_id end, \
         transfer_account_id = $9, kind = $10, \
         cleared = case when $13 then $11 else cleared end \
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
    .bind(takes_category)
    .bind(takes_details)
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
