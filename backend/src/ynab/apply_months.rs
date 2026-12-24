//! Month apply (effectful). Empty until a later step.

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::map_months::MonthChanges;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MonthStats {}

pub async fn apply(
    _conn: &mut PgConnection,
    _user: Uuid,
    _changes: &MonthChanges,
) -> Result<MonthStats, sqlx::Error> {
    Ok(Default::default())
}
