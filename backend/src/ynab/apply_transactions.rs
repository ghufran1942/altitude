//! Transaction apply (effectful). Empty until a later step.

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::map_transactions::TransactionChanges;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TransactionStats {}

pub async fn apply(
    _conn: &mut PgConnection,
    _user: Uuid,
    _changes: &TransactionChanges,
) -> Result<TransactionStats, sqlx::Error> {
    Ok(Default::default())
}
