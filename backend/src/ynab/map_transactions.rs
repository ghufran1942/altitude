//! Transaction and payee mapping (pure).

use crate::ynab::model::Known;
use crate::ynab::money::cents_from_milliunits;
use crate::ynab::wire::{PlanDetail, Transaction};
use chrono::NaiveDate;
use std::collections::HashMap;

/// The kind of a transaction row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxKind {
    Normal,
    Transfer,
    Starting,
}

impl TxKind {
    /// The value stored in `transactions.kind`.
    pub fn as_str(self) -> &'static str {
        match self {
            TxKind::Normal => "normal",
            TxKind::Transfer => "transfer",
            TxKind::Starting => "starting",
        }
    }
}

/// One transaction to insert or update. Ids are YNAB ids.
#[derive(Debug, Clone, PartialEq)]
pub struct TransactionRecord {
    pub ynab_id: String,
    pub other_ynab_id: Option<String>,
    pub account_ynab_id: String,
    pub date: NaiveDate,
    pub amount_cents: i64,
    pub payee: Option<String>,
    pub payee_ynab_id: Option<String>,
    pub note: Option<String>,
    pub category_ynab_id: Option<String>,
    pub transfer_account_ynab_id: Option<String>,
    pub kind: TxKind,
    pub cleared: bool,
}

/// One YNAB payee that is not deleted (R-052).
#[derive(Debug, Clone, PartialEq)]
pub struct PayeeRecord {
    pub ynab_id: String,
    pub name: String,
}

/// `deletes` and `payee_deletes` hold YNAB ids. Lists keep export order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransactionChanges {
    pub upserts: Vec<TransactionRecord>,
    pub deletes: Vec<String>,
    pub payees: Vec<PayeeRecord>,
    pub payee_deletes: Vec<String>,
    pub rounded: u32,
}

/// Maps the plan's payees (R-052, D-32) and transactions (R-051, R-059). A transfer pair gives one
/// record (R-053). A deleted transaction gives only a delete; its amount is not converted, so it
/// adds nothing to `rounded` (R-062).
pub fn map_transactions(plan: &PlanDetail, known: &Known) -> TransactionChanges {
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
    let export_payees: HashMap<&str, &str> = plan
        .payees
        .iter()
        .map(|payee| (payee.id.as_str(), payee.name.as_str()))
        .collect();
    let export_transactions: HashMap<&str, &Transaction> = plan
        .transactions
        .iter()
        .map(|tx| (tx.id.as_str(), tx))
        .collect();
    let mapped: Vec<(TransactionRecord, bool)> = plan
        .transactions
        .iter()
        .filter(|tx| !tx.deleted)
        .filter_map(|tx| {
            let payee = payee_name(tx, &export_payees, known);
            match &tx.transfer_account_id {
                Some(to) => transfer_record(tx, to, payee, &export_transactions),
                None => Some(plain_record(tx, payee)),
            }
        })
        .collect();
    let rounded = mapped.iter().map(|(_, rounded)| u32::from(*rounded)).sum();
    let upserts = mapped.into_iter().map(|(record, _)| record).collect();
    let deletes = plan
        .transactions
        .iter()
        .filter(|tx| tx.deleted)
        .map(|tx| tx.id.clone())
        .collect();
    TransactionChanges {
        upserts,
        deletes,
        payees,
        payee_deletes,
        rounded,
    }
}

/// The payee name from the export, else from `Known`, else none (R-051).
fn payee_name(
    tx: &Transaction,
    export_payees: &HashMap<&str, &str>,
    known: &Known,
) -> Option<String> {
    let id = tx.payee_id.as_deref()?;
    match export_payees.get(id) {
        Some(name) => Some(name.to_string()),
        None => known.payees.get(id).cloned(),
    }
}

