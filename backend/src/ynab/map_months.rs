//! Month allocation mapping (pure).

use crate::ynab::{
    model::{MapError, Month},
    money::cents_from_milliunits,
    wire::PlanDetail,
};

/// The amount assigned to one YNAB category in one month (R-048).
#[derive(Debug, Clone, PartialEq)]
pub struct AllocationRecord {
    pub month: Month,
    pub category_ynab_id: String,
    pub amount_cents: i64,
}

/// A YNAB category whose allocation in one month is removed (D-20).
#[derive(Debug, Clone, PartialEq)]
pub struct AllocationDelete {
    pub month: Month,
    pub category_ynab_id: String,
}

/// `deletes` and `deleted_months` stay empty until step M14 (R-049).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MonthChanges {
    pub upserts: Vec<AllocationRecord>,
    pub deletes: Vec<AllocationDelete>,
    pub deleted_months: Vec<Month>,
    pub rounded: u32,
}

/// Maps each month category with an assigned amount to an upsert (R-048, D-20). Zero is decided
/// on the milliunits, so an amount that rounds to 0 cents is kept. The first month that is not
/// `YYYY-MM-01` stops the mapping (R-050, D-31).
pub fn map_months(plan: &PlanDetail) -> Result<MonthChanges, MapError> {
    let mut changes = MonthChanges::default();
    for plan_month in &plan.months {
        let month = Month::from_ynab(&plan_month.month.to_string())?;
        for category in &plan_month.categories {
            if category.budgeted == 0 {
                continue;
            }
            let (amount_cents, rounded) = cents_from_milliunits(category.budgeted);
            if rounded {
                changes.rounded += 1;
            }
            changes.upserts.push(AllocationRecord {
                month: month.clone(),
                category_ynab_id: category.id.clone(),
                amount_cents,
            });
        }
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    // The other amounts differ from `budgeted`, so reading the wrong one fails.
    fn category(id: &str, budgeted: i64) -> Value {
        json!({"id": id, "category_group_id": "g", "name": "n", "hidden": false,
            "internal": false, "budgeted": budgeted, "activity": 7770, "balance": 8880,
            "deleted": false})
    }

    // A month as the export has it; `None` leaves the `categories` key out.
    fn month(date: &str, categories: Option<Vec<Value>>) -> Value {
        let mut m = json!({"month": date, "income": 1110, "budgeted": 2220, "activity": 3330,
            "to_be_budgeted": 4440, "deleted": false});
        if let Some(c) = categories {
            m["categories"] = Value::Array(c);
        }
        m
    }

    fn plan(months: Vec<Value>) -> PlanDetail {
        serde_json::from_value(json!({"id": "p", "name": "P", "months": months})).unwrap()
    }

    // Sorted: no requirement states the order of the upserts.
    fn upserts(changes: &MonthChanges) -> Vec<(&str, &str, i64)> {
        let mut rows: Vec<_> = changes
            .upserts
            .iter()
            .map(|r| {
                let id = r.category_ynab_id.as_str();
                (r.month.as_str(), id, r.amount_cents)
            })
            .collect();
        rows.sort_unstable();
        rows
    }

    // R-048, S2-I12, S3-I92, S3-I156, S3-I397, A17: one upsert per month category with
    // `budgeted != 0`, negative amounts included, keyed by month and category.
    #[test]
    fn map_months_upserts_each_assigned_category_of_each_month() {
        let march = vec![
            category("c1", 250000),
            category("c2", -220),
            category("c3", 0),
        ];
        let out = map_months(&plan(vec![
            month("2026-03-01", Some(march)),
            month("2026-04-01", Some(vec![category("c1", 1000)])),
        ]))
        .unwrap();
        let want = [
            ("2026-03", "c1", 25000),
            ("2026-03", "c2", -22),
            ("2026-04", "c1", 100),
        ];
        assert_eq!(upserts(&out), want);
        assert_eq!(out.rounded, 0);
    }

    // R-062, R-048, A11: each rounded allocation adds 1; `budgeted` 4 is not 0, so it is kept.
    #[test]
    fn map_months_counts_each_rounded_allocation() {
        let categories = vec![
            category("c1", 250005),
            category("c2", -15),
            category("c3", 4),
            category("c4", 10),
        ];
        let out = map_months(&plan(vec![month("2026-03-01", Some(categories))])).unwrap();
        let want = [
            ("2026-03", "c1", 25001),
            ("2026-03", "c2", -2),
            ("2026-03", "c3", 0),
            ("2026-03", "c4", 1),
        ];
        assert_eq!(upserts(&out), want);
        assert_eq!(out.rounded, 3);
    }

    // R-158, D-38, ST-07: a month without `categories` parses as empty and gives no record.
    #[test]
    fn map_months_gives_no_record_for_a_month_without_categories() {
        let bare = plan(vec![month("2026-03-01", None)]);
        assert!(bare.months[0].categories.is_empty());
        assert_eq!(map_months(&bare), Ok(MonthChanges::default()));

        let out = map_months(&plan(vec![
            month("2026-03-01", None),
            month("2026-04-01", Some(vec![category("c1", 1000)])),
        ]))
        .unwrap();
        assert_eq!(upserts(&out), [("2026-04", "c1", 100)]);
        assert!(out.deletes.is_empty());
    }

    // R-050, R-036, D-31: a day other than 01 fails the whole mapping and names the value.
    #[test]
    fn map_months_refuses_a_month_not_on_day_one() {
        let good = month("2026-02-01", Some(vec![category("c1", 1000)]));
        let err = map_months(&plan(vec![good, month("2026-03-02", None)])).unwrap_err();
        assert_eq!(err, MapError::BadMonth("2026-03-02".to_string()));
        assert_eq!(err.to_string(), "YNAB month not understood: 2026-03-02");
    }
}
