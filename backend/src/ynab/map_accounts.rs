//! Account mapping (pure).

use crate::ynab::{model::SyncMode, money::cents_from_milliunits, wire::PlanDetail};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKind {
    Checking,
    Savings,
    Cash,
    Credit,
}

impl AccountKind {
    /// The `accounts.kind` value of this kind (R-157, D-39).
    pub fn as_str(self) -> &'static str {
        match self {
            AccountKind::Checking => "checking",
            AccountKind::Savings => "savings",
            AccountKind::Cash => "cash",
            AccountKind::Credit => "credit",
        }
    }
}

/// One YNAB account. `sort_hint`: export index in replace mode, `None` in delta (D-18).
#[derive(Debug, Clone, PartialEq)]
pub struct AccountRecord {
    pub ynab_id: String,
    pub name: String,
    pub kind: AccountKind,
    pub on_budget: bool,
    pub archived: bool,
    pub ynab_balance_cents: i64,
    pub sort_hint: Option<i32>,
}

/// `unknown_types`: types D-35 does not name, each once, sorted (R-038).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AccountChanges {
    pub records: Vec<AccountRecord>,
    pub unknown_types: Vec<String>,
    pub rounded: u32,
}

/// Maps the plan's accounts (R-037 to R-041, D-35).
pub fn map_accounts(plan: &PlanDetail, mode: SyncMode) -> AccountChanges {
    let mut changes = AccountChanges::default();
    let mut unknown = BTreeSet::new();
    let replace = mode == SyncMode::Replace;
    for (index, account) in plan.accounts.iter().enumerate() {
        let (cents, rounded) = cents_from_milliunits(account.balance);
        if rounded {
            changes.rounded += 1;
        }
        let kind = match account.r#type.as_str() {
            "checking" => AccountKind::Checking,
            "savings" | "otherAsset" => AccountKind::Savings,
            "cash" => AccountKind::Cash,
            "creditCard" | "lineOfCredit" | "otherLiability" | "mortgage" | "autoLoan"
            | "studentLoan" | "personalLoan" | "medicalDebt" | "otherDebt" => AccountKind::Credit,
            other => {
                unknown.insert(other.to_string());
                AccountKind::Checking
            }
        };
        changes.records.push(AccountRecord {
            ynab_id: account.id.clone(),
            name: account.name.clone(),
            kind,
            on_budget: account.on_budget,
            archived: account.closed || account.deleted,
            ynab_balance_cents: cents,
            sort_hint: replace.then_some(i32::try_from(index).unwrap_or(i32::MAX)),
        });
    }
    changes.unknown_types = unknown.into_iter().collect();
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::model::SyncMode;
    use crate::ynab::wire::{Account, PlanDetail};

    fn account(id: &str, kind: &str) -> Account {
        Account {
            id: id.to_string(),
            name: format!("name-{id}"),
            r#type: kind.to_string(),
            on_budget: true,
            closed: false,
            balance: 0,
            cleared_balance: 0,
            uncleared_balance: 0,
            transfer_payee_id: None,
            deleted: false,
        }
    }

    fn plan(accounts: Vec<Account>) -> PlanDetail {
        PlanDetail {
            id: "p".to_string(),
            name: "P".to_string(),
            currency_format: None,
            accounts,
            payees: vec![],
            category_groups: vec![],
            categories: vec![],
            months: vec![],
            transactions: vec![],
            subtransactions: vec![],
        }
    }

    fn kind_of(kind: &str) -> AccountKind {
        let out = map_accounts(&plan(vec![account("a", kind)]), SyncMode::Replace);
        assert_eq!(out.records.len(), 1);
        out.records[0].kind
    }

    // R-037, D-35, S3-I106, S3-I136: types that keep their name.
    #[test]
    fn map_accounts_keeps_checking_savings_cash() {
        assert_eq!(kind_of("checking"), AccountKind::Checking);
        assert_eq!(kind_of("savings"), AccountKind::Savings);
        assert_eq!(kind_of("cash"), AccountKind::Cash);
    }

    // R-037: liability types map to credit.
    #[test]
    fn map_accounts_maps_liabilities_to_credit() {
        for t in [
            "creditCard",
            "lineOfCredit",
            "otherLiability",
            "mortgage",
            "autoLoan",
            "studentLoan",
            "personalLoan",
            "medicalDebt",
            "otherDebt",
        ] {
            assert_eq!(kind_of(t), AccountKind::Credit, "{t}");
        }
    }

    // R-037: otherAsset -> savings, spaceship -> checking.
    #[test]
    fn map_accounts_maps_other_asset_and_spaceship() {
        assert_eq!(kind_of("otherAsset"), AccountKind::Savings);
        assert_eq!(kind_of("spaceship"), AccountKind::Checking);
    }

    // R-038, D-35: each unknown type once, sorted; known types are not listed.
    #[test]
    fn map_accounts_lists_unknown_types_once_sorted() {
        let p = plan(vec![
            account("a", "zeta"),
            account("b", "alpha"),
            account("c", "zeta"),
            account("d", "checking"),
        ]);
        let out = map_accounts(&p, SyncMode::Replace);
        assert_eq!(out.unknown_types, vec!["alpha", "zeta"]);
        let none = map_accounts(&plan(vec![account("a", "cash")]), SyncMode::Replace);
        assert!(none.unknown_types.is_empty());
    }

    // R-039, A13, S3-I105, S3-I107, S3-I108, S3-I121: name, on_budget, archived.
    #[test]
    fn map_accounts_archived_is_closed_or_deleted() {
        let mut deleted = account("a", "checking");
        deleted.deleted = true;
        let mut closed = account("b", "checking");
        closed.closed = true;
        let mut tracking = account("c", "checking");
        tracking.on_budget = false;
        let open = account("d", "checking");
        let out = map_accounts(
            &plan(vec![deleted, closed, tracking, open]),
            SyncMode::Replace,
        );
        let archived: Vec<bool> = out.records.iter().map(|r| r.archived).collect();
        assert_eq!(archived, vec![true, true, false, false]);
        let on_budget: Vec<bool> = out.records.iter().map(|r| r.on_budget).collect();
        assert_eq!(on_budget, vec![true, true, false, true]);
        assert_eq!(out.records[2].name, "name-c");
        assert_eq!(out.records[2].ynab_id, "c");
    }

    // R-040, A20, S3-I110: 20005 milliunits -> 2001 cents, one rounding.
    #[test]
    fn map_accounts_carries_balance_cents_and_counts_rounding() {
        let mut a = account("a", "checking");
        a.balance = 20005;
        let mut b = account("b", "checking");
        b.balance = -123930;
        let out = map_accounts(&plan(vec![a, b]), SyncMode::Replace);
        assert_eq!(out.records[0].ynab_balance_cents, 2001);
        assert_eq!(out.records[1].ynab_balance_cents, -12393);
        assert_eq!(out.rounded, 1);
    }

    // R-041, D-18: replace carries the array index, delta carries none.
    #[test]
    fn map_accounts_sort_hint_is_index_in_replace_and_none_in_delta() {
        let p = plan(vec![account("a", "cash"), account("b", "cash")]);
        let replace = map_accounts(&p, SyncMode::Replace);
        assert_eq!(replace.records[0].sort_hint, Some(0));
        assert_eq!(replace.records[1].sort_hint, Some(1));
        let delta = map_accounts(&p, SyncMode::Delta);
        assert_eq!(delta.records[0].sort_hint, None);
        assert_eq!(delta.records[1].sort_hint, None);
    }

    // R-037 to R-041: delta maps every field as replace does, except the sort hint.
    #[test]
    fn map_accounts_delta_differs_from_replace_only_in_the_sort_hint() {
        let mut closed = account("a", "zeta");
        (closed.closed, closed.on_budget, closed.balance) = (true, false, 20005);
        let mut deleted = account("b", "otherAsset");
        deleted.deleted = true;
        let p = plan(vec![closed, deleted, account("c", "creditCard")]);
        let mut want = map_accounts(&p, SyncMode::Replace);
        assert_eq!((want.rounded, want.unknown_types.len()), (1, 1));
        for record in &mut want.records {
            record.sort_hint = None;
        }
        assert_eq!(map_accounts(&p, SyncMode::Delta), want);
    }

    // R-041 empty input: no accounts gives no records, no types, no roundings.
    #[test]
    fn map_accounts_empty_plan_gives_empty_changes() {
        let out = map_accounts(&plan(vec![]), SyncMode::Replace);
        assert!(out.records.is_empty());
        assert!(out.unknown_types.is_empty());
        assert_eq!(out.rounded, 0);
    }

    // R-157, D-39: the stored value of each kind.
    #[test]
    fn account_kind_as_str_gives_the_stored_value() {
        assert_eq!(AccountKind::Checking.as_str(), "checking");
        assert_eq!(AccountKind::Savings.as_str(), "savings");
        assert_eq!(AccountKind::Cash.as_str(), "cash");
        assert_eq!(AccountKind::Credit.as_str(), "credit");
    }
}
