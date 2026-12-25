//! Transaction and payee mapping (pure).

use crate::ynab::{model::Known, wire::PlanDetail};

/// One YNAB payee that is not deleted (R-052).
#[derive(Debug, Clone, PartialEq)]
pub struct PayeeRecord {
    pub ynab_id: String,
    pub name: String,
}

/// `payee_deletes` holds YNAB ids. Lists keep export order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransactionChanges {
    pub payees: Vec<PayeeRecord>,
    pub payee_deletes: Vec<String>,
    pub rounded: u32,
}

/// Maps the plan's payees (R-052, D-32).
pub fn map_transactions(plan: &PlanDetail, _known: &Known) -> TransactionChanges {
    let payees = plan
        .payees
        .iter()
        .filter(|payee| !payee.deleted)
        .map(|payee| PayeeRecord {
            ynab_id: payee.id.clone(),
            name: payee.name.clone(),
        })
        .collect();
    let payee_deletes = plan
        .payees
        .iter()
        .filter(|payee| payee.deleted)
        .map(|payee| payee.id.clone())
        .collect();
    TransactionChanges {
        payees,
        payee_deletes,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::wire::Payee;

    fn plan(payees: Vec<Payee>) -> PlanDetail {
        PlanDetail {
            id: "p".to_string(),
            name: "P".to_string(),
            currency_format: None,
            accounts: vec![],
            payees,
            category_groups: vec![],
            categories: vec![],
            months: vec![],
            transactions: vec![],
            subtransactions: vec![],
        }
    }

    /// (id, name, transfer account, deleted, hidden)
    type PayeeRow = (&'static str, &'static str, Option<&'static str>, bool, bool);

    // R-052, D-32, S3-I195 to S3-I199: deleted=false gives an upsert with id and name,
    // deleted=true gives a delete by id; export order is kept. Hidden and transfer payees
    // follow the same rule, and names are unchanged.
    #[test]
    fn map_transactions_splits_payees_into_upserts_and_deletes() {
        type Case = (
            &'static [PayeeRow],
            &'static [(&'static str, &'static str)],
            &'static [&'static str],
        );
        let cases: [Case; 4] = [
            (&[], &[], &[]),
            (
                &[
                    ("p1", "Shop", None, false, false),
                    ("p2", "Gone", None, true, false),
                ],
                &[("p1", "Shop")],
                &["p2"],
            ),
            (
                &[
                    ("p9", "Old", Some("a1"), true, true),
                    ("p8", "Older", None, true, false),
                ],
                &[],
                &["p9", "p8"],
            ),
            (
                &[
                    ("p5", "Transfer : Cash", Some("a1"), false, false),
                    ("p4", "Gone", None, true, false),
                    ("p3", "Caf\u{e9} \"\u{dc}\" \\\n", None, false, true),
                    ("p2", "", None, false, false),
                ],
                &[
                    ("p5", "Transfer : Cash"),
                    ("p3", "Caf\u{e9} \"\u{dc}\" \\\n"),
                    ("p2", ""),
                ],
                &["p4"],
            ),
        ];
        for (input, upserts, deletes) in cases {
            let payees = input
                .iter()
                .map(|&(id, name, transfer, deleted, hidden)| Payee {
                    id: id.to_string(),
                    name: name.to_string(),
                    transfer_account_id: transfer.map(str::to_string),
                    deleted,
                    hidden,
                })
                .collect();
            let want = TransactionChanges {
                payees: upserts
                    .iter()
                    .map(|&(id, name)| PayeeRecord {
                        ynab_id: id.to_string(),
                        name: name.to_string(),
                    })
                    .collect(),
                payee_deletes: deletes.iter().map(|id| id.to_string()).collect(),
                ..Default::default()
            };
            let out = map_transactions(&plan(payees), &Known::default());
            assert_eq!(out, want, "{input:?}");
        }
    }
}
