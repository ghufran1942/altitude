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

/// The body of a non-2xx response (S3-I56).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

/// An account (S3-I103 to S3-I121). `type` stays a string so that a value S3 does not list
/// still parses (R-018, D-35, S3-I136).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub r#type: String,
    pub on_budget: bool,
    pub closed: bool,
    /// Milliunits (S3-I110).
    pub balance: i64,
    /// Milliunits (S3-I111).
    pub cleared_balance: i64,
    /// Milliunits (S3-I112).
    pub uncleared_balance: i64,
    #[serde(default)]
    pub transfer_payee_id: Option<String>,
    pub deleted: bool,
}

/// A payee (S3-I195 to S3-I200).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Payee {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub transfer_account_id: Option<String>,
    pub deleted: bool,
    pub hidden: bool,
}

/// A category group (S3-I141 to S3-I146).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CategoryGroup {
    pub id: String,
    pub name: String,
    pub hidden: bool,
    pub internal: bool,
    pub deleted: bool,
}

/// A category (S3-I147 to S3-I158).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Category {
    pub id: String,
    pub category_group_id: String,
    /// Name of the group; `None` when the key is absent or null (R-182, S3-I150).
    #[serde(default)]
    pub category_group_name: Option<String>,
    pub name: String,
    pub hidden: bool,
    pub internal: bool,
    /// Milliunits (S3-I156).
    pub budgeted: i64,
    /// Milliunits (S3-I157).
    pub activity: i64,
    /// Milliunits (S3-I158).
    pub balance: i64,
    pub deleted: bool,
}

/// A plan month (S3-I378 to S3-I386, S3-I396 to S3-I399). Amounts are milliunits.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Month {
    /// Calendar date, `YYYY-MM-DD` (S3-I379).
    pub month: NaiveDate,
    pub income: i64,
    pub budgeted: i64,
    pub activity: i64,
    pub to_be_budgeted: i64,
    #[serde(default)]
    pub age_of_money: Option<i32>,
    pub deleted: bool,
    /// Month amounts per category; absent is empty (ST-07).
    #[serde(default)]
    pub categories: Vec<Category>,
}

/// The currency format of a plan (S3-I66 to S3-I74).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CurrencyFormat {
    pub iso_code: String,
    pub example_format: String,
    pub decimal_digits: i32,
    pub decimal_separator: String,
    pub symbol_first: bool,
    pub group_separator: String,
    pub currency_symbol: String,
    pub display_symbol: bool,
}

/// The `data` object of a plan export response (S3-I85).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlanExport {
    pub plan: PlanDetail,
    pub server_knowledge: i64,
}

/// A plan with its contents (S3-I86 to S3-I94). Every array is optional and absent is empty
/// (R-017, K18). `accounts` is declared twice in S3 and parsed once (K18).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlanDetail {
    pub id: String,
    pub name: String,
    /// Nullable (S3-I83).
    #[serde(default)]
    pub currency_format: Option<CurrencyFormat>,
    #[serde(default)]
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub payees: Vec<Payee>,
    #[serde(default)]
    pub category_groups: Vec<CategoryGroup>,
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default)]
    pub months: Vec<Month>,
    #[serde(default)]
    pub transactions: Vec<Transaction>,
    #[serde(default)]
    pub subtransactions: Vec<SubTransaction>,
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

#[cfg(test)]
mod tests_y06 {
    use super::*;
    use chrono::NaiveDate;

