//! Category group and category mapping (pure).

use crate::ynab::{
    model::{Known, SyncMode},
    wire::PlanDetail,
};
use std::collections::HashSet;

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

/// `skipped_internal`: internal groups plus internal categories, which give no record (R-042,
/// R-045). `rounded` stays 0: no amounts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CategoryChanges {
    pub groups: Vec<GroupRecord>,
    pub envelopes: Vec<EnvelopeRecord>,
    pub skipped_internal: u32,
    pub rounded: u32,
}

/// Maps the plan's category groups and categories (R-041 to R-045, D-16). A skipped group or
/// category keeps its place in the export index.
pub fn map_categories(plan: &PlanDetail, _known: &Known, mode: SyncMode) -> CategoryChanges {
    let mut changes = CategoryChanges::default();
    let mut internal_groups = HashSet::new();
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
        if category.internal {
            changes.skipped_internal += 1;
            continue;
        }
        let group_id = &category.category_group_id;
        let in_internal_group = internal_groups.contains(group_id.as_str());
        changes.envelopes.push(EnvelopeRecord {
            ynab_id: category.id.clone(),
            name: category.name.clone(),
            group_ynab_id: (!in_internal_group).then(|| group_id.clone()),
            kind: EnvelopeKind::Normal,
            linked_account_ynab_id: None,
            archived: category.hidden || category.deleted,
            sort_hint: replace.then_some(i32::try_from(index).unwrap_or(i32::MAX)),
        });
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::wire::{Category, CategoryGroup};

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
            name: format!("name-{id}"),
            hidden,
            internal,
            budgeted: 5,
            activity: -15,
            balance: 1234,
            deleted,
        }
    }

    fn map(
        category_groups: Vec<CategoryGroup>,
        categories: Vec<Category>,
        mode: SyncMode,
    ) -> CategoryChanges {
        let plan = PlanDetail {
            id: "p".to_string(),
            name: "P".to_string(),
            currency_format: None,
            accounts: vec![],
            payees: vec![],
            category_groups,
            categories,
            months: vec![],
            transactions: vec![],
            subtransactions: vec![],
        };
        map_categories(&plan, &Known::default(), mode)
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
            let out = map(input.to_vec(), vec![], mode);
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
                let out = map(input, vec![], mode);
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
            let out = map(groups.to_vec(), input.to_vec(), mode);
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
                let out = map(vec![], input, mode);
                assert_eq!(out.envelopes, vec![], "{mode:?}");
                assert_eq!(out.skipped_internal, skipped, "{mode:?}");
            }
        }
    }

    // D-39: the values of envelopes.kind.
    #[test]
    fn envelope_kind_gives_the_database_value() {
        assert_eq!(EnvelopeKind::Normal.as_str(), "normal");
        assert_eq!(EnvelopeKind::Payment.as_str(), "payment");
    }
}
