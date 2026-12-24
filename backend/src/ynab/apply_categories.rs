//! Category apply (effectful). Empty until a later step.

use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ynab::map_categories::CategoryChanges;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CategoryStats {}

pub async fn apply(
    _conn: &mut PgConnection,
    _user: Uuid,
    _changes: &CategoryChanges,
) -> Result<CategoryStats, sqlx::Error> {
    Ok(Default::default())
}
