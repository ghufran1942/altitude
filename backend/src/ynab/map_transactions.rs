//! Transaction and payee mapping (pure).

use crate::ynab::model::Known;
use crate::ynab::money::cents_from_milliunits;
use crate::ynab::wire::{PlanDetail, SubTransaction, Transaction};
use chrono::NaiveDate;
use std::collections::{HashMap, HashSet};

/// The payee name of a starting balance transaction (D-26, S2-X8, S1-X24).
const STARTING_BALANCE_PAYEE: &str = "Starting Balance";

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

/// A side of a transfer pair: the side that keys the record, or the other one (D-57).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairSide {
    Kept,
    Other,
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
    /// The one side of a transfer pair that is live in the export. None for a pair with both
    /// sides live, a transfer without a counterpart id and a record that is not a transfer
    /// (R-181).
    pub only_side: Option<PairSide>,
}

/// One part of a split transaction. Ids are YNAB ids.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitRecord {
    pub ynab_id: String,
    pub parent_ynab_id: String,
    pub amount_cents: i64,
    pub category_ynab_id: Option<String>,
    pub transfer_account_ynab_id: Option<String>,
    pub payee: Option<String>,
    pub payee_ynab_id: Option<String>,
    pub note: Option<String>,
    pub sort_hint: Option<i32>,
}

/// One YNAB payee that is not deleted (R-052).
#[derive(Debug, Clone, PartialEq)]
pub struct PayeeRecord {
    pub ynab_id: String,
    pub name: String,
}

/// `deletes`, `split_deletes` and `payee_deletes` hold YNAB ids. Lists keep export order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransactionChanges {
    pub upserts: Vec<TransactionRecord>,
    pub deletes: Vec<String>,
    pub splits: Vec<SplitRecord>,
    pub split_deletes: Vec<String>,
    pub payees: Vec<PayeeRecord>,
    pub payee_deletes: Vec<String>,
    /// Live transactions that are the other side of a split part (R-057).
    pub transfer_counterparts: u32,
    pub rounded: u32,
}

/// Maps the plan's payees (R-052, D-32) and transactions (R-051, R-059). A transfer pair gives one
/// record (R-053). Each subtransaction gives a split record (R-058) or a split delete (R-059).
/// A deleted transaction or subtransaction gives only a delete; its amount is not converted, so
/// it adds nothing to `rounded` (R-062). The same holds for a live transaction that is the other
/// side of a split part: the part carries the transfer (R-057, D-13). A Starting Balance
/// transaction that is not a transfer gives kind `starting` (R-060).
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
    let export_part_ids: HashSet<&str> = plan
        .subtransactions
        .iter()
        .map(|part| part.id.as_str())
        .collect();
    let is_counterpart = |tx: &Transaction| is_part_counterpart(tx, &export_part_ids, known);
    let mapped: Vec<(TransactionRecord, bool)> = plan
        .transactions
        .iter()
        .filter(|tx| !tx.deleted && !is_counterpart(tx))
        .filter_map(|tx| {
            let payee = payee_name(tx.payee_id.as_deref(), &export_payees, known);
            match &tx.transfer_account_id {
                Some(to) => transfer_record(tx, to, payee, &export_transactions),
                None if payee.as_deref() == Some(STARTING_BALANCE_PAYEE) => {
                    Some(starting_record(tx, payee))
                }
                None => Some(plain_record(tx, payee)),
            }
        })
        .collect();
    let mut rounded = mapped.iter().map(|(_, rounded)| u32::from(*rounded)).sum();
    let upserts = mapped.into_iter().map(|(record, _)| record).collect();
    let deletes = plan
        .transactions
        .iter()
        .filter(|tx| tx.deleted || is_counterpart(tx))
        .map(|tx| tx.id.clone())
        .collect();
    let transfer_counterparts = plan
        .transactions
        .iter()
        .map(|tx| u32::from(is_counterpart(tx)))
        .sum();
    let mut splits = Vec::new();
    let mut split_deletes = Vec::new();
    // Parent id -> number of its parts seen so far, deleted ones included (R-058).
    let mut parts_seen: HashMap<&str, i32> = HashMap::new();
    for part in &plan.subtransactions {
        let seen = parts_seen.entry(part.transaction_id.as_str()).or_insert(0);
        let index = *seen;
        *seen += 1;
        if part.deleted {
            split_deletes.push(part.id.clone());
            continue;
        }
        let payee = payee_name(part.payee_id.as_deref(), &export_payees, known);
        let (record, was_rounded) = split_record(part, payee, index);
        splits.push(record);
        rounded += u32::from(was_rounded);
    }
    TransactionChanges {
        upserts,
        deletes,
        splits,
        split_deletes,
        payees,
        payee_deletes,
        transfer_counterparts,
        rounded,
    }
}

