//! Wire types for YNAB API responses (pure).

use chrono::NaiveDate;
use serde::Deserialize;

/// A transaction (S3-I245 to S3-I265). Ids stay strings (R-019, K20); `cleared` stays a string
/// so that a value S3 does not list still parses (R-018, D-35, S3-I402).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Transaction {
    pub id: String,
    /// Calendar date, `YYYY-MM-DD` (S3-I247).
    pub date: NaiveDate,
    /// Milliunits (S3-I248).
    pub amount: i64,
    #[serde(default)]
    pub memo: Option<String>,
    pub cleared: String,
    pub approved: bool,
    pub account_id: String,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub transfer_account_id: Option<String>,
    #[serde(default)]
    pub transfer_transaction_id: Option<String>,
    pub deleted: bool,
}

/// A part of a split transaction (S3-I311 to S3-I322). Ids stay strings (R-019, K20).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SubTransaction {
    pub id: String,
    pub transaction_id: String,
    /// Milliunits (S3-I314).
    pub amount: i64,
    #[serde(default)]
    pub memo: Option<String>,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub transfer_account_id: Option<String>,
    #[serde(default)]
    pub transfer_transaction_id: Option<String>,
    pub deleted: bool,
}

/// One entry of the plan list (S3-I76 to S3-I78).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlanSummary {
    pub id: String,
    pub name: String,
}

