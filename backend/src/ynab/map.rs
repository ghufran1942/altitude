//! The change set and `map_plan` (pure).

use crate::ynab::map_accounts::{map_accounts, AccountChanges};
use crate::ynab::map_categories::{map_categories, CategoryChanges};
use crate::ynab::map_months::{map_months, MonthChanges};
use crate::ynab::map_transactions::{map_transactions, TransactionChanges};
use crate::ynab::model::{Known, MapError, SyncMode};
use crate::ynab::{money::check_currency, wire::PlanExport};

/// Everything one plan export changes, keyed by YNAB ids.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeSet {
    pub plan_id: String,
    pub plan_name: String,
    pub server_knowledge: i64,
    pub accounts: AccountChanges,
    pub categories: CategoryChanges,
    pub months: MonthChanges,
    pub transactions: TransactionChanges,
}

impl ChangeSet {
    /// The number of rounded amounts in all areas (R-062).
    pub fn rounded(&self) -> u32 {
        self.accounts.rounded
            + self.categories.rounded
            + self.months.rounded
            + self.transactions.rounded
    }
}

/// Checks the currency, then maps in field order; the first error stops (R-063, D-30).
pub fn map_plan(export: &PlanExport, known: &Known, mode: SyncMode) -> Result<ChangeSet, MapError> {
    let plan = &export.plan;
    let full = mode == SyncMode::Replace;
    check_currency(plan.currency_format.as_ref(), full)?;
    Ok(ChangeSet {
        plan_id: plan.id.clone(),
        plan_name: plan.name.clone(),
        server_knowledge: export.server_knowledge,
        accounts: map_accounts(plan, full),
        categories: map_categories(plan, known, full),
        months: map_months(plan)?,
        transactions: map_transactions(plan, known),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::wire::{CurrencyFormat, PlanExport};

    fn fixture() -> PlanExport {
        let body = include_str!("../../tests/fixtures/ynab/plan_small.json");
        let value: serde_json::Value = serde_json::from_str(body).unwrap();
        serde_json::from_value(value["data"].clone()).unwrap()
    }

    fn format(digits: i32) -> CurrencyFormat {
        CurrencyFormat {
            iso_code: "KWD".to_string(),
            example_format: String::new(),
            decimal_digits: digits,
            decimal_separator: ".".to_string(),
            symbol_first: true,
            group_separator: ",".to_string(),
            currency_symbol: "K".to_string(),
            display_symbol: true,
        }
    }

    // R-063, S3-I85, S3-I77, S3-I78: plan id, name and server knowledge are carried.
    #[test]
    fn map_plan_carries_plan_id_name_and_server_knowledge() {
        let export = fixture();
        let cs = map_plan(&export, &Known::default(), SyncMode::Replace).unwrap();
        assert_eq!(cs.plan_id, "11111111-1111-4111-8111-111111111111");
        assert_eq!(cs.plan_name, "Household");
        assert_eq!(cs.server_knowledge, 42);
        assert_eq!(cs.accounts.records.len(), 1);
        assert_eq!(cs.accounts.records[0].ynab_id, "a1");
        assert_eq!(cs.accounts.records[0].ynab_balance_cents, 12393);
    }

    // R-063, D-30: three decimal digits stop a replace run with the digits error.
    #[test]
    fn map_plan_replace_refuses_three_decimal_digits() {
        let mut export = fixture();
        export.plan.currency_format = Some(format(3));
        let err = map_plan(&export, &Known::default(), SyncMode::Replace).unwrap_err();
        assert_eq!(
            err,
            MapError::CurrencyDigits {
                iso: "KWD".to_string(),
                digits: 3
            }
        );
    }

    // R-063, R-034: delta also refuses three digits; a missing format is refused
    // in replace (CurrencyUnknown) and accepted in delta.
    #[test]
    fn map_plan_missing_format_is_refused_only_in_replace() {
        let mut export = fixture();
        export.plan.currency_format = Some(format(3));
        assert!(matches!(
            map_plan(&export, &Known::default(), SyncMode::Delta),
            Err(MapError::CurrencyDigits { digits: 3, .. })
        ));
        export.plan.currency_format = None;
        assert_eq!(
            map_plan(&export, &Known::default(), SyncMode::Replace).unwrap_err(),
            MapError::CurrencyUnknown
        );
        let cs = map_plan(&export, &Known::default(), SyncMode::Delta).unwrap();
        assert_eq!(cs.plan_name, "Household");
    }

    // R-041: replace gives sort hints, delta gives none.
    #[test]
    fn map_plan_sort_hints_follow_mode() {
        let export = fixture();
        let replace = map_plan(&export, &Known::default(), SyncMode::Replace).unwrap();
        assert_eq!(replace.accounts.records[0].sort_hint, Some(0));
        let delta = map_plan(&export, &Known::default(), SyncMode::Delta).unwrap();
        assert_eq!(delta.accounts.records[0].sort_hint, None);
    }

    // R-062, A11: none makes rounded() 0, one account balance 1, one value in each area 4.
    #[test]
    fn change_set_rounded_sums_areas() {
        let mut export = fixture();
        let clean = map_plan(&export, &Known::default(), SyncMode::Replace).unwrap();
        export.plan.accounts[0].balance = 20005;
        let mut cs = map_plan(&export, &Known::default(), SyncMode::Replace).unwrap();
        assert_eq!((clean.rounded(), cs.rounded()), (0, 1));
        (cs.categories.rounded, cs.months.rounded) = (1, 1);
        cs.transactions.rounded = 1;
        assert_eq!((cs.accounts.rounded, cs.rounded()), (1, 4));
    }

    // R-064, ST-27: equal input gives equal change sets.
    #[test]
    fn map_plan_is_deterministic() {
        let export = fixture();
        let a = map_plan(&export, &Known::default(), SyncMode::Replace).unwrap();
        let b = map_plan(&export, &Known::default(), SyncMode::Replace).unwrap();
        assert_eq!(a, b);
    }
}
