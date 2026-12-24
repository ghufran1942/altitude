//! Transaction and payee mapping (pure). Empty until a later step.

use crate::ynab::{model::Known, wire::PlanDetail};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransactionChanges {
    pub rounded: u32,
}

pub fn map_transactions(_plan: &PlanDetail, _known: &Known) -> TransactionChanges {
    Default::default()
}