/// The record of a transaction as kind `normal`, and whether its amount was rounded
/// (R-051, A15, R-062).
fn plain_record(tx: &Transaction, payee: Option<String>) -> (TransactionRecord, bool) {
    let (amount_cents, rounded) = cents_from_milliunits(tx.amount);
    let record = TransactionRecord {
        ynab_id: tx.id.clone(),
        other_ynab_id: None,
        account_ynab_id: tx.account_id.clone(),
        date: tx.date,
        amount_cents,
        payee,
        payee_ynab_id: tx.payee_id.clone(),
        note: tx.memo.clone(),
        category_ynab_id: tx.category_id.clone(),
        transfer_account_ynab_id: None,
        kind: TxKind::Normal,
        cleared: matches!(tx.cleared.as_str(), "cleared" | "reconciled"),
    };
    (record, rounded)
}

/// The record of the transfer that `tx` is one side of, and whether its amount was rounded.
/// `to` is the transfer account of `tx`. Gives none for the side that is not kept when the kept
/// side is in the export: the kept side then gives the record, or the delete (R-053, D-12).
fn transfer_record(
    tx: &Transaction,
    to: &str,
    payee: Option<String>,
    export_transactions: &HashMap<&str, &Transaction>,
) -> Option<(TransactionRecord, bool)> {
    let other_id = tx.transfer_transaction_id.clone();
    let other_side = other_id
        .as_deref()
        .and_then(|id| export_transactions.get(id));
    let (record, rounded) = plain_record(tx, payee);
    if is_kept_side(tx) {
        let other_category = other_side.and_then(|other| other.category_id.clone());
        let kept = TransactionRecord {
            other_ynab_id: other_id,
            category_ynab_id: record.category_ynab_id.or(other_category), // R-056
            transfer_account_ynab_id: Some(to.to_string()),
            kind: TxKind::Transfer,
            ..record
        };
        return Some((kept, rounded));
    }
    if other_side.is_some() {
        return None;
    }
    // The kept side is not in the export: swap the accounts and negate the amount (R-055).
    let (ynab_id, other_ynab_id) = match other_id {
        Some(kept_id) => (kept_id, Some(tx.id.clone())),
        None => (tx.id.clone(), None),
    };
    let mirrored = TransactionRecord {
        ynab_id,
        other_ynab_id,
        account_ynab_id: to.to_string(),
        amount_cents: -record.amount_cents,
        transfer_account_ynab_id: Some(tx.account_id.clone()),
        kind: TxKind::Transfer,
        ..record
    };
    Some((mirrored, rounded))
}