    fn account_json(kind: &str) -> String {
        format!(
            r#"{{"id":"a1","name":"Main","type":"{kind}","on_budget":true,"closed":false,
            "note":null,"balance":1500,"cleared_balance":1000,"uncleared_balance":500,
            "transfer_payee_id":"p9","direct_import_linked":true,"debt_original_balance":null,
            "deleted":false}}"#
        )
    }

    // R-018, D-35, S3-I136: an account type S3 does not list parses and is kept as a string.
    #[test]
    fn account_with_unlisted_type_parses_and_keeps_the_string() {
        let a: Account = serde_json::from_str(&account_json("spaceship")).unwrap();
        assert_eq!(a.r#type, "spaceship");
        assert_eq!(a.id, "a1");
        assert_eq!(a.name, "Main");
        assert_eq!(a.balance, 1500);
        assert_eq!(a.cleared_balance, 1000);
        assert_eq!(a.uncleared_balance, 500);
        assert_eq!(a.transfer_payee_id.as_deref(), Some("p9"));
        assert!(a.on_budget);
        assert!(!a.closed);
        assert!(!a.deleted);
    }

    // R-018, S3-I136: a listed type is kept unchanged (no mapping in the wire type).
    #[test]
    fn account_with_listed_type_keeps_the_string() {
        let a: Account = serde_json::from_str(&account_json("creditCard")).unwrap();
        assert_eq!(a.r#type, "creditCard");
    }

    // S3-I103: `name` is required.
    #[test]
    fn account_without_name_is_rejected() {
        let json = r#"{"id":"a1","type":"cash","on_budget":true,"closed":false,
            "balance":0,"cleared_balance":0,"uncleared_balance":0,
            "transfer_payee_id":null,"deleted":false}"#;
        let err = serde_json::from_str::<Account>(json).unwrap_err();
        assert!(err.to_string().contains("missing field `name`"), "{err}");
    }

    // S3-I198: a null transfer_account_id is None; a present one is kept.
    #[test]
    fn payee_transfer_account_id_null_is_none_and_present_is_kept() {
        let base = |t: &str| {
            format!(
                r#"{{"id":"p1","name":"Shop","transfer_account_id":{t},"deleted":false,
                "hidden":true}}"#
            )
        };
        let none: Payee = serde_json::from_str(&base("null")).unwrap();
        assert_eq!(none.transfer_account_id, None);
        assert_eq!(none.name, "Shop");
        assert!(none.hidden);
        let some: Payee = serde_json::from_str(&base(r#""a2""#)).unwrap();
        assert_eq!(some.transfer_account_id.as_deref(), Some("a2"));
    }

    // S3-I141: group fields are kept; `deleted` is required.
    #[test]
    fn category_group_parses_flags_and_rejects_missing_deleted() {
        let json = r#"{"id":"g1","name":"Bills","hidden":false,"internal":true,"deleted":true}"#;
        let g: CategoryGroup = serde_json::from_str(json).unwrap();
        assert_eq!(g.id, "g1");
        assert_eq!(g.name, "Bills");
        assert!(!g.hidden);
        assert!(g.internal);
        assert!(g.deleted);
        let bad = r#"{"id":"g1","name":"Bills","hidden":false,"internal":true}"#;
        let err = serde_json::from_str::<CategoryGroup>(bad).unwrap_err();
        assert!(err.to_string().contains("missing field `deleted`"), "{err}");
    }

    // S3-I107, S3-I108, S3-I121, S3-I141, S3-I147: each flag comes from its own key.
    #[test]
    fn flags_come_from_their_own_keys() {
        for flags in [
            [true, false, false],
            [false, true, false],
            [false, false, true],
        ] {
            let [x, y, z] = flags;
            let json = format!(
                r#"{{"id":"a1","name":"Main","type":"cash","on_budget":{x},"closed":{y},
                "balance":0,"cleared_balance":0,"uncleared_balance":0,"deleted":{z}}}"#
            );
            let a: Account = serde_json::from_str(&json).unwrap();
            assert_eq!([a.on_budget, a.closed, a.deleted], flags);
            let json =
                format!(r#"{{"id":"g1","name":"G","hidden":{x},"internal":{y},"deleted":{z}}}"#);
            let g: CategoryGroup = serde_json::from_str(&json).unwrap();
            assert_eq!([g.hidden, g.internal, g.deleted], flags);
            let json = format!(
                r#"{{"id":"c1","category_group_id":"g1","name":"C","hidden":{x},"internal":{y},
                "budgeted":0,"activity":0,"balance":0,"deleted":{z}}}"#
            );
            let c: Category = serde_json::from_str(&json).unwrap();
            assert_eq!([c.hidden, c.internal, c.deleted], flags);
        }
    }

    // S3-I147, S3-I156, S3-I158: category amounts are milliunits (negative allowed).
    #[test]
    fn category_parses_group_id_and_milliunit_amounts() {
        let json = r#"{"id":"c1","category_group_id":"g1","name":"Rent","hidden":true,
            "internal":false,"budgeted":900000,"activity":-850000,"balance":-1250,
            "goal_type":null,"deleted":false}"#;
        let c: Category = serde_json::from_str(json).unwrap();
        assert_eq!(c.id, "c1");
        assert_eq!(c.category_group_id, "g1");
        assert_eq!(c.name, "Rent");
        assert!(c.hidden);
        assert!(!c.internal);
        assert_eq!(c.budgeted, 900000);
        assert_eq!(c.activity, -850000);
        assert_eq!(c.balance, -1250);
        assert!(!c.deleted);
    }

    // S3-I378, S3-I379, S3-I385: month date, totals; null age_of_money is None.
    #[test]
    fn month_parses_date_totals_and_null_age_of_money() {
        let json = r#"{"month":"2026-03-01","note":null,"income":5000000,"budgeted":4000000,
            "activity":-3000000,"to_be_budgeted":1000000,"age_of_money":null,"deleted":false}"#;
        let m: Month = serde_json::from_str(json).unwrap();
        assert_eq!(m.month, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap());
        assert_eq!(m.income, 5000000);
        assert_eq!(m.budgeted, 4000000);
        assert_eq!(m.activity, -3000000);
        assert_eq!(m.to_be_budgeted, 1000000);
        assert_eq!(m.age_of_money, None);
        assert!(m.categories.is_empty());
        assert!(!m.deleted);
    }

    // S3-I396, S3-I399, Defaults: month categories are parsed with their month amounts.
    #[test]
    fn month_keeps_its_categories() {
        let json = r#"{"month":"2026-03-01","income":0,"budgeted":0,"activity":0,
            "to_be_budgeted":0,"age_of_money":42,"deleted":false,
            "categories":[{"id":"c1","category_group_id":"g1","name":"Rent","hidden":false,
            "internal":false,"budgeted":7,"activity":8,"balance":9,"deleted":false}]}"#;
        let m: Month = serde_json::from_str(json).unwrap();
        assert_eq!(m.age_of_money, Some(42));
        assert_eq!(m.categories.len(), 1);
        assert_eq!(m.categories[0].id, "c1");
        assert_eq!(m.categories[0].budgeted, 7);
        assert_eq!(m.categories[0].balance, 9);
    }

    // S3-I66 to S3-I74: every currency format field is kept.
    #[test]
    fn currency_format_parses_all_fields() {
        let json = r#"{"iso_code":"USD","example_format":"123,456.78","decimal_digits":2,
            "decimal_separator":".","symbol_first":true,"group_separator":",",
            "currency_symbol":"$","display_symbol":false}"#;
        let f: CurrencyFormat = serde_json::from_str(json).unwrap();
        assert_eq!(f.iso_code, "USD");
        assert_eq!(f.example_format, "123,456.78");
        assert_eq!(f.decimal_digits, 2);
        assert_eq!(f.decimal_separator, ".");
        assert!(f.symbol_first);
        assert_eq!(f.group_separator, ",");
        assert_eq!(f.currency_symbol, "$");
        assert!(!f.display_symbol);
    }

    // S3-R22, S3-I67: a null format is None as an Option; `iso_code` is required.
    #[test]
    fn currency_format_null_is_none_and_missing_iso_code_is_rejected() {
        let none: Option<CurrencyFormat> = serde_json::from_str("null").unwrap();
        assert_eq!(none, None);
        let json = r#"{"example_format":"1","decimal_digits":0,"decimal_separator":".",
            "symbol_first":true,"group_separator":",","currency_symbol":"$",
            "display_symbol":true}"#;
        let err = serde_json::from_str::<CurrencyFormat>(json).unwrap_err();
        assert!(
            err.to_string().contains("missing field `iso_code`"),
            "{err}"
        );
    }
}

