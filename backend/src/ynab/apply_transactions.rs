//! Transaction and payee apply (effectful). Writes on the run's connection (ST-26).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply::{link_get, link_set};
use crate::ynab::map_transactions::{
    PairSide, PayeeRecord, SplitRecord, TransactionChanges, TransactionRecord, TxKind,
};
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
    /// Whole transactions that the mapping left out because a split part holds their transfer
    /// (R-057, R-091).
    pub transfer_counterparts: u32,
    /// Split records written, new or updated.
    pub splits_upserted: u32,
    /// Parts removed by a split delete (R-079), because they have no link and the run brings
    /// parts for their row (R-213), or because their row gets a kind other than `normal`
    /// (R-194). A split delete without a link or whose part is gone is not counted, nor is a part
    /// that goes with its row.
    pub splits_deleted: u32,
    /// Split records not written because their parent has no link, no row, or a row of a kind
    /// other than `normal` (R-193, D-58).
    pub splits_skipped: u32,
    /// Linked rows of the user with parts whose sum differs from the amount of the row, counted
    /// in the database after the split upserts, changed by the run or not (R-061, D-27).
    pub split_sum_mismatches: u32,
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
/// a pair does not remove the row of the live side (R-188, D-54). Then come the split deletes
/// (R-079). The split records follow, because their parents can be new in the same run (R-078).
/// Before the first of them is written, the parts without a link of all their parents are deleted
/// (R-213, D-64). Then each payee whose cached name the run changed gets its new name on its
/// linked rows and parts (R-080, R-188); a payee that was not in the cache renames nothing. At
/// the end the split sums that differ from their row are counted (R-061).
pub async fn apply(
    conn: &mut PgConnection,
    user: Uuid,
    changes: &TransactionChanges,
) -> Result<TransactionStats, sqlx::Error> {
    let mut stats = TransactionStats {
        transfer_counterparts: changes.transfer_counterparts,
        ..Default::default()
    };
    let mut renamed_payees = Vec::new();
    for payee in &changes.payees {
        // The upsert overwrites the cached name, so the names are compared before it.
        if cached_name_differs(&mut *conn, user, payee).await? {
            renamed_payees.push(payee);
        }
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
                upsert(&mut *conn, user, record, &ids, &mut stats).await?;
            }
            None => stats.skipped += 1,
        }
    }
    for ynab_id in &changes.split_deletes {
        if delete_split(&mut *conn, user, ynab_id).await? {
            stats.splits_deleted += 1;
        }
    }
    let mut parents = HashSet::new();
    let mut splits_with_parent = Vec::new();
    for split in &changes.splits {
        match split_parent(&mut *conn, user, split).await? {
            Some(parent) => {
                if parents.insert(parent) {
                    stats.splits_deleted += delete_unlinked_parts(&mut *conn, user, parent).await?;
                }
                splits_with_parent.push((split, parent));
            }
            None => stats.splits_skipped += 1,
        }
    }
    for (split, parent) in splits_with_parent {
        upsert_split(&mut *conn, user, split, parent).await?;
        stats.splits_upserted += 1;
    }
    for payee in renamed_payees {
        rename_payee(&mut *conn, user, payee).await?;
    }
    stats.split_sum_mismatches = split_sum_mismatches(&mut *conn, user).await?;
    Ok(stats)
}

/// Whether the cache holds the payee with another name (R-080, D-32); `false` when it does not hold
/// the payee.
async fn cached_name_differs(
    conn: &mut PgConnection,
    user: Uuid,
    payee: &PayeeRecord,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "select exists (select 1 from ynab_payees \
         where user_id = $1 and ynab_id = $2 and name <> $3)",
    )
    .bind(user)
    .bind(&payee.ynab_id)
    .bind(&payee.name)
    .fetch_one(&mut *conn)
    .await
}

