//! Category group and category mapping (pure). Categories are added in a later step.

use crate::ynab::{
    model::{Known, SyncMode},
    wire::PlanDetail,
};

/// One YNAB category group. `sort_hint`: export index in replace mode, `None` in delta (D-18).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRecord {
    pub ynab_id: String,
    pub name: String,
    pub archived: bool,
    pub sort_hint: Option<i32>,
}

/// `skipped_internal`: internal groups, which give no record (R-042). `rounded` stays 0: no amounts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CategoryChanges {
    pub groups: Vec<GroupRecord>,
    pub skipped_internal: u32,
    pub rounded: u32,
}

/// Maps the plan's category groups (R-041 to R-043, D-16). A skipped group keeps its export index.
pub fn map_categories(plan: &PlanDetail, _known: &Known, mode: SyncMode) -> CategoryChanges {
    let mut changes = CategoryChanges::default();
    let replace = mode == SyncMode::Replace;
    for (index, group) in plan.category_groups.iter().enumerate() {
        if group.internal {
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
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::wire::CategoryGroup;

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

    fn map(category_groups: Vec<CategoryGroup>, mode: SyncMode) -> CategoryChanges {
        let plan = PlanDetail {
            id: "p".to_string(),
            name: "P".to_string(),
            currency_format: None,
            accounts: vec![],
            payees: vec![],
            category_groups,
            categories: vec![],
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
            let out = map(input.to_vec(), mode);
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
                let out = map(input, mode);
                assert_eq!(out.groups, records, "{mode:?}");
                assert_eq!(out.skipped_internal, skipped, "{mode:?}");
            }
        }
    }
}