#[cfg(test)]
mod tests_y07 {
    use super::*;

    const UUID_A: &str = "11111111-1111-4111-8111-111111111111";

    // R-017, S3-I87 to S3-I94, K18: a plan with only id and name has every array empty.
    #[test]
    fn plan_with_only_id_and_name_has_every_array_empty() {
        let json =
            format!(r#"{{"plan":{{"id":"{UUID_A}","name":"Household"}},"server_knowledge":7}}"#);
        let export: PlanExport = serde_json::from_str(&json).unwrap();
        assert_eq!(export.server_knowledge, 7);
        let plan = export.plan;
        assert_eq!(plan.id, UUID_A);
        assert_eq!(plan.name, "Household");
        assert_eq!(plan.currency_format, None);
        assert!(plan.accounts.is_empty());
        assert!(plan.payees.is_empty());
        assert!(plan.category_groups.is_empty());
        assert!(plan.categories.is_empty());
        assert!(plan.months.is_empty());
        assert!(plan.transactions.is_empty());
        assert!(plan.subtransactions.is_empty());
    }

    // R-017, S3-I83: a null currency format is None.
    #[test]
    fn currency_format_null_gives_none_on_plan() {
        let json = format!(
            r#"{{"plan":{{"id":"{UUID_A}","name":"H","currency_format":null}},"server_knowledge":1}}"#
        );
        let export: PlanExport = serde_json::from_str(&json).unwrap();
        assert_eq!(export.plan.currency_format, None);
    }

    // R-017, S3-I86, S3-I94: the export's own subtransaction array is read, and keys that the
    // wire types do not name (S3-I79, S2-I60) are ignored.
    #[test]
    fn plan_keeps_its_subtransactions_and_ignores_other_keys() {
        let json = format!(
            r#"{{"plan":{{"id":"{UUID_A}","name":"H","last_modified_on":null,
            "transactions":[{{"id":"t1","date":"2026-02-10","amount":1,"cleared":"cleared",
            "approved":true,"account_id":"a1","flag_color":"red","deleted":false}}],
            "subtransactions":[{{"id":"s1","transaction_id":"t1","amount":1,"payee_name":"N",
            "deleted":false}}]}},"server_knowledge":1}}"#
        );
        let plan = serde_json::from_str::<PlanExport>(&json).unwrap().plan;
        assert_eq!(plan.transactions.len(), 1);
        assert_eq!(plan.subtransactions.len(), 1);
        assert_eq!(plan.subtransactions[0].id, "s1");
    }

    // R-017: a plan without a name is refused.
    #[test]
    fn plan_without_name_is_rejected() {
        let json = format!(r#"{{"plan":{{"id":"{UUID_A}"}},"server_knowledge":1}}"#);
        let err = serde_json::from_str::<PlanExport>(&json).unwrap_err();
        assert!(err.to_string().contains("missing field `name`"), "{err}");
    }

    // S3-I85: the server knowledge is required.
    #[test]
    fn export_without_server_knowledge_is_rejected() {
        let json = format!(r#"{{"plan":{{"id":"{UUID_A}","name":"H"}}}}"#);
        let err = serde_json::from_str::<PlanExport>(&json).unwrap_err();
        assert!(
            err.to_string().contains("missing field `server_knowledge`"),
            "{err}"
        );
    }

    // R-017, S3-I85: the plan_small fixture parses with its data in each array.
    #[test]
    fn plan_small_fixture_parses_into_plan_export() {
        let body = include_str!("../../tests/fixtures/ynab/plan_small.json");
        let value: serde_json::Value = serde_json::from_str(body).unwrap();
        let export: PlanExport = serde_json::from_value(value["data"].clone()).unwrap();
        assert_eq!(export.server_knowledge, 42);
        let plan = export.plan;
        assert_eq!(plan.id, UUID_A);
        assert_eq!(plan.name, "Household");
        assert_eq!(plan.currency_format.unwrap().iso_code, "USD");
        assert_eq!(plan.accounts.len(), 1);
        assert_eq!(plan.accounts[0].balance, 123930);
        assert_eq!(plan.payees.len(), 1);
        assert_eq!(plan.category_groups.len(), 1);
        assert_eq!(plan.categories.len(), 1);
        assert_eq!(plan.months.len(), 1);
        assert_eq!(plan.transactions.len(), 1);
        assert_eq!(plan.transactions[0].memo, None);
        assert_eq!(plan.transactions[0].amount, -220);
        assert!(plan.subtransactions.is_empty());
    }

    // A category object; `group_name` is the raw JSON member text, or empty to omit the key.
    fn category_json(group_name: &str) -> String {
        format!(
            r#"{{"id":"c1","category_group_id":"g1",{group_name}"name":"Visa","hidden":false,
            "internal":false,"budgeted":0,"activity":0,"balance":0,"deleted":false}}"#
        )
    }

    // R-182, S3-I150: a present group name is kept verbatim, also an empty one.
    #[test]
    fn category_group_name_present_is_kept() {
        for name in ["Credit Card Payments", "Bills", ""] {
            let json = category_json(&format!(r#""category_group_name":"{name}","#));
            let c: Category = serde_json::from_str(&json).unwrap();
            assert_eq!(c.category_group_name.as_deref(), Some(name));
            assert_eq!(c.category_group_id, "g1");
            assert_eq!(c.name, "Visa");
        }
    }

    // R-182, S3-I150, S1-R19: an absent key and a null value are both None.
    #[test]
    fn category_group_name_absent_or_null_is_none() {
        for member in ["", r#""category_group_name":null,"#] {
            let c: Category = serde_json::from_str(&category_json(member)).unwrap();
            assert_eq!(c.category_group_name, None, "member {member:?}");
        }
    }

    // R-182, S3-I150: the group name is a string; another JSON type is refused.
    #[test]
    fn category_group_name_that_is_not_a_string_is_rejected() {
        let json = category_json(r#""category_group_name":5,"#);
        let err = serde_json::from_str::<Category>(&json).unwrap_err();
        assert!(err.is_data(), "{err}");
        assert!(
            err.to_string()
                .contains("invalid type: integer `5`, expected a string"),
            "{err}"
        );
    }
}