/// Whether `tx` is a live transfer whose other side is a subtransaction, in the export (deleted
/// or not) or known from an earlier sync (R-057, S3-D42).
fn is_part_counterpart(tx: &Transaction, export_part_ids: &HashSet<&str>, known: &Known) -> bool {
    if tx.deleted || tx.transfer_account_id.is_none() {
        return false;
    }
    match &tx.transfer_transaction_id {
        Some(id) => export_part_ids.contains(id.as_str()) || known.subtransaction_ids.contains(id),
        None => false,
    }
}

/// The payee name from the export, else from `Known`, else none (R-051, R-058).
fn payee_name(
    payee_id: Option<&str>,
    export_payees: &HashMap<&str, &str>,
    known: &Known,
) -> Option<String> {
    let id = payee_id?;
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
        only_side: None,
    };
    (record, rounded)
}

/// The record of a Starting Balance transaction: kind `starting` and no category (R-060, D-26).
fn starting_record(tx: &Transaction, payee: Option<String>) -> (TransactionRecord, bool) {
    let (record, rounded) = plain_record(tx, payee);
    let starting = TransactionRecord {
        category_ynab_id: None,
        kind: TxKind::Starting,
        ..record
    };
    (starting, rounded)
}

/// The split record of a live subtransaction, and whether its amount was rounded (R-058, D-36,
/// R-062). `index` is its place among the parts of its parent in the export.
fn split_record(part: &SubTransaction, payee: Option<String>, index: i32) -> (SplitRecord, bool) {
    let (amount_cents, rounded) = cents_from_milliunits(part.amount);
    let record = SplitRecord {
        ynab_id: part.id.clone(),
        parent_ynab_id: part.transaction_id.clone(),
        amount_cents,
        category_ynab_id: part.category_id.clone(),
        transfer_account_ynab_id: part.transfer_account_id.clone(),
        payee,
        payee_ynab_id: part.payee_id.clone(),
        note: part.memo.clone(),
        sort_hint: Some(index),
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
        .and_then(|id| export_transactions.get(id).copied());
    let is_kept = is_kept_side(tx, other_side);
    if !is_kept && other_side.is_some() {
        return None;
    }
    let is_other_live = other_side.is_some_and(|other| !other.deleted);
    let only_side = if other_id.is_none() || is_other_live {
        None
    } else if is_kept {
        Some(PairSide::Kept)
    } else {
        Some(PairSide::Other)
    };
    let (ynab_id, other_ynab_id) = match other_id {
        // The kept side is not in the export, but it keys the record (R-055).
        Some(kept_id) if !is_kept => (kept_id, Some(tx.id.clone())),
        other_id => (tx.id.clone(), other_id),
    };
    // A deleted side gives no category (R-180).
    let other_category = other_side
        .filter(|other| !other.deleted)
        .and_then(|other| other.category_id.clone());
    let (record, rounded) = plain_record(tx, payee);
    let transfer = TransactionRecord {
        ynab_id,
        other_ynab_id,
        category_ynab_id: record.category_ynab_id.or(other_category), // R-056
        transfer_account_ynab_id: Some(to.to_string()),
        kind: TxKind::Transfer,
        only_side,
        ..record
    };
    // The record is written from the account that the money leaves (R-179). Amount 0 stays on
    // the account of the kept side.
    if tx.amount < 0 || (tx.amount == 0 && is_kept) {
        return Some((transfer, rounded));
    }
    let mirrored = TransactionRecord {
        account_ynab_id: to.to_string(),
        amount_cents: -transfer.amount_cents,
        transfer_account_ynab_id: Some(tx.account_id.clone()),
        ..transfer
    };
    Some((mirrored, rounded))
}

/// Whether `tx` is the side of a transfer that keys the record (R-053, R-054, R-179, D-12).
/// With `other_side` in the export, deleted or not, it is the only side with a negative amount,
/// else the side with the smaller id. Alone, `tx` is kept with a negative amount, or with
/// amount 0 when its id is the smaller one or it has no counterpart id.
fn is_kept_side(tx: &Transaction, other_side: Option<&Transaction>) -> bool {
    let has_smaller_id = match &tx.transfer_transaction_id {
        Some(other_id) => tx.id.cmp(other_id).is_lt(),
        None => true,
    };
    let is_negative = tx.amount < 0;
    match other_side {
        Some(other) if is_negative != (other.amount < 0) => is_negative,
        Some(_) => has_smaller_id,
        None => is_negative || (tx.amount == 0 && has_smaller_id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::wire::{Payee, SubTransaction, Transaction};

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
                only_side: None,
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
        // Every record of a case has the same `only_side` (R-181).
        type Case = (&'static [Side], &'static [Row], u32, Option<PairSide>);
        const KEPT: Option<PairSide> = Some(PairSide::Kept);
        const OTHER: Option<PairSide> = Some(PairSide::Other);
        let cases: [Case; 22] = [
            (&[A, B], &[AB], 0, None),
            (&[B, A], &[AB], 0, None),
            (&[A], &[AB], 0, KEPT),
            (&[B], &[("a", Some("b"), "b", "X", "Y", -5000, None)], 0, OTHER),
            (&[A0, B0], &[ZERO], 0, None),
            (&[B0, A0], &[ZERO], 0, None),
            (&[A0], &[ZERO], 0, KEPT),
            (&[B0], &[("a", Some("b"), "b", "X", "Y", 0, None)], 0, OTHER),
            (&[A, B2], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c2"))], 0, None),
            (&[B2, A], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c2"))], 0, None),
            (&[A1, B2], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c1"))], 0, None),
            (&[B2, A1], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c1"))], 0, None),
            (&[A1], &[("a", Some("b"), "a", "X", "Y", -5000, Some("c1"))], 0, KEPT),
            (&[B2], &[("a", Some("b"), "b", "X", "Y", -5000, Some("c2"))], 0, OTHER),
            (&[("b", 100, "Y", "X", None, None)], &[("b", None, "b", "X", "Y", -10, None)], 0, None),
            (&[("a", -100, "X", "Y", None, None)], &[("a", None, "a", "X", "Y", -10, None)], 0, None),
            (&[("a", -50005, "X", "Y", Some("b"), None)], &[("a", Some("b"), "a", "X", "Y", -5001, None)], 1, KEPT),
            (&[("b", 50005, "Y", "X", Some("a"), None)], &[("a", Some("b"), "b", "X", "Y", -5001, None)], 1, OTHER),
            (&[("b", 0, "Y", "X", None, None)], &[("b", None, "b", "Y", "X", 0, None)], 0, None),
            (&[("a", -50005, "X", "Y", Some("b"), None), ("b", 50005, "Y", "X", Some("a"), None)], &[("a", Some("b"), "a", "X", "Y", -5001, None)], 1, None),
            (&[("b", 50005, "Y", "X", Some("a"), None), ("a", -50005, "X", "Y", Some("b"), None)], &[("a", Some("b"), "a", "X", "Y", -5001, None)], 1, None),
            (&[B, A, D, C], &[AB, ("c", Some("d"), "c", "Z", "W", -7, None)], 0, None),
        ];
        let date = |id| NaiveDate::from_ymd_opt(2026, 1, if id == "b" { 2 } else { 1 });
        let mut known = Known::default();
        for id in ["a", "b", "c", "d"] {
            known.payees.insert(format!("p{id}"), format!("name {id}"));
        }
        for (sides, rows, rounded, only_side) in cases {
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
                only_side,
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

    // R-058, R-059, R-062, D-14, D-36, A19, S3-I311 to S3-I322: each live part gives one record,
    // in export order, with its own values and none of its parent's. The sort hint is the index
    // among all parts of its parent in the export. A deleted part gives only a split delete.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_maps_each_subtransaction_to_a_split_or_a_split_delete() {
        // (id, parent, milliunits, memo, payee id, category, transfer account)
        // then (cents, payee name, sort hint), or none for a deleted part.
        // Parent t3 is deleted, t9 is not in the export, t4 has no parts.
        let cases = [
            (("s8", "t2", -60000, Some("Caf\u{e9} \"\\\n"), Some("p1"), Some("c1"), None), Some((-6000, Some("Shop"), 0))),
            (("s2", "t1", -40005, None, Some("p2"), None, Some("Y")), Some((-4001, Some("Cafe"), 0))),
            (("s9", "t2", -12345, None, None, Some("c2"), None), None),
            (("s7", "t1", 0, Some(""), Some("p3"), Some("c2"), None), Some((0, None, 1))),
            (("s1", "t2", 15, None, Some("p4"), None, None), Some((2, Some("New name"), 2))),
            (("s6", "t3", 10, None, None, None, None), Some((1, None, 0))),
            (("s5", "t3", 25, None, None, None, None), None),
            (("s4", "t9", -14, Some("m4"), None, None, None), Some((-1, None, 0))),
        ];
        let payees = [("p1", "Shop"), ("p4", "New name")].map(|(id, name)| Payee {
            id: id.to_string(),
            name: name.to_string(),
            transfer_account_id: None,
            deleted: false,
            hidden: false,
        });
        let mut known = Known::default();
        for (id, name) in [("p2", "Cafe"), ("p4", "Old name")] {
            known.payees.insert(id.to_string(), name.to_string());
        }
        let parents = [("t1", -40005, false), ("t2", -60000, false), ("t3", -12345, true), ("t4", 10, false)]
            .map(|(id, amount, deleted)| Transaction {
                memo: Some("parent".to_string()),
                payee_id: Some("p1".to_string()),
                category_id: Some("c0".to_string()),
                deleted,
                ..tx(id, amount)
            });
        let mut parts = vec![];
        let mut want = vec![];
        let mut gone = vec![];
        for ((id, parent, amount, memo, payee_id, category, to), expected) in cases {
            parts.push(SubTransaction {
                id: id.to_string(),
                transaction_id: parent.to_string(),
                amount,
                memo: memo.map(str::to_string),
                payee_id: payee_id.map(str::to_string),
                category_id: category.map(str::to_string),
                transfer_account_id: to.map(str::to_string),
                transfer_transaction_id: to.map(|_| "u".to_string()),
                deleted: expected.is_none(),
            });
            match expected {
                None => gone.push(id),
                Some((cents, name, hint)) => want.push(SplitRecord {
                    ynab_id: id.to_string(),
                    parent_ynab_id: parent.to_string(),
                    amount_cents: cents,
                    category_ynab_id: category.map(str::to_string),
                    transfer_account_ynab_id: to.map(str::to_string),
                    payee: name.map(str::to_string),
                    payee_ynab_id: payee_id.map(str::to_string),
                    note: memo.map(str::to_string),
                    sort_hint: Some(hint),
                }),
            }
        }
        let whole = plan(payees.to_vec(), parents.to_vec());
        let alone = map_transactions(&whole, &known);
        assert_eq!((alone.splits, alone.split_deletes, alone.rounded), (vec![], vec![], 1));
        let out = map_transactions(&PlanDetail { subtransactions: parts, ..whole }, &known);
        assert_eq!(out.splits, want);
        assert_eq!(out.split_deletes, gone);
        // Parts change no transaction record and no transaction delete.
        assert_eq!((out.upserts, out.deletes), (alone.upserts, alone.deletes));
        // One rounded parent and three rounded live parts; deleted rows add nothing.
        assert_eq!(out.rounded, 4);
    }

    // R-057, D-13, S2-X18, S3-D42, A97, A108: a live transaction whose counterpart is a
    // subtransaction gives no record, only a delete of its own id in export order, on either sign.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_turns_counterparts_of_split_parts_into_deletes() {
        // (id, milliunits, has a transfer account, counterpart id, deleted)
        type Tx = (&'static str, i64, bool, &'static str, bool);
        const U: Tx = ("u", 50005, true, "s1", false);
        const LIVE: &[(&str, bool)] = &[("s1", false)];
        // (transactions, (part id, deleted) in the export, known part ids) then
        // (records as (key, kind, cents), deletes, transfer_counterparts, rounded)
        type Case = (&'static [Tx], &'static [(&'static str, bool)], &'static [&'static str],
            &'static [(&'static str, TxKind, i64)], &'static [&'static str], u32, u32);
        let cases: [Case; 10] = [
            (&[U], LIVE, &[], &[], &["u"], 1, 0),
            (&[U], &[], &["s1"], &[], &["u"], 1, 0),
            (&[U], LIVE, &["s1"], &[], &["u"], 1, 0),
            (&[U], &[("s1", true)], &[], &[], &["u"], 1, 0),
            (&[("u", -50005, true, "s1", false)], LIVE, &[], &[], &["u"], 1, 0),
            (&[("u", 0, true, "z1", false)], &[], &["z1"], &[], &["u"], 1, 0),
            (&[("u", 50005, true, "s1", true)], LIVE, &["s1"], &[], &["u"], 0, 0),
            (&[("u", 50005, false, "s1", false)], LIVE, &["s1"], &[("u", TxKind::Normal, 5001)], &[], 0, 1),
            (&[("u", 50005, true, "b", false)], LIVE, &["s1"], &[("b", TxKind::Transfer, -5001)], &[], 0, 1),
            (&[("t0", 10, false, "", true), U, ("v", -10, true, "s2", false), ("t9", 10, false, "", true)],
                LIVE, &["s2"], &[], &["t0", "u", "v", "t9"], 2, 0),
        ];
        for (txs, parts, known_ids, records, deletes, counterparts, rounded) in cases {
            let input = txs.iter().map(|&(id, amount, transfer, other, deleted)| Transaction {
                transfer_account_id: transfer.then(|| "X".to_string()),
                transfer_transaction_id: Some(other.to_string()),
                deleted,
                ..tx(id, amount)
            });
            let subtransactions = parts.iter().map(|&(id, deleted)| SubTransaction {
                id: id.to_string(),
                transaction_id: "p1".to_string(),
                amount: -50000,
                memo: None,
                payee_id: None,
                category_id: None,
                transfer_account_id: Some("Y".to_string()),
                transfer_transaction_id: Some("u".to_string()),
                deleted,
            });
            let whole = PlanDetail { subtransactions: subtransactions.collect(), ..plan(vec![], input.collect()) };
            let mut known = Known::default();
            known.subtransaction_ids.extend(known_ids.iter().map(|id| id.to_string()));
            let out = map_transactions(&whole, &known);
            let got: Vec<_> = out.upserts.iter().map(|r| (r.ynab_id.as_str(), r.kind, r.amount_cents)).collect();
            assert_eq!(got, records, "{txs:?} {parts:?} {known_ids:?}");
            assert_eq!(out.deletes, deletes, "{txs:?} {parts:?} {known_ids:?}");
            assert_eq!((out.transfer_counterparts, out.rounded), (counterparts, rounded), "{txs:?} {parts:?} {known_ids:?}");
            // The part itself stays a split record or a split delete.
            let live: Vec<&str> = parts.iter().filter(|p| !p.1).map(|p| p.0).collect();
            let gone: Vec<&str> = parts.iter().filter(|p| p.1).map(|p| p.0).collect();
            assert_eq!(out.splits.iter().map(|s| s.ynab_id.as_str()).collect::<Vec<_>>(), live);
            assert_eq!(out.split_deletes, gone);
        }
    }

    // R-060, A14, D-26, S2-X8, S1-X24: the exact payee name gives kind starting with no
    // category, on any sign, and changes no other field. R-051: the export name wins over
    // Known. R-062: the amount still counts when rounded.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_maps_the_starting_balance_payee_to_kind_starting() {
        // (payee id, name in the export, name in Known, milliunits) then (cents, is starting)
        type Name = Option<&'static str>;
        let cases: [(Name, Name, Name, i64, i64, bool); 11] = [
            (Some("p1"), Some("Starting Balance"), None, 125000, 12500, true),
            (Some("p2"), None, Some("Starting Balance"), -12345, -1235, true),
            (Some("p3"), Some("Starting Balance"), Some("Shop"), 0, 0, true),
            (Some("p4"), Some("Shop"), Some("Starting Balance"), 10, 1, false),
            (Some("p5"), Some("Starting Balance 2"), None, 10, 1, false),
            (Some("p6"), Some("starting balance"), None, 10, 1, false),
            (Some("p7"), Some("Starting Balance "), None, 10, 1, false),
            (Some("p8"), Some(" Starting Balance"), None, 10, 1, false),
            (Some("p9"), Some(""), None, 10, 1, false),
            (Some("p10"), None, None, 10, 1, false),
            (None, None, None, 10, 1, false),
        ];
        for (payee_id, exported, earlier, amount, cents, starting) in cases {
            let payees = payee_id.zip(exported).map(|(id, name)| Payee {
                id: id.to_string(),
                name: name.to_string(),
                transfer_account_id: None,
                deleted: false,
                hidden: false,
            });
            let mut known = Known::default();
            known.payees.extend(payee_id.zip(earlier).map(|(id, name)| (id.to_string(), name.to_string())));
            let input = Transaction {
                memo: Some("m".to_string()),
                payee_id: payee_id.map(str::to_string),
                category_id: Some("c0".to_string()),
                ..tx("t", amount)
            };
            let want = TransactionRecord {
                ynab_id: "t".to_string(),
                other_ynab_id: None,
                account_ynab_id: "x".to_string(),
                date: input.date,
                amount_cents: cents,
                payee: exported.or(earlier).map(str::to_string),
                payee_ynab_id: payee_id.map(str::to_string),
                note: Some("m".to_string()),
                category_ynab_id: (!starting).then(|| "c0".to_string()),
                transfer_account_ynab_id: None,
                kind: if starting { TxKind::Starting } else { TxKind::Normal },
                cleared: true,
                only_side: None,
            };
            let out = map_transactions(&plan(payees.into_iter().collect(), vec![input]), &known);
            assert_eq!(out.upserts, vec![want], "{payee_id:?}");
            assert_eq!(out.deletes, Vec::<String>::new(), "{payee_id:?}");
            assert_eq!(out.rounded, u32::from(amount % 10 != 0), "{payee_id:?}");
        }
    }

    // R-060, R-059, R-058, D-58: a deleted starting transaction gives only a delete. A split
    // part stays a split record under a starting parent (R-193 skips it later), and the payee
    // of a part does not set the kind of its parent.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_keeps_deletes_and_parts_of_starting_transactions() {
        let mut known = Known::default();
        known.payees.insert("p1".to_string(), "Starting Balance".to_string());
        let input = |id, payee: Option<&str>, deleted| Transaction {
            payee_id: payee.map(str::to_string),
            category_id: Some("c0".to_string()),
            deleted,
            ..tx(id, -12345)
        };
        let part = |id: &str, parent: &str, payee: Option<&str>| SubTransaction {
            id: id.to_string(),
            transaction_id: parent.to_string(),
            amount: -10,
            memo: None,
            payee_id: payee.map(str::to_string),
            category_id: Some("c1".to_string()),
            transfer_account_id: None,
            transfer_transaction_id: None,
            deleted: false,
        };
        let whole = PlanDetail {
            subtransactions: vec![part("s1", "t1", None), part("s2", "t2", Some("p1"))],
            ..plan(vec![], vec![input("t0", Some("p1"), true), input("t1", Some("p1"), false), input("t2", None, false)])
        };
        let out = map_transactions(&whole, &known);
        assert_eq!(out.deletes, ["t0"]);
        let records: Vec<_> = out.upserts.iter().map(|r| (r.ynab_id.as_str(), r.kind, r.category_ynab_id.as_deref())).collect();
        assert_eq!(records, [("t1", TxKind::Starting, None), ("t2", TxKind::Normal, Some("c0"))]);
        let parts: Vec<_> = out.splits.iter().map(|s| (s.parent_ynab_id.as_str(), s.category_ynab_id.as_deref())).collect();
        assert_eq!(parts, [("t1", Some("c1")), ("t2", Some("c1"))]);
        assert_eq!(out.rounded, 2);
    }

    /// Maps `sides` with the deleted ids in `gone`. The date, note, payee and cleared state of each
    /// side come from its id, so that a record shows which side gave them.
    fn map_sides(sides: &[Side], gone: &[&str], payee: Option<&str>) -> TransactionChanges {
        let input = sides
            .iter()
            .map(|&(id, amount, account, to, other, category)| Transaction {
                date: side_date(id),
                memo: Some(format!("memo {id}")),
                cleared: if id == "b" { "uncleared" } else { "reconciled" }.to_string(),
                account_id: account.to_string(),
                payee_id: Some(format!("p{id}")),
                category_id: category.map(str::to_string),
                transfer_account_id: Some(to.to_string()),
                transfer_transaction_id: other.map(str::to_string),
                deleted: gone.contains(&id),
                ..tx(id, amount)
            });
        let mut known = Known::default();
        for id in ["a", "b"] {
            let name = payee.map_or_else(|| format!("name {id}"), str::to_string);
            known.payees.insert(format!("p{id}"), name);
        }
        map_transactions(&plan(vec![], input.collect()), &known)
    }

    fn side_date(id: &str) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 1, if id == "b" { 2 } else { 1 }).unwrap()
    }

    /// The transfer record that `row` describes, for the input of `map_sides`.
    fn side_record(
        row: Row,
        payee: Option<&str>,
        only_side: Option<PairSide>,
    ) -> TransactionRecord {
        let (key, other, from, account, to, cents, category) = row;
        TransactionRecord {
            ynab_id: key.to_string(),
            other_ynab_id: other.map(str::to_string),
            account_ynab_id: account.to_string(),
            date: side_date(from),
            amount_cents: cents,
            payee: Some(payee.map_or_else(|| format!("name {from}"), str::to_string)),
            payee_ynab_id: Some(format!("p{from}")),
            note: Some(format!("memo {from}")),
            category_ynab_id: category.map(str::to_string),
            transfer_account_ynab_id: Some(to.to_string()),
            kind: TxKind::Transfer,
            cleared: from != "b",
            only_side,
        }
    }

    // R-179, R-053, R-054, R-056, R-062, D-12, A96, ST-28, S3-D36, S3-D37: two live sides give
    // exactly one record for any signs, in either export order. Without exactly one negative
    // side, the smaller id keys the record and gives its values, and the record is written from
    // the account that the money of that side leaves. A pair counts in `rounded` once.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_gives_one_record_for_a_pair_whatever_the_signs() {
        // (milliunits of a, category of a, milliunits of b, category of b), record, rounded.
        // `a` is on account X with transfer account Y, `b` the reverse.
        type Cat = Option<&'static str>;
        type Pair = (i64, Cat, i64, Cat);
        let cases: [(Pair, Row, u32); 14] = [
            ((50000, None, 50000, None), ("a", Some("b"), "a", "Y", "X", -5000, None), 0),
            ((-50000, None, -50000, None), ("a", Some("b"), "a", "X", "Y", -5000, None), 0),
            ((0, None, 50000, None), ("a", Some("b"), "a", "X", "Y", 0, None), 0),
            ((50000, None, 0, None), ("a", Some("b"), "a", "Y", "X", -5000, None), 0),
            // One negative side keys the record, also against 0.
            ((0, None, -50000, None), ("b", Some("a"), "b", "Y", "X", -5000, None), 0),
            ((-50000, None, 0, None), ("a", Some("b"), "a", "X", "Y", -5000, None), 0),
            // The amount is that of the smaller id.
            ((70000, None, 50000, None), ("a", Some("b"), "a", "Y", "X", -7000, None), 0),
            ((-70000, None, -50000, None), ("a", Some("b"), "a", "X", "Y", -7000, None), 0),
            // R-056: the category of the keying side, else of the other side.
            ((50000, Some("c1"), 50000, Some("c2")), ("a", Some("b"), "a", "Y", "X", -5000, Some("c1")), 0),
            ((50000, None, 50000, Some("c2")), ("a", Some("b"), "a", "Y", "X", -5000, Some("c2")), 0),
            ((-50000, Some("c1"), -50000, Some("c2")), ("a", Some("b"), "a", "X", "Y", -5000, Some("c1")), 0),
            ((-50000, None, -50000, Some("c2")), ("a", Some("b"), "a", "X", "Y", -5000, Some("c2")), 0),
            ((50005, None, 50005, None), ("a", Some("b"), "a", "Y", "X", -5001, None), 1),
            ((-50005, None, -50005, None), ("a", Some("b"), "a", "X", "Y", -5001, None), 1),
        ];
        for ((amount_a, category_a, amount_b, category_b), row, rounded) in cases {
            let a: Side = ("a", amount_a, "X", "Y", Some("b"), category_a);
            let b: Side = ("b", amount_b, "Y", "X", Some("a"), category_b);
            for sides in [[a, b], [b, a]] {
                let out = map_sides(&sides, &[], None);
                assert_eq!(out.upserts, vec![side_record(row, None, None)], "{sides:?}");
                assert_eq!(out.deletes, Vec::<String>::new(), "{sides:?}");
                assert_eq!(out.rounded, rounded, "{sides:?}");
            }
        }
    }

    // R-180, R-179, R-059, R-062, D-12, A96, A103: a deleted side gives no category to the
    // record of the live side, and only its delete. When the side that keys the record is
    // deleted, the live side gives no record. A deleted side adds nothing to `rounded`.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_takes_no_category_from_a_deleted_side() {
        // (milliunits of a, category of a, milliunits of b), deleted id, record.
        // The category of `b` is c2 and that of `a` in the last three rows is c1.
        type Cat = Option<&'static str>;
        type Pair = (i64, Cat, i64);
        let cases: [(Pair, &str, Option<Row>); 9] = [
            ((-50000, None, 50000), "b", Some(("a", Some("b"), "a", "X", "Y", -5000, None))),
            ((0, None, 0), "b", Some(("a", Some("b"), "a", "X", "Y", 0, None))),
            ((50000, None, 50000), "b", Some(("a", Some("b"), "a", "Y", "X", -5000, None))),
            ((-50000, None, -50000), "b", Some(("a", Some("b"), "a", "X", "Y", -5000, None))),
            ((-50000, Some("c1"), 50000), "b", Some(("a", Some("b"), "a", "X", "Y", -5000, Some("c1")))),
            ((-50000, None, -50000), "a", None),
            ((50000, None, 50000), "a", None),
            ((0, Some("c1"), 0), "a", None),
            ((-50005, Some("c1"), -50005), "a", None),
        ];
        for ((amount_a, category_a, amount_b), gone, row) in cases {
            let a: Side = ("a", amount_a, "X", "Y", Some("b"), category_a);
            let b: Side = ("b", amount_b, "Y", "X", Some("a"), Some("c2"));
            for sides in [[a, b], [b, a]] {
                let out = map_sides(&sides, &[gone], None);
                let want: Vec<_> = row
                    .into_iter()
                    .map(|row| side_record(row, None, Some(PairSide::Kept)))
                    .collect();
                assert_eq!(out.upserts, want, "{sides:?} deleted {gone}");
                assert_eq!(out.deletes, [gone], "{sides:?} deleted {gone}");
                assert_eq!(out.rounded, 0, "{sides:?} deleted {gone}");
            }
        }
    }

    // R-060, A125, R-056, R-179: a transfer with the payee `Starting Balance` stays a transfer,
    // with its transfer account, category and payee, from one side or from a pair.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_keeps_a_starting_balance_transfer_as_a_transfer() {
        const PAYEE: Option<&str> = Some("Starting Balance");
        type Case = (&'static [Side], Row, Option<PairSide>);
        let cases: [Case; 4] = [
            (&[("a", -50000, "X", "Y", Some("b"), Some("c0"))], ("a", Some("b"), "a", "X", "Y", -5000, Some("c0")), Some(PairSide::Kept)),
            (&[("b", 50000, "Y", "X", Some("a"), Some("c0"))], ("a", Some("b"), "b", "X", "Y", -5000, Some("c0")), Some(PairSide::Other)),
            (&[("a", -50000, "X", "Y", Some("b"), None), ("b", 50000, "Y", "X", Some("a"), Some("c2"))],
                ("a", Some("b"), "a", "X", "Y", -5000, Some("c2")), None),
            (&[("a", 50000, "X", "Y", Some("b"), None), ("b", 50000, "Y", "X", Some("a"), None)],
                ("a", Some("b"), "a", "Y", "X", -5000, None), None),
        ];
        for (sides, row, only_side) in cases {
            let out = map_sides(sides, &[], PAYEE);
            assert_eq!(out.upserts, vec![side_record(row, PAYEE, only_side)], "{sides:?}");
        }
    }

    // R-181, D-57, A96, S3-D36, S3-D37: `only_side` names the one live side of a pair with a
    // counterpart id: `Kept` for the side that keys the record (R-053, R-054, R-179), else
    // `Other`. A pair with both sides live and a transfer without a counterpart id give none.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_names_the_only_live_side_of_a_pair() {
        const fn a(amount: i64) -> Side {
            ("a", amount, "X", "Y", Some("b"), None)
        }
        const fn b(amount: i64) -> Side {
            ("b", amount, "Y", "X", Some("a"), None)
        }
        const KEPT: Option<PairSide> = Some(PairSide::Kept);
        const OTHER: Option<PairSide> = Some(PairSide::Other);
        // (sides in the export, deleted ids) then (record key, only side)
        type Case<'a> = (&'a [Side], &'a [&'a str], &'a str, Option<PairSide>);
        let cases: [Case; 15] = [
            (&[a(-50000)], &[], "a", KEPT),
            (&[b(50000)], &[], "a", OTHER),
            // The negative side keys the record, whichever id it has.
            (&[b(-50000)], &[], "b", KEPT),
            (&[a(50000)], &[], "b", OTHER),
            // Amount 0: the smaller id keys the record.
            (&[a(0)], &[], "a", KEPT),
            (&[b(0)], &[], "a", OTHER),
            (&[a(-50000), b(50000)], &[], "a", None),
            (&[b(50000), a(-50000)], &[], "a", None),
            (&[a(0), b(0)], &[], "a", None),
            (&[a(50000), b(50000)], &[], "a", None),
            (&[a(-50000), b(50000)], &["b"], "a", KEPT),
            (&[b(50000), a(-50000)], &["b"], "a", KEPT),
            (&[("a", -50000, "X", "Y", None, None)], &[], "a", None),
            (&[("b", 50000, "Y", "X", None, None)], &[], "b", None),
            (&[("a", 0, "X", "Y", None, None)], &[], "a", None),
        ];
        for (sides, gone, key, only_side) in cases {
            let out = map_sides(sides, gone, None);
            let got: Vec<_> = out.upserts.iter().map(|r| (r.ynab_id.as_str(), r.only_side)).collect();
            assert_eq!(got, [(key, only_side)], "{sides:?} deleted {gone:?}");
        }
    }

    // R-181, R-051, R-060: a record that is not a transfer has no `only_side`, also with a
    // counterpart id and no transfer account. Each record of one export has its own value.
    #[test]
    #[rustfmt::skip]
    fn map_transactions_sets_only_side_for_each_record_of_an_export() {
        let mut known = Known::default();
        known.payees.insert("p1".to_string(), "Starting Balance".to_string());
        let transfer = |id: &str, amount, other: &str| Transaction {
            transfer_account_id: Some("Y".to_string()),
            transfer_transaction_id: Some(other.to_string()),
            ..tx(id, amount)
        };
        let input = vec![
            tx("plain", -10),
            Transaction { transfer_transaction_id: Some("gone".to_string()), ..tx("linked", -10) },
            Transaction { payee_id: Some("p1".to_string()), ..tx("start", 10) },
            transfer("c", -10, "d"),
            transfer("f", 10, "e"),
            transfer("g", -10, "h"),
            transfer("h", 10, "g"),
        ];
        let out = map_transactions(&plan(vec![], input), &known);
        let got: Vec<_> = out.upserts.iter().map(|r| (r.ynab_id.as_str(), r.only_side)).collect();
        let want = [
            ("plain", None),
            ("linked", None),
            ("start", None),
            ("c", Some(PairSide::Kept)),
            ("e", Some(PairSide::Other)),
            ("g", None),
        ];
        assert_eq!(got, want);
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