/// The `error` object of an error response (S3-I56 to S3-I60).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ErrorDetail {
    pub id: String,
    pub name: String,
    pub detail: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    const UUID_A: &str = "11111111-1111-4111-8111-111111111111";

    // R-017, S3-I249, S3-I255, S3-I256, S1-R19: null nullable fields are None.
    #[test]
    fn transaction_null_memo_payee_and_category_parse_as_none() {
        let json = format!(
            r#"{{"id":"t1","date":"2026-02-10","amount":-12340,"memo":null,
            "cleared":"cleared","approved":true,"account_id":"{UUID_A}",
            "payee_id":null,"category_id":null,"transfer_account_id":null,
            "transfer_transaction_id":null,"deleted":false}}"#
        );
        let t: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(t.id, "t1");
        assert_eq!(t.amount, -12340);
        assert_eq!(t.memo, None);
        assert_eq!(t.payee_id, None);
        assert_eq!(t.category_id, None);
        assert_eq!(t.transfer_account_id, None);
        assert_eq!(t.transfer_transaction_id, None);
        assert!(!t.deleted);
    }

    // R-017, S3-I249, S3-I255: present values are kept (a stub returning None fails).
    #[test]
    fn transaction_present_memo_payee_and_category_are_kept() {
        let json = format!(
            r#"{{"id":"t1","date":"2026-02-10","amount":5000,"memo":"rent",
            "cleared":"uncleared","approved":false,"account_id":"{UUID_A}",
            "payee_id":"p1","category_id":"c1","transfer_account_id":"a2",
            "transfer_transaction_id":"t2","deleted":true}}"#
        );
        let t: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(t.memo.as_deref(), Some("rent"));
        assert_eq!(t.payee_id.as_deref(), Some("p1"));
        assert_eq!(t.category_id.as_deref(), Some("c1"));
        assert_eq!(t.transfer_account_id.as_deref(), Some("a2"));
        assert_eq!(t.transfer_transaction_id.as_deref(), Some("t2"));
        assert_eq!(t.account_id, UUID_A);
        assert!(t.deleted);
    }

    // R-017, S3-I249: a nullable field absent from the JSON is also None.
    #[test]
    fn transaction_absent_nullable_fields_parse_as_none() {
        let json = format!(
            r#"{{"id":"t1","date":"2026-02-10","amount":1,"cleared":"cleared",
            "approved":true,"account_id":"{UUID_A}","deleted":false}}"#
        );
        let t: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(t.memo, None);
        assert_eq!(t.payee_id, None);
        assert_eq!(t.category_id, None);
    }

    // R-017, S3-I315, S3-I316, S3-I318: subtransaction nulls.
    #[test]
    fn subtransaction_null_fields_parse_as_none() {
        let json = r#"{"id":"s1","transaction_id":"t1","amount":-300,"memo":null,
            "payee_id":null,"category_id":null,"transfer_account_id":null,
            "transfer_transaction_id":null,"deleted":false}"#;
        let s: SubTransaction = serde_json::from_str(json).unwrap();
        assert_eq!(s.id, "s1");
        assert_eq!(s.transaction_id, "t1");
        assert_eq!(s.amount, -300);
        assert_eq!(s.memo, None);
        assert_eq!(s.payee_id, None);
        assert_eq!(s.category_id, None);
        assert_eq!(s.transfer_account_id, None);
        assert_eq!(s.transfer_transaction_id, None);
    }

    // R-017, S3-I315, S3-I316, S3-I318: present subtransaction values are kept.
    #[test]
    fn subtransaction_present_values_are_kept() {
        let json = r#"{"id":"s1","transaction_id":"t1","amount":-300,"memo":"half",
            "payee_id":"p1","category_id":"c1","transfer_account_id":"a2",
            "transfer_transaction_id":"t2","deleted":true}"#;
        let s: SubTransaction = serde_json::from_str(json).unwrap();
        assert_eq!(s.memo.as_deref(), Some("half"));
        assert_eq!(s.payee_id.as_deref(), Some("p1"));
        assert_eq!(s.category_id.as_deref(), Some("c1"));
        assert_eq!(s.transfer_account_id.as_deref(), Some("a2"));
        assert_eq!(s.transfer_transaction_id.as_deref(), Some("t2"));
        assert!(s.deleted);
    }

    // R-018, S3-I402, D-35: an unlisted cleared value parses and is kept as a string.
    #[test]
    fn transaction_unlisted_cleared_value_is_kept_as_string() {
        let json = format!(
            r#"{{"id":"t1","date":"2026-02-10","amount":1,"cleared":"pending",
            "approved":true,"account_id":"{UUID_A}","deleted":false}}"#
        );
        let t: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(t.cleared, "pending");
    }

    // R-019, S3-I246, S3-I312, K20: ids that are not UUIDs are kept verbatim.
    #[test]
    fn transaction_and_subtransaction_ids_are_kept_as_strings() {
        let json = format!(
            r#"{{"id":"abc","date":"2026-02-10","amount":1,"cleared":"cleared",
            "approved":true,"account_id":"{UUID_A}","deleted":false}}"#
        );
        let t: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(t.id, "abc");

        let json = r#"{"id":"abc","transaction_id":"not-a-uuid","amount":1,"deleted":false}"#;
        let s: SubTransaction = serde_json::from_str(json).unwrap();
        assert_eq!(s.id, "abc");
        assert_eq!(s.transaction_id, "not-a-uuid");
    }

    // R-019, S3-I247: date is a calendar date.
    #[test]
    fn transaction_date_parses_as_calendar_date() {
        let json = format!(
            r#"{{"id":"t1","date":"2026-02-28","amount":1,"cleared":"cleared",
            "approved":true,"account_id":"{UUID_A}","deleted":false}}"#
        );
        let t: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(t.date, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }

    // R-019, S3-I247: a date that does not exist is a parse error. The
    // YnabError::Parse wrapping belongs to the client (Y02); here the wire
    // type must reject the value with a data error naming the date problem.
    #[test]
    fn transaction_impossible_date_is_rejected() {
        let json = format!(
            r#"{{"id":"t1","date":"2026-02-30","amount":1,"cleared":"cleared",
            "approved":true,"account_id":"{UUID_A}","deleted":false}}"#
        );
        let err = serde_json::from_str::<Transaction>(&json).unwrap_err();
        assert!(err.is_data(), "{err}");
        assert!(err.to_string().contains("input is out of range"), "{err}");
    }

    // R-019: a malformed date string is rejected.
    #[test]
    fn transaction_non_date_string_is_rejected() {
        let json = format!(
            r#"{{"id":"t1","date":"yesterday","amount":1,"cleared":"cleared",
            "approved":true,"account_id":"{UUID_A}","deleted":false}}"#
        );
        let err = serde_json::from_str::<Transaction>(&json).unwrap_err();
        assert!(err.is_data(), "{err}");
    }

    // R-019: a transaction without an id is refused.
    #[test]
    fn transaction_without_id_is_rejected() {
        let json = format!(
            r#"{{"date":"2026-02-10","amount":1,"cleared":"cleared",
            "approved":true,"account_id":"{UUID_A}","deleted":false}}"#
        );
        let err = serde_json::from_str::<Transaction>(&json).unwrap_err();
        assert!(err.to_string().contains("missing field `id`"), "{err}");
    }

    // R-017, S3-I77, S3-I78: a plan list entry needs only id and name.
    #[test]
    fn plan_summary_with_only_id_and_name_parses() {
        let json = format!(r#"{{"id":"{UUID_A}","name":"Household"}}"#);
        let p: PlanSummary = serde_json::from_str(&json).unwrap();
        assert_eq!(p.id, UUID_A);
        assert_eq!(p.name, "Household");
    }

    // R-017: a plan list entry without a name is refused.
    #[test]
    fn plan_summary_without_name_is_rejected() {
        let json = format!(r#"{{"id":"{UUID_A}"}}"#);
        let err = serde_json::from_str::<PlanSummary>(&json).unwrap_err();
        assert!(err.to_string().contains("missing field `name`"), "{err}");
    }

    // S3-I57..I60: the error body detail carries id, name and detail.
    #[test]
    fn error_detail_parses_id_name_and_detail() {
        let json = r#"{"id":"403.4","name":"data_limit_reached","detail":"x"}"#;
        let e: ErrorDetail = serde_json::from_str(json).unwrap();
        assert_eq!(e.id, "403.4");
        assert_eq!(e.name, "data_limit_reached");
        assert_eq!(e.detail, "x");
    }

    // S3-I57: id, name and detail are required.
    #[test]
    fn error_detail_without_detail_is_rejected() {
        let json = r#"{"id":"401","name":"not_authorized"}"#;
        let err = serde_json::from_str::<ErrorDetail>(json).unwrap_err();
        assert!(err.to_string().contains("missing field `detail`"), "{err}");
    }
}
