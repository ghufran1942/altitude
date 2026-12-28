//! Budget: accounts, category groups, envelopes, transactions, allocations and
//! the paycheck template.
//!
//! Every query is limited to the signed-in user (`user_id = $1`). The
//! composite foreign keys in the schema also stop a row from pointing at
//! another user's account, envelope or category group: such a request gets 400.
//!
//! Update bodies are partial. A field that is absent keeps its value. For a
//! column that can be null, an explicit `null` clears it.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Months, NaiveDate, Utc};
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// Absent field: `None`. Field set to null: `Some(None)`.
fn nullable<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

const IMPORT_MAX_ROWS: usize = 1000;
const HASHES_MAX: usize = 5000;
const SPLIT_MIN_PARTS: usize = 2;
const SPLIT_MAX_PARTS: usize = 100;

/* ---------------- accounts ---------------- */

#[derive(Serialize, sqlx::FromRow)]
pub struct Account {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub kind: String,
    pub on_budget: bool,
    pub archived: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct NewAccount {
    pub name: String,
    pub kind: Option<String>,
    pub on_budget: Option<bool>,
    pub archived: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Deserialize)]
pub struct AccountPatch {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub on_budget: Option<bool>,
    pub archived: Option<bool>,
    pub sort_order: Option<i32>,
}

pub async fn list_accounts(
    State(s): State<AppState>,
    u: AuthUser,
) -> ApiResult<Json<Vec<Account>>> {
    let rows =
        sqlx::query_as("select * from accounts where user_id = $1 order by sort_order, created_at")
            .bind(u.id)
            .fetch_all(&s.pool)
            .await?;
    Ok(Json(rows))
}

