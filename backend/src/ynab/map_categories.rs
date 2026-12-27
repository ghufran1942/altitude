//! Category group and category mapping (pure).

use crate::ynab::{
    model::{Known, SyncMode},
    wire::{Account, Category, PlanDetail},
};
use std::collections::{HashMap, HashSet};

/// The name of the YNAB group of the card payment categories (D-17).
const CARD_PAYMENT_GROUP: &str = "Credit Card Payments";

/// One YNAB category group. `sort_hint`: export index in replace mode, `None` in delta (D-18).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRecord {
    pub ynab_id: String,
    pub name: String,
    pub archived: bool,
    pub sort_hint: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeKind {
    Normal,
    Payment,
}

impl EnvelopeKind {
    /// The `envelopes.kind` value of this kind (D-39).
    pub fn as_str(self) -> &'static str {
        match self {
            EnvelopeKind::Normal => "normal",
            EnvelopeKind::Payment => "payment",
        }
    }
}

/// One YNAB category. `group_ynab_id`: `None` when the export marks the group as internal; a group
/// that is not in the export keeps its id. `sort_hint`: as in `GroupRecord`.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeRecord {
    pub ynab_id: String,
    pub name: String,
    pub group_ynab_id: Option<String>,
    pub kind: EnvelopeKind,
    pub linked_account_ynab_id: Option<String>,
    pub archived: bool,
    pub sort_hint: Option<i32>,
}

/// `skipped_internal`: internal groups plus internal categories that are not payment categories;
/// these give no record (R-042, R-045). An internal payment category gives a record and is not
/// counted (R-187). `rounded` stays 0: no amounts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CategoryChanges {
    pub groups: Vec<GroupRecord>,
    pub envelopes: Vec<EnvelopeRecord>,
    pub skipped_internal: u32,
    pub rounded: u32,
}

/// Maps the plan's category groups and categories (R-041 to R-045, R-183 to R-187, D-16, D-17).
/// A skipped group or category keeps its place in the export index. The payment rule comes before
/// the internal rule.
pub fn map_categories(plan: &PlanDetail, known: &Known, mode: SyncMode) -> CategoryChanges {
    let mut changes = CategoryChanges::default();
    let mut internal_groups = HashSet::new();
    let group_names: HashMap<&str, &str> = plan
        .category_groups
        .iter()
        .map(|group| (group.id.as_str(), group.name.as_str()))
        .collect();
    let replace = mode == SyncMode::Replace;
    for (index, group) in plan.category_groups.iter().enumerate() {
        if group.internal {
            internal_groups.insert(group.id.as_str());
            changes.skipped_internal += 1;
            continue;
        }
        changes.groups.push(GroupRecord {
            ynab_id: group.id.clone(),
            name: group.name.clone(),
            archived: group.hidden || group.deleted,
            sort_hint: replace.then_some(i32::try_from(index).unwrap_or(i32::MAX)),
        });
    }
    for (index, category) in plan.categories.iter().enumerate() {
        let group_id = &category.category_group_id;
        let group_name = group_names
            .get(group_id.as_str())
            .copied()
            .or(category.category_group_name.as_deref());
        let card_account_id = match group_name {
            Some(CARD_PAYMENT_GROUP) => find_card_account(plan, known, category),
            Some(_) => None,
            None => find_linked_account(plan, known, category),
        };
        if category.internal && card_account_id.is_none() {
            changes.skipped_internal += 1;
            continue;
        }
        let in_internal_group = internal_groups.contains(group_id.as_str());
        changes.envelopes.push(EnvelopeRecord {
            ynab_id: category.id.clone(),
            name: category.name.clone(),
            group_ynab_id: (!in_internal_group).then(|| group_id.clone()),
            kind: match card_account_id {
                Some(_) => EnvelopeKind::Payment,
                None => EnvelopeKind::Normal,
            },
            linked_account_ynab_id: card_account_id,
            archived: category.hidden || category.deleted,
            sort_hint: replace.then_some(i32::try_from(index).unwrap_or(i32::MAX)),
        });
    }
    changes
}