/// Writes the name of a payee to each transaction and part whose link has the payee id (R-080,
/// D-32).
async fn rename_payee(
    conn: &mut PgConnection,
    user: Uuid,
    payee: &PayeeRecord,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update transactions set payee = $4 where user_id = $1 and id in \
         (select altitude_id from ynab_links \
         where user_id = $1 and kind = $2 and payee_ynab_id = $3)",
    )
    .bind(user)
    .bind(LinkKind::Transaction.as_str())
    .bind(&payee.ynab_id)
    .bind(&payee.name)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "update transaction_splits set payee = $4 where user_id = $1 and id in \
         (select altitude_id from ynab_links \
         where user_id = $1 and kind = $2 and payee_ynab_id = $3)",
    )
    .bind(user)
    .bind(LinkKind::Subtransaction.as_str())
    .bind(&payee.ynab_id)
    .bind(&payee.name)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Counts the rows of the user with a transaction link and at least one part whose parts' sum
/// differs from the amount of the row (R-061, D-27). A row with two links counts once.
async fn split_sum_mismatches(conn: &mut PgConnection, user: Uuid) -> Result<u32, sqlx::Error> {
    let count: i64 = sqlx::query_scalar(
        "select count(*) from transactions t \
         join (select transaction_id, sum(amount_cents) as total_cents \
         from transaction_splits where user_id = $1 group by transaction_id) p \
         on p.transaction_id = t.id \
         where t.user_id = $1 and t.amount_cents <> p.total_cents \
         and exists (select 1 from ynab_links l \
         where l.user_id = $1 and l.kind = $2 and l.altitude_id = t.id)",
    )
    .bind(user)
    .bind(LinkKind::Transaction.as_str())
    .fetch_one(&mut *conn)
    .await?;
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

/// Deletes a linked row with its parts, the links of its parts and all its transaction links
/// (R-077, D-54); `false` when the row no longer exists. Its parts are not counted.
async fn delete(conn: &mut PgConnection, user: Uuid, id: Uuid) -> Result<bool, sqlx::Error> {
    delete_parts(&mut *conn, user, id).await?;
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

/// Deletes all parts of a row and their links, and returns the number of parts (D-54, D-58). The
/// links go first, because they are found through the parts.
async fn delete_parts(
    conn: &mut PgConnection,
    user: Uuid,
    parent: Uuid,
) -> Result<u32, sqlx::Error> {
    sqlx::query(
        "delete from ynab_links where user_id = $1 and kind = $2 and altitude_id in \
         (select id from transaction_splits where user_id = $1 and transaction_id = $3)",
    )
    .bind(user)
    .bind(LinkKind::Subtransaction.as_str())
    .bind(parent)
    .execute(&mut *conn)
    .await?;
    let result =
        sqlx::query("delete from transaction_splits where user_id = $1 and transaction_id = $2")
            .bind(user)
            .bind(parent)
            .execute(&mut *conn)
            .await?;
    Ok(u32::try_from(result.rows_affected()).unwrap_or(u32::MAX))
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
/// record link to the row; another row of the other id is deleted (R-189, D-54). An existing row
/// that gets a kind other than `normal` loses its parts and their links (R-194, D-58). The links
/// are written in every case, because the payee id can change (D-3). They keep their payee id
/// when the only live side is not the kept one (R-192). Adds what it wrote and deleted to `stats`.
async fn upsert(
    conn: &mut PgConnection,
    user: Uuid,
    record: &TransactionRecord,
    ids: &LinkedIds,
    stats: &mut TransactionStats,
) -> Result<(), sqlx::Error> {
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
    if let (Some(id), TxKind::Transfer | TxKind::Starting) = (updated, record.kind) {
        stats.splits_deleted += delete_parts(&mut *conn, user, id).await?;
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
    if let Some(other) = other {
        if other != id && delete(&mut *conn, user, other).await? {
            stats.deleted += 1;
        }
    }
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
    stats.upserted += 1;
    Ok(())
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

/// The row linked to the parent of a part; `None` when the parent has no link, no row, or a row
/// of a kind other than `normal` (R-193, D-58).
async fn split_parent(
    conn: &mut PgConnection,
    user: Uuid,
    split: &SplitRecord,
) -> Result<Option<Uuid>, sqlx::Error> {
    let linked = link_get(
        &mut *conn,
        user,
        LinkKind::Transaction,
        &split.parent_ynab_id,
    )
    .await?;
    sqlx::query_scalar("select id from transactions where user_id = $1 and id = $2 and kind = $3")
        .bind(user)
        .bind(linked)
        .bind(TxKind::Normal.as_str())
        .fetch_optional(&mut *conn)
        .await
}

/// Deletes the part linked to a YNAB id, and the link (R-079); `false` when there is no link or
/// the part no longer exists. The link of a part that is gone is deleted too (D-72).
async fn delete_split(
    conn: &mut PgConnection,
    user: Uuid,
    ynab_id: &str,
) -> Result<bool, sqlx::Error> {
    let linked = link_get(&mut *conn, user, LinkKind::Subtransaction, ynab_id).await?;
    let Some(id) = linked else {
        return Ok(false);
    };
    let result = sqlx::query("delete from transaction_splits where user_id = $1 and id = $2")
        .bind(user)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("delete from ynab_links where user_id = $1 and kind = $2 and ynab_id = $3")
        .bind(user)
        .bind(LinkKind::Subtransaction.as_str())
        .bind(ynab_id)
        .execute(&mut *conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Deletes the parts of a row that no link names and returns their number (R-213, D-64). An edit
/// in Altitude gives each part a new id (D-65), so the parts of the run would count twice beside
/// them. The links of parts that are gone stay: they tell the mapping that the YNAB id is a split
/// part (D-72, A153).
async fn delete_unlinked_parts(
    conn: &mut PgConnection,
    user: Uuid,
    parent: Uuid,
) -> Result<u32, sqlx::Error> {
    let result = sqlx::query(
        "delete from transaction_splits p where p.user_id = $1 and p.transaction_id = $2 \
         and not exists (select 1 from ynab_links l \
         where l.user_id = $1 and l.kind = $3 and l.altitude_id = p.id)",
    )
    .bind(user)
    .bind(parent)
    .bind(LinkKind::Subtransaction.as_str())
    .execute(&mut *conn)
    .await?;
    Ok(u32::try_from(result.rows_affected()).unwrap_or(u32::MAX))
}

/// Updates the part linked to the record, or inserts one when no link names a part that exists
/// (R-078, D-19), and links it. A category or transfer account without a link gives no id
/// (D-33).
async fn upsert_split(
    conn: &mut PgConnection,
    user: Uuid,
    split: &SplitRecord,
    parent: Uuid,
) -> Result<(), sqlx::Error> {
    let envelope = match &split.category_ynab_id {
        Some(ynab_id) => link_get(&mut *conn, user, LinkKind::Category, ynab_id).await?,
        None => None,
    };
    let transfer_account = match &split.transfer_account_ynab_id {
        Some(ynab_id) => link_get(&mut *conn, user, LinkKind::Account, ynab_id).await?,
        None => None,
    };
    let linked = link_get(&mut *conn, user, LinkKind::Subtransaction, &split.ynab_id).await?;
    // An existing part keeps its `sort_order` (D-56).
    let updated: Option<Uuid> = sqlx::query_scalar(
        "update transaction_splits set transaction_id = $3, amount_cents = $4, \
         envelope_id = $5, transfer_account_id = $6, payee = $7, note = $8 \
         where user_id = $1 and id = $2 returning id",
    )
    .bind(user)
    .bind(linked)
    .bind(parent)
    .bind(split.amount_cents)
    .bind(envelope)
    .bind(transfer_account)
    .bind(&split.payee)
    .bind(&split.note)
    .fetch_optional(&mut *conn)
    .await?;
    let id = match updated {
        Some(id) => id,
        // A new part goes after the parts that its parent has (D-56).
        None => {
            sqlx::query_scalar(
                "insert into transaction_splits (user_id, transaction_id, amount_cents, \
                 envelope_id, transfer_account_id, payee, note, sort_order) \
                 values ($1, $2, $3, $4, $5, $6, $7, \
                 (select coalesce(max(sort_order), -1) + 1 from transaction_splits \
                 where user_id = $1 and transaction_id = $2)) returning id",
            )
            .bind(user)
            .bind(parent)
            .bind(split.amount_cents)
            .bind(envelope)
            .bind(transfer_account)
            .bind(&split.payee)
            .bind(&split.note)
            .fetch_one(&mut *conn)
            .await?
        }
    };
    link_set(
        &mut *conn,
        user,
        LinkKind::Subtransaction,
        &split.ynab_id,
        id,
        split.payee_ynab_id.as_deref(),
    )
    .await
}
