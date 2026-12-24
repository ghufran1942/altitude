//! Category group and category mapping (pure). Empty until a later step.

use crate::ynab::{model::Known, wire::PlanDetail};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CategoryChanges {
    pub rounded: u32,
}

pub fn map_categories(_plan: &PlanDetail, _known: &Known, _full: bool) -> CategoryChanges {
    Default::default()
}