/// Whether `tx` is the side of a transfer that keys the record: the side with the negative
/// amount, or with amount 0 the side with the smaller id (R-053, R-054, D-12).
fn is_kept_side(tx: &Transaction) -> bool {
    let has_smaller_id = match &tx.transfer_transaction_id {
        Some(other_id) => tx.id.cmp(other_id).is_lt(),
        None => true,
    };
    tx.amount < 0 || (tx.amount == 0 && has_smaller_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::wire::{Payee, Transaction};

    fn plan(payees: Vec<Payee>, transactions: Vec<Transaction>) -> PlanDetail {
        PlanDetail {
            id: "p".to_string(),
            name: "P".to_string(),
            currency_format: None,
            accounts: vec![],
            payees,
            category_groups: vec![],
            categories: vec![],
            months: vec![],
            transactions,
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
            let out = map_transactions(&plan(payees, vec![]), &Known::default());
            assert_eq!(out, want, "{input:?}");
        }
    }

    fn tx(id: &str, amount: i64) -> Transaction {
        Transaction {
            id: id.to_string(),
            date: "2026-12-31".parse().unwrap(),
            amount,
            memo: None,
            cleared: "cleared".to_string(),
            approved: true,
            account_id: "x".to_string(),
            payee_id: None,
            category_id: None,
            transfer_account_id: None,
            transfer_transaction_id: None,
            deleted: false,
        }
    }

    // R-051, A15, D-36, D-3, S3-I245 to S3-I256, S3-I402, S1-I36, R-150: every field of a
    // transaction with no transfer. The payee name comes from the export, else from Known.
    #[test]
    fn map_transactions_maps_each_field_of_a_plain_transaction() {
        let long = format!("Caf\u{e9} \"\u{dc}\" \\\n \u{1f4b3}{}", "m".repeat(10_000));
        let payee = |id: &str, name: &str, deleted| Payee {
            id: id.to_string(),
            name: name.to_string(),
            transfer_account_id: None,
            deleted,
            hidden: false,
        };
        let payees = vec![
            payee("p1", "Shop", false),
            payee("p4", "New name", false),
            payee("p5", "Deleted shop", true),
        ];
        let mut known = Known::default();
        for (id, name) in [("p2", "Cafe"), ("p4", "Old name")] {
            known.payees.insert(id.to_string(), name.to_string());
        }
        // (id, date, milliunits, memo, cleared, approved, account, payee id, category)
        // then the expected (cents, payee name, cleared).
        #[rustfmt::skip]
        let cases = [
            (("t1", "2026-12-31", -12340, Some("m1"), "reconciled", true, "x", Some("p1"), Some("c1")), (-1234, Some("Shop"), true)),
            (("t2", "2026-01-01", 56780, None, "uncleared", false, "y", Some("p2"), None), (5678, Some("Cafe"), false)),
            (("t3", "2024-02-29", 0, Some(""), "cleared", true, "z", Some("p3"), Some("c2")), (0, None, true)),
            (("t4", "2026-03-01", 10, Some(long.as_str()), "pending", true, "x", None, None), (1, None, false)),
            (("t5", "2026-03-02", 20, None, "cleared", true, "x", Some("p4"), None), (2, Some("New name"), true)),
            (("t6", "2026-03-02", 30, None, "cleared", true, "x", Some("p5"), None), (3, Some("Deleted shop"), true)),
        ];
        let mut input = vec![];
        let mut want = vec![];
        for (row, (cents, name, is_cleared)) in cases {
            let (id, date, amount, memo, cleared, approved, account, payee_id, category) = row;
            input.push(Transaction {
                date: date.parse().unwrap(),
                memo: memo.map(str::to_string),
                cleared: cleared.to_string(),
                approved,
                account_id: account.to_string(),
                payee_id: payee_id.map(str::to_string),
                category_id: category.map(str::to_string),
                // No transfer account, so no transfer: the record keeps no other side.
                transfer_transaction_id: Some("zz".to_string()),
                ..tx(id, amount)
            });
            want.push(TransactionRecord {
                ynab_id: id.to_string(),
                other_ynab_id: None,
                account_ynab_id: account.to_string(),
                date: date.parse().unwrap(),
                amount_cents: cents,
                payee: name.map(str::to_string),
                payee_ynab_id: payee_id.map(str::to_string),
                note: memo.map(str::to_string),
                category_ynab_id: category.map(str::to_string),
                transfer_account_ynab_id: None,
                kind: TxKind::Normal,
                cleared: is_cleared,
            });
        }
        let out = map_transactions(&plan(payees, input), &known);
        assert_eq!(out.upserts, want);
        assert!(out.deletes.is_empty(), "{:?}", out.deletes);
        assert_eq!(out.rounded, 0);
    }

    // R-059, R-062, A19, S3-I265, S3-R54: a deleted transaction gives a delete and no upsert,
    // and its amount, not whole cents here, adds nothing to `rounded`.
    #[test]
    fn map_transactions_turns_deleted_transactions_into_deletes() {
        let gone = |id| Transaction {
            deleted: true,
            ..tx(id, -12345)
        };
        let input = vec![gone("t9"), tx("t1", 10), gone("t8"), tx("t2", 20)];
        let out = map_transactions(&plan(vec![], input), &Known::default());
        assert_eq!(out.deletes, ["t9", "t8"]);
        let kept: Vec<&str> = out.upserts.iter().map(|r| r.ynab_id.as_str()).collect();
        assert_eq!(kept, ["t1", "t2"]);
        assert_eq!(out.rounded, 0);
    }

    // R-059, R-053, R-055, D-12: each deleted side of a pair gives its own delete. A live kept
    // side is still mapped. A deleted kept side is in the export, so nothing is mirrored.
    #[test]
    fn map_transactions_deletes_the_deleted_sides_of_a_pair() {
        let side = |id: &str, amount, deleted| Transaction {
            transfer_account_id: Some("Y".to_string()),
            transfer_transaction_id: Some(if id == "a" { "b" } else { "a" }.to_string()),
            deleted,
            ..tx(id, amount)
        };
        let run = |input| map_transactions(&plan(vec![], input), &Known::default());
        let both = run(vec![side("b", 50005, true), side("a", -50005, true)]);
        assert_eq!(both.deletes, ["b", "a"]);
        assert_eq!((both.upserts, both.rounded), (vec![], 0));

        let other = run(vec![side("b", 50000, true), side("a", -50000, false)]);
        assert_eq!(other.deletes, ["b"]);
        let kept: Vec<_> = other
            .upserts
            .iter()
            .map(|r| (r.ynab_id.as_str(), r.other_ynab_id.as_deref(), r.kind))
            .collect();
        assert_eq!(kept, [("a", Some("b"), TxKind::Transfer)]);

        let kept_gone = run(vec![side("a", -50000, true), side("b", 50000, false)]);
        assert_eq!(kept_gone.deletes, ["a"]);
        assert_eq!(kept_gone.upserts, vec![]);
    }

    /// (id, milliunits, account, transfer account, counterpart id, category)
    #[rustfmt::skip]
    type Side = (&'static str, i64, &'static str, &'static str, Option<&'static str>, Option<&'static str>);
    /// (key, other id, side that gives date, note, payee and cleared, account, transfer account,
    /// cents, category)
    #[rustfmt::skip]
    type Row = (&'static str, Option<&'static str>, &'static str, &'static str, &'static str, i64, Option<&'static str>);

    // R-053, R-054, R-055, R-056, D-12, Q4, S3-D36, S3-D37: one record for each pair, in either
    // export order, or from the one side that a delta holds. R-062: a record counts its
    // rounded amount once, also when both sides of the pair are in the export.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_maps_each_transfer_to_one_record() {
        const A: Side = ("a", -50000, "X", "Y", Some("b"), None);
        const B: Side = ("b", 50000, "Y", "X", Some("a"), None);
        const A1: Side = ("a", -50000, "X", "Y", Some("b"), Some("c1"));
        const B2: Side = ("b", 50000, "Y", "X", Some("a"), Some("c2"));
        const A0: Side = ("a", 0, "X", "Y", Some("b"), None);
        const B0: Side = ("b", 0, "Y", "X", Some("a"), None);
        const C: Side = ("c", -70, "Z", "W", Some("d"), None);
        const D: Side = ("d", 70, "W", "Z", Some("c"), None);
        const AB: Row = ("a", Some("b"), "a", "X", "Y", -5000, None);
        const ZERO: Row = ("a", Some("b"), "a", "X", "Y", 0, None);
        let cases: [(&[Side], &[Row], u32); 22] = [
            (&[A, B], &[AB], 0),
            (&[B, A], &[AB], 0),
            (&[A], &[AB], 0),
            (&[B], &[("a", Some("b"), "b", "X", "Y", -5000, None)], 0),
            (&[A0, B0], &[ZERO], 0),
            (&[B0, A0], &[ZERO], 0),
            (&[A0], &[ZERO], 0),
            (&[B0], &[("a", Some("b"), "b", "X", "Y", 0, None)], 0),
            (&[A, B2], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c2"))], 0),
            (&[B2, A], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c2"))], 0),
            (&[A1, B2], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c1"))], 0),
            (&[B2, A1], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c1"))], 0),
            (&[A1], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c1"))], 0),
            (&[B2], &[("a", Some("b"), "b", "X", "Y", -5000, Some("c2"))], 0),
            (&[("b", 100, "Y", "X", None, None)], &[("b", None, "b", "X", "Y", -10, None)], 0),
            (&[("a", -100, "X", "Y", None, None)], &[("a", None, "a", "X", "Y", -10, None)], 0),
            (&[("a", -50005, "X", "Y", Some("b"), None)], &[("a", Some("b"), "a", "X", "Y", -5001, None)], 1),
            (&[("b", 50005, "Y", "X", Some("a"), None)], &[("a", Some("b"), "b", "X", "Y", -5001, None)], 1),
            (&[("b", 0, "Y", "X", None, None)], &[("b", None, "b", "Y", "X", 0, None)], 0),
            (&[("a", -50005, "X", "Y", Some("b"), None), ("b", 50005, "Y", "X", Some("a"), None)], &[("a", Some("b"), "a", "X", "Y", -5001, None)], 1),
            (&[("b", 50005, "Y", "X", Some("a"), None), ("a", -50005, "X", "Y", Some("b"), None)], &[("a", Some("b"), "a", "X", "Y", -5001, None)], 1),
            (&[B, A, D, C], &[AB, ("c", Some("d"), "c", "Z", "W", -7, None)], 0),
        ];
        let date = |id| NaiveDate::from_ymd_opt(2026, 1, if id == "b" { 2 } else { 1 });
        let mut known = Known::default();
        for id in ["a", "b", "c", "d"] {
            known.payees.insert(format!("p{id}"), format!("name {id}"));
        }
        for (sides, rows, rounded) in cases {
            let input = sides.iter().map(|&(id, amount, account, to, other, category)| Transaction {
                date: date(id).unwrap(),
                memo: Some(format!("memo {id}")),
                cleared: if id == "b" { "uncleared" } else { "reconciled" }.to_string(),
                account_id: account.to_string(),
                payee_id: Some(format!("p{id}")),
                category_id: category.map(str::to_string),
                transfer_account_id: Some(to.to_string()),
                transfer_transaction_id: other.map(str::to_string),
                ..tx(id, amount)
            });
            let want: Vec<TransactionRecord> = rows.iter().map(|&(key, other, from, account, to, cents, category)| TransactionRecord {
                ynab_id: key.to_string(),
                other_ynab_id: other.map(str::to_string),
                account_ynab_id: account.to_string(),
                date: date(from).unwrap(),
                amount_cents: cents,
                payee: Some(format!("name {from}")),
                payee_ynab_id: Some(format!("p{from}")),
                note: Some(format!("memo {from}")),
                category_ynab_id: category.map(str::to_string),
                transfer_account_ynab_id: Some(to.to_string()),
                kind: TxKind::Transfer,
                cleared: from != "b",
            }).collect();
            let out = map_transactions(&plan(vec![], input.collect()), &known);
            assert_eq!(out.upserts, want, "{sides:?}");
            assert_eq!(out.deletes, Vec::<String>::new(), "{sides:?}");
            assert_eq!(out.rounded, rounded, "{sides:?}");
        }
    }

    // R-062, A11, R-032: each rounded transaction amount adds 1; exact amounts add 0.
    #[test]
    fn map_transactions_counts_each_rounded_amount() {
        let cases: [(&[i64], &[i64], u32); 4] = [
            (&[], &[], 0),
            (&[10, -20], &[1, -2], 0),
            (&[-12345], &[-1235], 1),
            (&[15, 10, -4, 20005], &[2, 1, 0, 2001], 3),
        ];
        for (amounts, cents, rounded) in cases {
            let input = amounts.iter().map(|&m| tx("t", m)).collect();
            let out = map_transactions(&plan(vec![], input), &Known::default());
            let got: Vec<i64> = out.upserts.iter().map(|r| r.amount_cents).collect();
            assert_eq!(got, cents, "{amounts:?}");
            assert_eq!(out.rounded, rounded, "{amounts:?}");
        }
    }

    // D-39, ST-15: the values of transactions.kind.
    #[test]
    fn tx_kind_gives_the_stored_value() {
        for (kind, stored) in [
            (TxKind::Normal, "normal"),
            (TxKind::Transfer, "transfer"),
            (TxKind::Starting, "starting"),
        ] {
            assert_eq!(kind.as_str(), stored);
        }
    }
}