pub async fn create_account(
    State(s): State<AppState>,
    u: AuthUser,
    Json(a): Json<NewAccount>,
) -> ApiResult<(StatusCode, Json<Account>)> {
    let row = sqlx::query_as(
        "insert into accounts (user_id, name, kind, on_budget, archived, sort_order)
         values ($1, $2, coalesce($3, 'checking'), coalesce($4, true), coalesce($5, false), coalesce($6, 0))
         returning *",
    )
    .bind(u.id)
    .bind(a.name)
    .bind(a.kind)
    .bind(a.on_budget)
    .bind(a.archived)
    .bind(a.sort_order)
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn update_account(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
    Json(p): Json<AccountPatch>,
) -> ApiResult<Json<Account>> {
    let row = sqlx::query_as(
        "update accounts set
           name = coalesce($3, name),
           kind = coalesce($4, kind),
           on_budget = coalesce($5, on_budget),
           archived = coalesce($6, archived),
           sort_order = coalesce($7, sort_order)
         where user_id = $1 and id = $2
         returning *",
    )
    .bind(u.id)
    .bind(id)
    .bind(p.name)
    .bind(p.kind)
    .bind(p.on_budget)
    .bind(p.archived)
    .bind(p.sort_order)
    .fetch_optional(&s.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(row))
}

/// Remove every transaction booked on one account, so a bad import can be
/// done again. Transfers from other accounts that point at it stay.
pub async fn delete_account_transactions(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    let n = sqlx::query("delete from transactions where user_id = $1 and account_id = $2")
        .bind(u.id)
        .bind(id)
        .execute(&s.pool)
        .await?
        .rows_affected();
    Ok(Json(json!({ "deleted": n })))
}

/* ---------------- category groups ---------------- */

#[derive(Serialize, sqlx::FromRow)]
pub struct CategoryGroup {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub sort_order: i32,
    pub archived: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct NewCategoryGroup {
    pub name: String,
    pub sort_order: Option<i32>,
    pub archived: Option<bool>,
}

#[derive(Deserialize)]
pub struct CategoryGroupPatch {
    pub name: Option<String>,
    pub sort_order: Option<i32>,
    pub archived: Option<bool>,
}

pub async fn list_category_groups(
    State(s): State<AppState>,
    u: AuthUser,
) -> ApiResult<Json<Vec<CategoryGroup>>> {
    let rows = sqlx::query_as(
        "select * from category_groups where user_id = $1 order by sort_order, created_at",
    )
    .bind(u.id)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

pub async fn create_category_group(
    State(s): State<AppState>,
    u: AuthUser,
    Json(g): Json<NewCategoryGroup>,
) -> ApiResult<(StatusCode, Json<CategoryGroup>)> {
    let row = sqlx::query_as(
        "insert into category_groups (user_id, name, sort_order, archived)
         values ($1, $2, coalesce($3, 0), coalesce($4, false))
         returning *",
    )
    .bind(u.id)
    .bind(g.name)
    .bind(g.sort_order)
    .bind(g.archived)
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn update_category_group(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
    Json(p): Json<CategoryGroupPatch>,
) -> ApiResult<Json<CategoryGroup>> {
    let row = sqlx::query_as(
        "update category_groups set
           name = coalesce($3, name),
           sort_order = coalesce($4, sort_order),
           archived = coalesce($5, archived)
         where user_id = $1 and id = $2
         returning *",
    )
    .bind(u.id)
    .bind(id)
    .bind(p.name)
    .bind(p.sort_order)
    .bind(p.archived)
    .fetch_optional(&s.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(row))
}

/* ---------------- envelopes ---------------- */

#[derive(Serialize, sqlx::FromRow)]
pub struct Envelope {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub icon: Option<String>,
    pub kind: String,
    pub linked_account_id: Option<Uuid>,
    pub sort_order: i32,
    pub archived: bool,
    pub limit_cents: Option<i64>,
    pub group_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct NewEnvelope {
    pub name: String,
    pub icon: Option<String>,
    pub kind: Option<String>,
    pub linked_account_id: Option<Uuid>,
    pub sort_order: Option<i32>,
    pub archived: Option<bool>,
    pub limit_cents: Option<i64>,
    pub group_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct EnvelopePatch {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub icon: Option<Option<String>>,
    pub kind: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub linked_account_id: Option<Option<Uuid>>,
    pub sort_order: Option<i32>,
    pub archived: Option<bool>,
    #[serde(default, deserialize_with = "nullable")]
    pub limit_cents: Option<Option<i64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub group_id: Option<Option<Uuid>>,
}

pub async fn list_envelopes(
    State(s): State<AppState>,
    u: AuthUser,
) -> ApiResult<Json<Vec<Envelope>>> {
    let rows = sqlx::query_as(
        "select * from envelopes where user_id = $1 order by sort_order, created_at",
    )
    .bind(u.id)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

pub async fn create_envelope(
    State(s): State<AppState>,
    u: AuthUser,
    Json(e): Json<NewEnvelope>,
) -> ApiResult<(StatusCode, Json<Envelope>)> {
    let row = sqlx::query_as(
        "insert into envelopes (user_id, name, icon, kind, linked_account_id, sort_order, archived, limit_cents, group_id)
         values ($1, $2, $3, coalesce($4, 'normal'), $5, coalesce($6, 0), coalesce($7, false), $8, $9)
         returning *",
    )
    .bind(u.id)
    .bind(e.name)
    .bind(e.icon)
    .bind(e.kind)
    .bind(e.linked_account_id)
    .bind(e.sort_order)
    .bind(e.archived)
    .bind(e.limit_cents)
    .bind(e.group_id)
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn update_envelope(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
    Json(p): Json<EnvelopePatch>,
) -> ApiResult<Json<Envelope>> {
    let row = sqlx::query_as(
        "update envelopes set
           name = coalesce($3, name),
           icon = case when $4 then $5 else icon end,
           kind = coalesce($6, kind),
           linked_account_id = case when $7 then $8 else linked_account_id end,
           sort_order = coalesce($9, sort_order),
           archived = coalesce($10, archived),
           limit_cents = case when $11 then $12 else limit_cents end,
           group_id = case when $13 then $14 else group_id end
         where user_id = $1 and id = $2
         returning *",
    )
    .bind(u.id)
    .bind(id)
    .bind(p.name)
    .bind(p.icon.is_some())
    .bind(p.icon.flatten())
    .bind(p.kind)
    .bind(p.linked_account_id.is_some())
    .bind(p.linked_account_id.flatten())
    .bind(p.sort_order)
    .bind(p.archived)
    .bind(p.limit_cents.is_some())
    .bind(p.limit_cents.flatten())
    .bind(p.group_id.is_some())
    .bind(p.group_id.flatten())
    .fetch_optional(&s.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(row))
}

/* ---------------- transactions ---------------- */

/// One part of a split transaction.
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct SplitPart {
    pub id: Uuid,
    pub amount_cents: i64,
    pub envelope_id: Option<Uuid>,
    pub transfer_account_id: Option<Uuid>,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub sort_order: i32,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Transaction {
    pub id: Uuid,
    pub user_id: Uuid,
    pub account_id: Uuid,
    pub date: NaiveDate,
    pub amount_cents: i64,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub envelope_id: Option<Uuid>,
    pub transfer_account_id: Option<Uuid>,
    pub kind: String,
    pub cleared: bool,
    pub import_hash: Option<String>,
    pub created_at: DateTime<Utc>,
    /// Empty when the transaction is not split.
    #[sqlx(json)]
    pub splits: Vec<SplitPart>,
}

/// The columns of a `Transaction`, for a `select` or a `returning` on
/// `transactions`.
const TRANSACTION_COLUMNS: &str = "transactions.*,
     coalesce(
       (select json_agg(p order by p.sort_order, p.id)
        from transaction_splits p
        where p.user_id = transactions.user_id and p.transaction_id = transactions.id),
       '[]') as splits";

/// A part in a request body. The server sets the id and the position, so
/// `id` and `sort_order` in the body are ignored.
#[derive(Deserialize)]
pub struct NewSplitPart {
    pub amount_cents: i64,
    pub envelope_id: Option<Uuid>,
    pub transfer_account_id: Option<Uuid>,
    pub payee: Option<String>,
    pub note: Option<String>,
}

/// `S` is the type of `splits`: the parts on create, `IgnoredAny` on import,
/// where a value of any type is accepted and not used.
#[derive(Deserialize)]
pub struct NewTransaction<S> {
    pub account_id: Uuid,
    pub date: NaiveDate,
    pub amount_cents: i64,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub envelope_id: Option<Uuid>,
    pub transfer_account_id: Option<Uuid>,
    pub kind: Option<String>,
    pub cleared: Option<bool>,
    pub import_hash: Option<String>,
    pub splits: Option<S>,
}

#[derive(Deserialize)]
pub struct TransactionPatch {
    pub account_id: Option<Uuid>,
    pub date: Option<NaiveDate>,
    pub amount_cents: Option<i64>,
    #[serde(default, deserialize_with = "nullable")]
    pub payee: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub note: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub envelope_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "nullable")]
    pub transfer_account_id: Option<Option<Uuid>>,
    pub kind: Option<String>,
    pub cleared: Option<bool>,
    #[serde(default, deserialize_with = "nullable")]
    pub import_hash: Option<Option<String>>,
    /// Absent: the parts stay. Null or empty: the parts are removed.
    #[serde(default, deserialize_with = "nullable")]
    pub splits: Option<Option<Vec<NewSplitPart>>>,
}

/// Exactly one filter:
/// * `month=YYYY-MM`: the transactions in that month, newest first.
/// * `kind=starting`: every starting-balance row.
/// * `account_id=<uuid>&through=YYYY-MM-DD`: every row that moves the
///   account on or before the date, both ends of a transfer included, also
///   when the transfer is one part of a split row.
#[derive(Deserialize)]
pub struct TransactionFilter {
    pub month: Option<String>,
    pub kind: Option<String>,
    pub account_id: Option<Uuid>,
    pub through: Option<NaiveDate>,
}

fn month_range(month: &str) -> ApiResult<(NaiveDate, NaiveDate)> {
    let bad = || ApiError::BadRequest("month must be YYYY-MM".into());
    if month.len() != 7 {
        return Err(bad());
    }
    let start = NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d").map_err(|_| bad())?;
    let end = start.checked_add_months(Months::new(1)).ok_or_else(bad)?;
    Ok((start, end))
}

pub async fn list_transactions(
    State(s): State<AppState>,
    u: AuthUser,
    Query(f): Query<TransactionFilter>,
) -> ApiResult<Json<Vec<Transaction>>> {
    let rows = match f {
        TransactionFilter {
            month: Some(m),
            kind: None,
            account_id: None,
            through: None,
        } => {
            let (start, end) = month_range(&m)?;
            let sql = format!(
                "select {TRANSACTION_COLUMNS} from transactions
                 where user_id = $1 and date >= $2 and date < $3
                 order by date desc, created_at desc"
            );
            sqlx::query_as(&sql)
                .bind(u.id)
                .bind(start)
                .bind(end)
                .fetch_all(&s.pool)
                .await?
        }
        TransactionFilter {
            month: None,
            kind: Some(k),
            account_id: None,
            through: None,
        } if k == "starting" => {
            let sql = format!(
                "select {TRANSACTION_COLUMNS} from transactions
                 where user_id = $1 and kind = 'starting'"
            );
            sqlx::query_as(&sql).bind(u.id).fetch_all(&s.pool).await?
        }
        TransactionFilter {
            month: None,
            kind: None,
            account_id: Some(a),
            through: Some(d),
        } => {
            let sql = format!(
                "select {TRANSACTION_COLUMNS} from transactions
                 where user_id = $1 and date <= $3
                   and (account_id = $2 or transfer_account_id = $2
                        or exists (
                          select 1 from transaction_splits p
                          where p.user_id = $1
                            and p.transaction_id = transactions.id
                            and p.transfer_account_id = $2))"
            );
            sqlx::query_as(&sql)
                .bind(u.id)
                .bind(a)
                .bind(d)
                .fetch_all(&s.pool)
                .await?
        }
        _ => {
            return Err(ApiError::BadRequest(
                "give month, or kind=starting, or account_id and through".into(),
            ))
        }
    };
    Ok(Json(rows))
}

const INSERT_TRANSACTION: &str = "insert into transactions
       (user_id, account_id, date, amount_cents, payee, note, envelope_id,
        transfer_account_id, kind, cleared, import_hash)
     values ($1, $2, $3, $4, $5, $6, $7, $8, coalesce($9, 'normal'), coalesce($10, false), $11)";

fn bind_new<'q, S>(
    q: sqlx::query::QueryAs<'q, sqlx::Postgres, Transaction, sqlx::postgres::PgArguments>,
    user: Uuid,
    t: NewTransaction<S>,
) -> sqlx::query::QueryAs<'q, sqlx::Postgres, Transaction, sqlx::postgres::PgArguments> {
    q.bind(user)
        .bind(t.account_id)
        .bind(t.date)
        .bind(t.amount_cents)
        .bind(t.payee)
        .bind(t.note)
        .bind(t.envelope_id)
        .bind(t.transfer_account_id)
        .bind(t.kind)
        .bind(t.cleared)
        .bind(t.import_hash)
}

/// Refuse parts that do not fit their transaction, with the first text that
/// applies. `parts` holds the amount of each part.
fn check_splits(
    parts: &[i64],
    amount_cents: i64,
    envelope_id: Option<Uuid>,
    transfer_account_id: Option<Uuid>,
    kind: &str,
) -> ApiResult<()> {
    // i128: the sum of the largest i64 amounts does not overflow.
    let sum: i128 = parts.iter().copied().map(i128::from).sum();
    let text = if !(SPLIT_MIN_PARTS..=SPLIT_MAX_PARTS).contains(&parts.len()) {
        "a split needs 2 to 100 parts"
    } else if sum != i128::from(amount_cents) {
        "split amounts must add up to amount_cents"
    } else if envelope_id.is_some() {
        "a split transaction cannot have an envelope"
    } else if transfer_account_id.is_some() {
        "a split transaction cannot be a transfer"
    } else if kind != "normal" {
        "a split transaction must be kind normal"
    } else {
        return Ok(());
    };
    Err(ApiError::BadRequest(text.into()))
}

/// Store the parts of a transaction in input order, with new ids and positions
/// from 0.
async fn insert_splits(
    db: &mut sqlx::PgConnection,
    user: Uuid,
    transaction: Uuid,
    parts: Vec<NewSplitPart>,
) -> ApiResult<Vec<SplitPart>> {
    let mut stored = Vec::with_capacity(parts.len());
    for (sort_order, part) in (0i32..).zip(parts) {
        let row = sqlx::query_as(
            "insert into transaction_splits
               (user_id, transaction_id, amount_cents, envelope_id,
                transfer_account_id, payee, note, sort_order)
             values ($1, $2, $3, $4, $5, $6, $7, $8)
             returning *",
        )
        .bind(user)
        .bind(transaction)
        .bind(part.amount_cents)
        .bind(part.envelope_id)
        .bind(part.transfer_account_id)
        .bind(part.payee)
        .bind(part.note)
        .bind(sort_order)
        .fetch_one(&mut *db)
        .await?;
        stored.push(row);
    }
    Ok(stored)
}

/// Create a transaction and its split parts, all or nothing. Absent, null or
/// empty `splits`: the transaction is not split.
pub async fn create_transaction(
    State(s): State<AppState>,
    u: AuthUser,
    Json(mut t): Json<NewTransaction<Vec<NewSplitPart>>>,
) -> ApiResult<(StatusCode, Json<Transaction>)> {
    let sql = format!("{INSERT_TRANSACTION} returning {TRANSACTION_COLUMNS}");
    let parts = t.splits.take().unwrap_or_default();
    if !parts.is_empty() {
        let amounts: Vec<i64> = parts.iter().map(|part| part.amount_cents).collect();
        check_splits(
            &amounts,
            t.amount_cents,
            t.envelope_id,
            t.transfer_account_id,
            t.kind.as_deref().unwrap_or("normal"),
        )?;
    }
    let mut tx = s.pool.begin().await?;
    let mut row = bind_new(sqlx::query_as(&sql), u.id, t)
        .fetch_one(&mut *tx)
        .await?;
    row.splits = insert_splits(&mut tx, u.id, row.id, parts).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row)))
}

/// Update a transaction and replace or remove its split parts, all or nothing.
/// New parts must fit the values that the row has after the update. Parts that
/// stay must fit them only when the update sets the amount, envelope, transfer
/// account or kind: a row that lost a part still accepts, for example, a note.
pub async fn update_transaction(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
    Json(p): Json<TransactionPatch>,
) -> ApiResult<Json<Transaction>> {
    let mut tx = s.pool.begin().await?;
    // The lock makes a second update of the row wait, so its statements see the
    // parts that the first update wrote.
    let (amount_cents, envelope_id, transfer_account_id, kind): (
        i64,
        Option<Uuid>,
        Option<Uuid>,
        String,
    ) = sqlx::query_as(
        "select amount_cents, envelope_id, transfer_account_id, kind from transactions
         where user_id = $1 and id = $2
         for update",
    )
    .bind(u.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let new_parts = p.splits.map(Option::unwrap_or_default);
    let sets_checked_field = p.amount_cents.is_some()
        || p.envelope_id.is_some()
        || p.transfer_account_id.is_some()
        || p.kind.is_some();
    // Empty: there are no parts to check.
    let amounts: Vec<i64> = match &new_parts {
        Some(parts) => parts.iter().map(|part| part.amount_cents).collect(),
        None if sets_checked_field => {
            sqlx::query_scalar(
                "select amount_cents from transaction_splits
                 where user_id = $1 and transaction_id = $2",
            )
            .bind(u.id)
            .bind(id)
            .fetch_all(&mut *tx)
            .await?
        }
        None => Vec::new(),
    };
    if !amounts.is_empty() {
        check_splits(
            &amounts,
            p.amount_cents.unwrap_or(amount_cents),
            p.envelope_id.unwrap_or(envelope_id),
            p.transfer_account_id.unwrap_or(transfer_account_id),
            p.kind.as_deref().unwrap_or(&kind),
        )?;
    }
    let sql = format!(
        "update transactions set
           account_id = coalesce($3, account_id),
           date = coalesce($4, date),
           amount_cents = coalesce($5, amount_cents),
           payee = case when $6 then $7 else payee end,
           note = case when $8 then $9 else note end,
           envelope_id = case when $10 then $11 else envelope_id end,
           transfer_account_id = case when $12 then $13 else transfer_account_id end,
           kind = coalesce($14, kind),
           cleared = coalesce($15, cleared),
           import_hash = case when $16 then $17 else import_hash end
         where user_id = $1 and id = $2
         returning {TRANSACTION_COLUMNS}"
    );
    let mut row: Transaction = sqlx::query_as(&sql)
        .bind(u.id)
        .bind(id)
        .bind(p.account_id)
        .bind(p.date)
        .bind(p.amount_cents)
        .bind(p.payee.is_some())
        .bind(p.payee.flatten())
        .bind(p.note.is_some())
        .bind(p.note.flatten())
        .bind(p.envelope_id.is_some())
        .bind(p.envelope_id.flatten())
        .bind(p.transfer_account_id.is_some())
        .bind(p.transfer_account_id.flatten())
        .bind(p.kind)
        .bind(p.cleared)
        .bind(p.import_hash.is_some())
        .bind(p.import_hash.flatten())
        .fetch_one(&mut *tx)
        .await?;
    if let Some(parts) = new_parts {
        sqlx::query("delete from transaction_splits where user_id = $1 and transaction_id = $2")
            .bind(u.id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        row.splits = insert_splits(&mut tx, u.id, id, parts).await?;
    }
    tx.commit().await?;
    Ok(Json(row))
}

pub async fn delete_transaction(
    State(s): State<AppState>,
    u: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let n = sqlx::query("delete from transactions where user_id = $1 and id = $2")
        .bind(u.id)
        .bind(id)
        .execute(&s.pool)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ImportRequest {
    pub rows: Vec<NewTransaction<IgnoredAny>>,
}

/// Insert many rows in one database transaction. A row whose import_hash
/// already exists for the user is skipped, so a re-import is safe. If any
/// row is invalid, nothing is inserted.
pub async fn import_transactions(
    State(s): State<AppState>,
    u: AuthUser,
    Json(r): Json<ImportRequest>,
) -> ApiResult<Json<Value>> {
    if r.rows.len() > IMPORT_MAX_ROWS {
        return Err(ApiError::BadRequest(format!(
            "send at most {IMPORT_MAX_ROWS} rows at a time"
        )));
    }
    let total = r.rows.len();
    let sql = format!(
        "{INSERT_TRANSACTION} on conflict (user_id, import_hash) do nothing
         returning {TRANSACTION_COLUMNS}"
    );
    let mut tx = s.pool.begin().await?;
    let mut inserted = 0usize;
    for row in r.rows {
        if bind_new(sqlx::query_as(&sql), u.id, row)
            .fetch_optional(&mut *tx)
            .await?
            .is_some()
        {
            inserted += 1;
        }
    }
    tx.commit().await?;
    Ok(Json(
        json!({ "inserted": inserted, "skipped": total - inserted }),
    ))
}

#[derive(Deserialize)]
pub struct HashesRequest {
    pub hashes: Vec<String>,
}

/// The given import hashes that already exist for the user.
pub async fn existing_hashes(
    State(s): State<AppState>,
    u: AuthUser,
    Json(r): Json<HashesRequest>,
) -> ApiResult<Json<Value>> {
    if r.hashes.len() > HASHES_MAX {
        return Err(ApiError::BadRequest(format!(
            "send at most {HASHES_MAX} hashes at a time"
        )));
    }
    let found: Vec<String> = sqlx::query_scalar(
        "select import_hash from transactions where user_id = $1 and import_hash = any($2)",
    )
    .bind(u.id)
    .bind(&r.hashes)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(json!({ "hashes": found })))
}

/* ---------------- allocations ---------------- */

#[derive(Serialize, sqlx::FromRow)]
pub struct Allocation {
    pub envelope_id: Uuid,
    pub month: String,
    pub amount_cents: i64,
}

#[derive(Deserialize)]
pub struct AllocationFilter {
    pub month: Option<String>,
}

/// Refuse a month that is not exactly `YYYY-MM`. `month_range` alone also
/// takes a padded or signed month such as `2026- 3` or `+2026-3`.
fn check_month(month: &str) -> ApiResult<()> {
    let (start, _) = month_range(month)?;
    if start.format("%Y-%m").to_string() != month {
        return Err(ApiError::BadRequest("month must be YYYY-MM".into()));
    }
    Ok(())
}

/// The allocations of one month, `month=YYYY-MM`.
pub async fn list_allocations(
    State(s): State<AppState>,
    u: AuthUser,
    Query(f): Query<AllocationFilter>,
) -> ApiResult<Json<Vec<Allocation>>> {
    let month = f.month.unwrap_or_default();
    check_month(&month)?;
    let rows = sqlx::query_as(
        "select envelope_id, month, amount_cents from allocations
         where user_id = $1 and month = $2
         order by envelope_id",
    )
    .bind(u.id)
    .bind(month)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

/* ---------------- totals ---------------- */

#[derive(Serialize, sqlx::FromRow)]
pub struct MonthlyTotal {
    pub envelope_id: Option<Uuid>,
    pub month: String,
    pub total_cents: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct AccountTotal {
    pub account_id: Uuid,
    pub total_cents: i64,
}

pub async fn monthly_totals(
    State(s): State<AppState>,
    u: AuthUser,
) -> ApiResult<Json<Vec<MonthlyTotal>>> {
    let rows = sqlx::query_as("select * from budget_monthly_totals($1)")
        .bind(u.id)
        .fetch_all(&s.pool)
        .await?;
    Ok(Json(rows))
}

pub async fn account_totals(
    State(s): State<AppState>,
    u: AuthUser,
) -> ApiResult<Json<Vec<AccountTotal>>> {
    let rows = sqlx::query_as("select * from budget_account_totals($1)")
        .bind(u.id)
        .fetch_all(&s.pool)
        .await?;
    Ok(Json(rows))
}

/* ---------------- paycheck ---------------- */

#[derive(Serialize, sqlx::FromRow)]
pub struct Paycheck {
    pub id: Uuid,
    pub user_id: Uuid,
    pub payee: String,
    pub start_date: Option<NaiveDate>,
    pub pay_days: Value,
    pub splits: Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct PaycheckIn {
    pub payee: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub pay_days: Option<Value>,
    pub splits: Option<Value>,
}

/// The user's paycheck template, or null.
pub async fn get_paycheck(
    State(s): State<AppState>,
    u: AuthUser,
) -> ApiResult<Json<Option<Paycheck>>> {
    let row = sqlx::query_as("select * from paychecks where user_id = $1")
        .bind(u.id)
        .fetch_optional(&s.pool)
        .await?;
    Ok(Json(row))
}

/// Create or replace the paycheck template. Absent fields get their defaults.
pub async fn save_paycheck(
    State(s): State<AppState>,
    u: AuthUser,
    Json(p): Json<PaycheckIn>,
) -> ApiResult<Json<Paycheck>> {
    let pay_days = p.pay_days.unwrap_or_else(|| json!([]));
    let splits = p.splits.unwrap_or_else(|| json!([]));
    if !pay_days.is_array() || !splits.is_array() {
        return Err(ApiError::BadRequest(
            "pay_days and splits must be arrays".into(),
        ));
    }
    let payee = p
        .payee
        .filter(|x| !x.trim().is_empty())
        .unwrap_or_else(|| "Paycheck".into());
    let row = sqlx::query_as(
        "insert into paychecks (user_id, payee, start_date, pay_days, splits)
         values ($1, $2, $3, $4, $5)
         on conflict (user_id) do update set
           payee = excluded.payee, start_date = excluded.start_date,
           pay_days = excluded.pay_days, splits = excluded.splits
         returning *",
    )
    .bind(u.id)
    .bind(payee)
    .bind(p.start_date)
    .bind(pay_days)
    .bind(splits)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_range_parses_and_rolls_year() {
        let (a, b) = month_range("2026-12").unwrap();
        assert_eq!(a, NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        assert_eq!(b, NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert!(month_range("2026-1").is_err());
        assert!(month_range("2026-13").is_err());
        assert!(month_range("abcd-ef").is_err());
    }

    #[test]
    fn check_month_refuses_what_month_range_lets_through() {
        assert!(check_month("2026-03").is_ok());
        for month in ["2026- 3", " 2026-3", "+2026-3"] {
            assert!(month_range(month).is_ok(), "{month:?}");
            let refused = check_month(month).unwrap_err();
            assert_eq!(refused.to_string(), "month must be YYYY-MM", "{month:?}");
        }
        assert!(check_month("").is_err());
        assert!(check_month("2026-13").is_err());
    }

    #[test]
    fn patch_tells_absent_from_null() {
        let p: EnvelopePatch = serde_json::from_str(r#"{"limit_cents": null}"#).unwrap();
        assert_eq!(p.limit_cents, Some(None));
        assert_eq!(p.icon, None);
        let p: EnvelopePatch = serde_json::from_str(r#"{"limit_cents": 500}"#).unwrap();
        assert_eq!(p.limit_cents, Some(Some(500)));
    }
}