/// The YNAB id of the card account of a category in the card payment group: the account already
/// linked, else the card account of the category's name in the export, open ones first, then
/// export order (R-184, D-17).
fn find_card_account(plan: &PlanDetail, known: &Known, category: &Category) -> Option<String> {
    let linked_id = find_linked_account(plan, known, category);
    if linked_id.is_some() {
        return linked_id;
    }
    plan.accounts
        .iter()
        .filter(|account| account.name == category.name && is_card(account))
        .min_by_key(|account| account.closed || account.deleted) // the first of equal keys
        .map(|account| account.id.clone())
}

/// The YNAB id of the account already linked to a payment category, unless the export shows that
/// account with a type that is not a card (R-185, R-186, D-17).
fn find_linked_account(plan: &PlanDetail, known: &Known, category: &Category) -> Option<String> {
    let linked_id = known.payment_categories.get(&category.id)?;
    let exported = plan.accounts.iter().find(|a| a.id == *linked_id);
    exported.is_none_or(is_card).then(|| linked_id.clone())
}

fn is_card(account: &Account) -> bool {
    matches!(account.r#type.as_str(), "creditCard" | "lineOfCredit")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::wire::{Account, Category, CategoryGroup};

    fn group(id: &str, hidden: bool, internal: bool, deleted: bool) -> CategoryGroup {
        CategoryGroup {
            id: id.to_string(),
            name: format!("name-{id}"),
            hidden,
            internal,
            deleted,
        }
    }

    fn record(id: &str, archived: bool, sort_hint: Option<i32>) -> GroupRecord {
        GroupRecord {
            ynab_id: id.to_string(),
            name: format!("name-{id}"),
            archived,
            sort_hint,
        }
    }

    // Amounts are not whole cents: the category mapping must neither read nor count them.
    fn category(id: &str, group: &str, hidden: bool, internal: bool, deleted: bool) -> Category {
        Category {
            id: id.to_string(),
            category_group_id: group.to_string(),
            category_group_name: None,
            name: format!("name-{id}"),
            hidden,
            internal,
            budgeted: 5,
            activity: -15,
            balance: 1234,
            deleted,
        }
    }

    fn account(id: &str, name: &str, kind: &str) -> Account {
        Account {
            id: id.to_string(),
            name: name.to_string(),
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

    fn map(
        accounts: &[(&str, &str, &str)],  // (id, name, type)
        credit_accounts: &[(&str, &str)], // Known: (name, id)
        category_groups: Vec<CategoryGroup>,
        categories: Vec<Category>,
        mode: SyncMode,
    ) -> CategoryChanges {
        let accounts = accounts
            .iter()
            .map(|&(id, name, kind)| account(id, name, kind))
            .collect();
        map_accounts(accounts, credit_accounts, category_groups, categories, mode)
    }

    fn map_accounts(
        accounts: Vec<Account>,
        credit_accounts: &[(&str, &str)], // Known: (name, id)
        category_groups: Vec<CategoryGroup>,
        categories: Vec<Category>,
        mode: SyncMode,
    ) -> CategoryChanges {
        let mut known = Known::default();
        for &(name, id) in credit_accounts {
            known.credit_accounts.insert(name.into(), id.into());
        }
        map_known(accounts, &known, category_groups, categories, mode)
    }

    fn map_known(
        accounts: Vec<Account>,
        known: &Known,
        category_groups: Vec<CategoryGroup>,
        categories: Vec<Category>,
        mode: SyncMode,
    ) -> CategoryChanges {
        let plan = PlanDetail {
            id: "p".to_string(),
            name: "P".to_string(),
            currency_format: None,
            accounts,
            payees: vec![],
            category_groups,
            categories,
            months: vec![],
            transactions: vec![],
            subtransactions: vec![],
        };
        map_categories(&plan, known, mode)
    }

    // R-041, R-042, R-043, D-16, D-18, A19, S3-I141 to S3-I146, S1-I68: one record per
    // non-internal group; hidden or deleted archives; the sort hint is the index in the
    // export array (skipped groups keep their place) in replace mode and none in delta.
    #[test]
    fn map_categories_maps_non_internal_groups_in_both_modes() {
        // (id, hidden, internal, deleted)
        let groups = [
            ("g0", false, true, false),
            ("g1", false, false, false),
            ("g2", true, false, false),
            ("g3", true, true, true),
            ("g4", false, false, true),
            ("g5", true, false, true),
        ];
        // (id, archived, index in the export)
        let kept = [
            ("g1", false, 1),
            ("g2", true, 2),
            ("g4", true, 4),
            ("g5", true, 5),
        ];
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            let input = groups.map(|(id, h, i, d)| group(id, h, i, d));
            let out = map(&[], &[], input.to_vec(), vec![], mode);
            let want = kept.map(|(id, archived, index)| {
                record(id, archived, (mode == SyncMode::Replace).then_some(index))
            });
            assert_eq!(out.groups, want, "{mode:?}");
            assert_eq!(out.skipped_internal, 2, "{mode:?}");
            assert_eq!(out.rounded, 0, "{mode:?}");
        }
    }

    // R-042: an internal group gives no record and is counted; empty and all-internal
    // exports give no record.
    #[test]
    fn map_categories_counts_each_internal_group() {
        let g0 = group("g0", false, true, false);
        let g1 = group("g1", false, false, false);
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            let hint = (mode == SyncMode::Replace).then_some(0);
            for (input, records, skipped) in [
                (
                    vec![g1.clone(), g0.clone()],
                    vec![record("g1", false, hint)],
                    1,
                ),
                (vec![g0.clone()], vec![], 1),
                (vec![], vec![], 0),
            ] {
                let out = map(&[], &[], input, vec![], mode);
                assert_eq!(out.groups, records, "{mode:?}");
                assert_eq!(out.skipped_internal, skipped, "{mode:?}");
            }
        }
    }

    // R-041, R-044, R-045, D-16, D-18, A16, A19, S3-I148, S3-I149, S3-I151 to S3-I153,
    // S3-I174, S1-I68: one normal envelope per non-internal category. The group id is none
    // for an internal group; a group absent from the export keeps its id, because only the
    // apply step knows whether it is linked. Only the category's own flags archive it.
    #[test]
    fn map_categories_maps_non_internal_categories_in_both_modes() {
        let groups = [
            group("g1", false, false, false),
            group("g0", false, true, false),
            group("g2", true, false, true),
        ];
        // (id, group, hidden, internal, deleted)
        let categories = [
            ("c0", "g1", false, false, false),
            ("c1", "g1", true, false, false),
            ("c2", "g0", false, false, false),
            ("c3", "g0", false, true, false), // "Inflow: Ready to Assign"
            ("c4", "g1", true, true, true),
            ("c5", "g1", false, false, true),
            ("c6", "gx", false, false, false),
            ("c7", "g2", false, false, false),
            ("c8", "g1", true, false, true),
        ];
        // (id, group id, archived, index in the export)
        let kept = [
            ("c0", Some("g1"), false, 0),
            ("c1", Some("g1"), true, 1),
            ("c2", None, false, 2),
            ("c5", Some("g1"), true, 5),
            ("c6", Some("gx"), false, 6),
            ("c7", Some("g2"), false, 7),
            ("c8", Some("g1"), true, 8),
        ];
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            let input = categories.map(|(id, g, h, i, d)| category(id, g, h, i, d));
            let out = map(&[], &[], groups.to_vec(), input.to_vec(), mode);
            let want = kept.map(|(id, group_id, archived, index)| EnvelopeRecord {
                ynab_id: id.to_string(),
                name: format!("name-{id}"),
                group_ynab_id: group_id.map(str::to_string),
                kind: EnvelopeKind::Normal,
                linked_account_ynab_id: None,
                archived,
                sort_hint: (mode == SyncMode::Replace).then_some(index),
            });
            assert_eq!(out.envelopes, want, "{mode:?}");
            // the internal group g0 and the internal categories c3 and c4
            assert_eq!(out.skipped_internal, 3, "{mode:?}");
            assert_eq!(out.rounded, 0, "{mode:?}");
        }
    }

    // R-045: each internal category adds 1 and gives no envelope; an empty array gives none.
    #[test]
    fn map_categories_counts_each_internal_category() {
        let c0 = category("c0", "g1", false, true, false);
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            for (input, skipped) in [(vec![c0.clone()], 1), (vec![], 0)] {
                let out = map(&[], &[], vec![], input, mode);
                assert_eq!(out.envelopes, vec![], "{mode:?}");
                assert_eq!(out.skipped_internal, skipped, "{mode:?}");
            }
        }
    }

    const CARDS: &str = "Credit Card Payments";

    // R-044, R-046, R-047, D-17: the record of a category in group "g"; `link` makes it a payment.
    fn envelope(id: &str, name: &str, link: Option<&str>, hint: Option<i32>) -> EnvelopeRecord {
        EnvelopeRecord {
            ynab_id: id.to_string(),
            name: name.to_string(),
            group_ynab_id: Some("g".to_string()),
            kind: match link {
                Some(_) => EnvelopeKind::Payment,
                None => EnvelopeKind::Normal,
            },
            linked_account_ynab_id: link.map(str::to_string),
            archived: false,
            sort_hint: hint,
        }
    }

    fn named_group(id: &str, name: &str, internal: bool) -> CategoryGroup {
        CategoryGroup {
            name: name.to_string(),
            ..group(id, false, internal, false)
        }
    }

    fn named_category(id: &str, group: &str, name: &str, internal: bool) -> Category {
        Category {
            name: name.to_string(),
            ..category(id, group, false, internal, false)
        }
    }

    // R-045, R-184, D-17, S3-I136, S3-I153: without a linked account the category "Visa" is a
    // payment category, internal or not, only in the card group and only with a creditCard or
    // lineOfCredit account of that name in the export. Otherwise it is normal, or skipped and
    // counted when internal.
    #[test]
    fn map_categories_applies_the_payment_rule_in_both_modes() {
        let visa = |kind| ("a9", "Visa", kind);
        let card = visa("creditCard");
        let checking = ("a1", "Visa", "checking");
        let known: &[(&str, &str)] = &[("Visa", "a9")];
        // (group name, export accounts, Known.credit_accounts, linked account)
        type Case<'a> = (
            &'a str,
            &'a [(&'a str, &'a str, &'a str)],
            &'a [(&'a str, &'a str)],
            Option<&'a str>,
        );
        let cases: &[Case] = &[
            (CARDS, &[card], &[], Some("a9")),
            (CARDS, &[visa("lineOfCredit")], &[], Some("a9")),
            (CARDS, &[], known, None),
            (CARDS, &[card], &[("Visa", "old")], Some("a9")),
            (CARDS, &[checking], known, None),
            // the name of a known credit account links nothing
            (CARDS, &[visa("checking")], known, None),
            (CARDS, &[("a9", "Amex", "creditCard")], known, None),
            (CARDS, &[checking, card], &[], Some("a9")),
            (CARDS, &[card, checking], &[], Some("a9")),
            (CARDS, &[checking], &[], None),
            (CARDS, &[visa("otherLiability")], &[], None),
            (CARDS, &[visa("mortgage")], &[], None),
            (CARDS, &[("a9", "visa", "creditCard")], &[], None),
            (
                CARDS,
                &[("a9", "Amex", "creditCard")],
                &[("Amex", "a9")],
                None,
            ),
            (CARDS, &[], &[], None),
            ("Bills", &[card], known, None),
        ];
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            for (row, &(group_name, accounts, credit, link)) in cases.iter().enumerate() {
                for internal in [false, true] {
                    let groups = vec![named_group("g", group_name, false)];
                    let input = vec![named_category("c", "g", "Visa", internal)];
                    let out = map(accounts, credit, groups, input, mode);
                    let hint = (mode == SyncMode::Replace).then_some(0);
                    let skipped = internal && link.is_none();
                    let want = (!skipped).then(|| envelope("c", "Visa", link, hint));
                    let at = format!("{mode:?}, row {row}, internal {internal}");
                    assert_eq!(out.envelopes, Vec::from_iter(want), "{at}");
                    assert_eq!(out.skipped_internal, u32::from(skipped), "{at}");
                    assert_eq!(out.rounded, 0, "{at}");
                }
            }
        }
    }

    // R-041 to R-046, D-18: each payment category links the account of its own name, keeps
    // its export index, and follows the group id and archive rules of other categories.
    #[test]
    fn map_categories_links_each_payment_category_to_its_own_account() {
        let accounts = [("a1", "Visa", "creditCard"), ("a2", "Line", "lineOfCredit")];
        let groups = [
            named_group("g", CARDS, false),
            named_group("gi", CARDS, true),
        ];
        let categories = [
            named_category("c0", "g", "Other", true),
            named_category("c1", "g", "Line", true),
            named_category("c2", "g", "Visa", false),
            named_category("c3", "gi", "Visa", false),
            Category {
                hidden: true,
                ..named_category("c4", "g", "Line", false)
            },
        ];
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            let (g, c) = (groups.to_vec(), categories.to_vec());
            let out = map(&accounts, &[("Store", "a3")], g, c, mode);
            let hint = |index| (mode == SyncMode::Replace).then_some(index);
            let want = [
                envelope("c1", "Line", Some("a2"), hint(1)),
                envelope("c2", "Visa", Some("a1"), hint(2)),
                EnvelopeRecord {
                    group_ynab_id: None,
                    ..envelope("c3", "Visa", Some("a1"), hint(3))
                },
                EnvelopeRecord {
                    archived: true,
                    ..envelope("c4", "Line", Some("a2"), hint(4))
                },
            ];
            assert_eq!(out.envelopes, want, "{mode:?}");
            // the internal group gi and the internal category c0
            assert_eq!(out.skipped_internal, 2, "{mode:?}");
        }
    }

    // R-184: of two card accounts with one name, an open one (not closed, not deleted) comes
    // first, then export order.
    #[test]
    fn map_categories_links_the_first_of_two_card_accounts_with_one_name() {
        let open = |id| account(id, "Visa", "creditCard");
        let line = |id| account(id, "Visa", "lineOfCredit");
        let closed = |id| Account {
            closed: true,
            ..open(id)
        };
        let deleted = |id| Account {
            deleted: true,
            ..open(id)
        };
        let cases = [
            ([open("a1"), line("a2")], "a1"),
            ([line("a2"), open("a1")], "a2"),
            ([closed("a1"), open("a2")], "a2"),
            ([deleted("a1"), open("a2")], "a2"),
        ];
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            for (row, (accounts, link)) in cases.iter().enumerate() {
                let groups = vec![named_group("g", CARDS, false)];
                let input = vec![named_category("c", "g", "Visa", true)];
                let out = map_accounts(accounts.to_vec(), &[], groups, input, mode);
                let hint = (mode == SyncMode::Replace).then_some(0);
                let want = [envelope("c", "Visa", Some(link), hint)];
                assert_eq!(out.envelopes, want, "{mode:?}, row {row}");
                assert_eq!(out.skipped_internal, 0, "{mode:?}, row {row}");
            }
        }
    }

    // R-045, R-046: in a delta without the category's group the group name is not known: the
    // category is normal, or skipped and counted when internal, also with a card account.
    #[test]
    fn map_categories_gives_no_payment_when_the_delta_has_no_group() {
        let card = ("a9", "Visa", "creditCard");
        let delta = |accounts: &[(&str, &str, &str)], internal| {
            let input = vec![named_category("c", "g", "Visa", internal)];
            map(accounts, &[("Visa", "a9")], vec![], input, SyncMode::Delta)
        };
        for accounts in [&[card][..], &[]] {
            let normal = delta(accounts, false);
            assert_eq!(normal.envelopes, [envelope("c", "Visa", None, None)]);
            assert_eq!(normal.skipped_internal, 0);
            let internal = delta(accounts, true);
            assert_eq!(internal.envelopes, []);
            assert_eq!(internal.skipped_internal, 1);
        }
    }

    // R-184, R-186, R-187, D-17, D-55, S3-I136: the linked account of the category's id, unless
    // the export shows it with another type; else the card account of its name, open ones
    // first; else normal, or skipped and counted when internal.
    #[test]
    fn map_categories_links_the_known_account_before_the_name() {
        let acc = |id, kind| account(id, "Visa new", kind);
        let card = |id| acc(id, "creditCard");
        let shut = |id| Account {
            closed: true,
            ..card(id)
        };
        let gone = |id| Account {
            deleted: true,
            ..card(id)
        };
        let other = |kind| account("a9", "Amex", kind);
        let a9 = Some(("c1", "a9"));
        // (Known.payment_categories entry, export accounts, linked account)
        let cases = [
            (a9, vec![card("a1")], Some("a9")),
            (a9, vec![], Some("a9")),
            (a9, vec![card("a1"), other("lineOfCredit")], Some("a9")),
            (
                a9,
                vec![
                    card("a1"),
                    Account {
                        closed: true,
                        ..other("creditCard")
                    },
                ],
                Some("a9"),
            ),
            (
                a9,
                vec![
                    card("a1"),
                    Account {
                        deleted: true,
                        ..other("creditCard")
                    },
                ],
                Some("a9"),
            ),
            (a9, vec![other("checking"), card("a1")], Some("a1")),
            (a9, vec![other("checking")], None),
            (Some(("c2", "a9")), vec![card("a1")], Some("a1")),
            (
                None,
                vec![shut("a1"), gone("a2"), card("a3"), card("a4")],
                Some("a3"),
            ),
            (
                None,
                vec![shut("a1"), acc("a2", "lineOfCredit")],
                Some("a2"),
            ),
            (None, vec![gone("a2"), shut("a1")], Some("a2")),
            (None, vec![shut("a1"), gone("a2")], Some("a1")),
            (None, vec![acc("a1", "mortgage")], None),
        ];
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            for (row, (entry, accounts, link)) in cases.iter().enumerate() {
                for internal in [false, true] {
                    let mut known = Known::default();
                    if let &Some((category, id)) = entry {
                        known.payment_categories.insert(category.into(), id.into());
                    }
                    let groups = vec![named_group("g", CARDS, false)];
                    let input = vec![named_category("c1", "g", "Visa new", internal)];
                    let out = map_known(accounts.clone(), &known, groups, input, mode);
                    let hint = (mode == SyncMode::Replace).then_some(0);
                    let skipped = internal && link.is_none();
                    let want = (!skipped).then(|| envelope("c1", "Visa new", *link, hint));
                    let at = format!("{mode:?}, row {row}, internal {internal}");
                    assert_eq!(out.envelopes, Vec::from_iter(want), "{at}");
                    assert_eq!(out.skipped_internal, u32::from(skipped), "{at}");
                }
            }
        }
    }

    // R-186, R-187, A93: a linked payment category follows the group id and archive rules, also
    // when internal. A link does not count in another group, or with no group and another type.
    #[test]
    fn map_categories_gives_a_linked_payment_the_group_and_archive_rules() {
        let mut known = Known::default();
        known.payment_categories.insert("c1".into(), "a9".into());
        let hidden = Category {
            hidden: true,
            ..named_category("c1", "g0", "Visa", true)
        };
        let deleted = Category {
            deleted: true,
            ..named_category("c1", "g0", "Visa", true)
        };
        for category in [hidden, deleted] {
            let groups = vec![named_group("g0", CARDS, true)];
            let out = map_known(vec![], &known, groups, vec![category], SyncMode::Delta);
            let want = EnvelopeRecord {
                group_ynab_id: None,
                archived: true,
                ..envelope("c1", "Visa", Some("a9"), None)
            };
            assert_eq!(out.envelopes, [want]);
            assert_eq!(out.skipped_internal, 1); // the group only
        }
        let checking = vec![account("a9", "Visa", "checking")];
        for (accounts, groups) in [
            (vec![], vec![named_group("g", "Bills", false)]),
            (checking, vec![]),
        ] {
            for internal in [false, true] {
                let input = vec![named_category("c1", "g", "Visa", internal)];
                let (a, g) = (accounts.clone(), groups.clone());
                let out = map_known(a, &known, g, input, SyncMode::Delta);
                let want = (!internal).then(|| envelope("c1", "Visa", None, None));
                assert_eq!(out.envelopes, Vec::from_iter(want));
                assert_eq!(out.skipped_internal, u32::from(internal));
            }
        }
    }

    // R-044, R-045, R-183 to R-187, D-17, A91, S3-I143, S3-I150: the group name is the one in
    // the export, else category_group_name (an empty name is a name), else unknown. Only the
    // card group applies the payment rule; an unknown group keeps the linked account.
    #[test]
    fn map_categories_takes_the_group_name_from_the_export_then_the_category() {
        type Name = Option<&'static str>;
        // (group name in the export, category_group_name, Known entry c -> a9, accounts, link)
        type Case<'a> = (Name, Name, bool, &'a [Account], Name);
        let card = account("a1", "Visa", "creditCard");
        let old = account("a9", "Old", "creditCard");
        let checking = account("a9", "Old", "checking");
        let shut = Account {
            closed: true,
            ..old.clone()
        };
        let gone = Account {
            deleted: true,
            ..old
        };
        let one = std::slice::from_ref(&card);
        let moved = &[checking, card.clone()][..];
        let (cards, bills, empty) = (Some(CARDS), Some("Bills"), Some(""));
        let cases: &[Case] = &[
            (bills, cards, false, one, None),
            (bills, cards, true, one, None),
            (empty, cards, false, one, None),
            (cards, bills, false, one, Some("a1")),
            (None, cards, false, one, Some("a1")),
            (None, cards, true, one, Some("a9")),
            (None, cards, true, &[], Some("a9")),
            (None, cards, false, &[], None),
            (None, cards, true, moved, Some("a1")),
            (None, bills, true, one, None),
            (None, empty, true, &[], None),
            (None, None, true, &[], Some("a9")),
            (None, None, true, one, Some("a9")),
            (None, None, true, &[shut], Some("a9")),
            (None, None, true, &[gone], Some("a9")),
            (None, None, true, moved, None),
            (None, None, false, one, None),
        ];
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            for (row, &(exported, own, entry, accounts, link)) in cases.iter().enumerate() {
                for internal in [false, true] {
                    let mut known = Known::default();
                    if entry {
                        known.payment_categories.insert("c".into(), "a9".into());
                    }
                    let groups = exported.map(|name| named_group("g", name, false));
                    let input = vec![Category {
                        category_group_name: own.map(str::to_string),
                        ..named_category("c", "g", "Visa", internal)
                    }];
                    let groups = Vec::from_iter(groups);
                    let out = map_known(accounts.to_vec(), &known, groups, input, mode);
                    let hint = (mode == SyncMode::Replace).then_some(0);
                    let skipped = internal && link.is_none();
                    let want = (!skipped).then(|| envelope("c", "Visa", link, hint));
                    let at = format!("{mode:?}, row {row}, internal {internal}");
                    assert_eq!(out.envelopes, Vec::from_iter(want), "{at}");
                    assert_eq!(out.skipped_internal, u32::from(skipped), "{at}");
                }
            }
        }
    }

    // R-044, R-185, R-187, A93: an internal payment category of an unknown group stays a
    // payment record, keeps the group id and is archived when hidden or deleted.
    #[test]
    fn map_categories_archives_a_payment_of_an_unknown_group() {
        let mut known = Known::default();
        known.payment_categories.insert("c".into(), "a9".into());
        for (hidden, deleted) in [(true, false), (false, true)] {
            let input = vec![Category {
                hidden,
                deleted,
                ..named_category("c", "g", "Visa", true)
            }];
            let out = map_known(vec![], &known, vec![], input, SyncMode::Delta);
            let want = EnvelopeRecord {
                archived: true,
                ..envelope("c", "Visa", Some("a9"), None)
            };
            assert_eq!(out.envelopes, [want]);
            assert_eq!(out.skipped_internal, 0);
        }
    }

    // D-39: the values of envelopes.kind.
    #[test]
    fn envelope_kind_gives_the_database_value() {
        assert_eq!(EnvelopeKind::Normal.as_str(), "normal");
        assert_eq!(EnvelopeKind::Payment.as_str(), "payment");
    }
}
