//! Apply a change set to the database (effectful).
//!
//! Every function takes the one connection of the sync run; only `sync.rs` opens and commits
//! the transaction (ST-26). Every statement is limited by `user_id` (ST-25).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::apply_accounts::{self, AccountStats};
use crate::ynab::apply_categories::{self, CategoryStats};
use crate::ynab::apply_months::{self, MonthStats};
use crate::ynab::apply_transactions::{self, TransactionStats};
use crate::ynab::map::ChangeSet;
use crate::ynab::map_accounts::AccountKind;
use crate::ynab::map_categories::EnvelopeKind;
use crate::ynab::model::{Known, LinkKind};

/// The counts of each area of one apply.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApplyStats {
    pub accounts: AccountStats,
    pub categories: CategoryStats,
    pub months: MonthStats,
    pub transactions: TransactionStats,
}

/// Applies the change set in area order: accounts, categories, months, transactions.
pub async fn apply(
    conn: &mut PgConnection,
    user: Uuid,
    cs: &ChangeSet,
) -> Result<ApplyStats, sqlx::Error> {
    let accounts = apply_accounts::apply(&mut *conn, user, &cs.accounts).await?;
    let categories = apply_categories::apply(&mut *conn, user, &cs.categories).await?;
    let months = apply_months::apply(&mut *conn, user, &cs.months).await?;
    let transactions = apply_transactions::apply(&mut *conn, user, &cs.transactions).await?;
    Ok(ApplyStats {
        accounts,
        categories,
        months,
        transactions,
    })
}

/// State from earlier syncs: payee names, linked subtransaction ids, linked credit accounts by
/// name, and the linked account of each linked payment envelope (R-066, D-55).
pub async fn load_known(conn: &mut PgConnection, user: Uuid) -> Result<Known, sqlx::Error> {
    let payees: Vec<(String, String)> =
        sqlx::query_as("select ynab_id, name from ynab_payees where user_id = $1")
            .bind(user)
            .fetch_all(&mut *conn)
            .await?;

    let subtransaction_ids: Vec<String> =
        sqlx::query_scalar("select ynab_id from ynab_links where user_id = $1 and kind = $2")
            .bind(user)
            .bind(LinkKind::Subtransaction.as_str())
            .fetch_all(&mut *conn)
            .await?;

    let credit_accounts: Vec<(String, String)> = sqlx::query_as(
        "select a.name, l.ynab_id from ynab_links l \
         join accounts a on a.id = l.altitude_id and a.user_id = l.user_id \
         where l.user_id = $1 and l.kind = $2 and a.kind = $3",
    )
    .bind(user)
    .bind(LinkKind::Account.as_str())
    .bind(AccountKind::Credit.as_str())
    .fetch_all(&mut *conn)
    .await?;

    let payment_categories: Vec<(String, String)> = sqlx::query_as(
        "select c.ynab_id, a.ynab_id from envelopes e \
         join ynab_links c on c.altitude_id = e.id and c.user_id = e.user_id and c.kind = $2 \
         join ynab_links a on a.altitude_id = e.linked_account_id and a.user_id = e.user_id \
              and a.kind = $3 \
         where e.user_id = $1 and e.kind = $4",
    )
    .bind(user)
    .bind(LinkKind::Category.as_str())
    .bind(LinkKind::Account.as_str())
    .bind(EnvelopeKind::Payment.as_str())
    .fetch_all(&mut *conn)
    .await?;

    Ok(Known {
        payees: payees.into_iter().collect::<HashMap<_, _>>(),
        subtransaction_ids: subtransaction_ids.into_iter().collect::<HashSet<_>>(),
        credit_accounts: credit_accounts.into_iter().collect::<HashMap<_, _>>(),
        payment_categories: payment_categories.into_iter().collect::<HashMap<_, _>>(),
    })
}

/// Delete the user's transactions, allocations, envelopes, accounts, YNAB links and YNAB payees
/// before a replace sync, in foreign key order. Step S09 adds the category groups and the reset
/// of `paychecks.splits`, which complete R-065 and D-6.
pub async fn replace_all(conn: &mut PgConnection, user: Uuid) -> Result<(), sqlx::Error> {
    let statements = [
        "delete from transactions where user_id = $1",
        "delete from allocations where user_id = $1",
        "delete from envelopes where user_id = $1",
        "delete from accounts where user_id = $1",
        "delete from ynab_links where user_id = $1",
        "delete from ynab_payees where user_id = $1",
    ];
    for sql in statements {
        sqlx::query(sql).bind(user).execute(&mut *conn).await?;
    }
    Ok(())
}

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
