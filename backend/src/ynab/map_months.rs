//! Month allocation mapping (pure). Empty until a later step.

use crate::ynab::{model::MapError, wire::PlanDetail};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MonthChanges {
    pub rounded: u32,
}

pub fn map_months(_plan: &PlanDetail) -> Result<MonthChanges, MapError> {
    Ok(Default::default())
}
