//! Shared mapping types (pure).

use std::collections::{HashMap, HashSet};

/// A budget month as `YYYY-MM`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Month(String);

impl Month {
    /// Turns a YNAB month `YYYY-MM-01` into `YYYY-MM` and refuses any other text
    /// (R-036, S3-I379, D-31).
    pub fn from_ynab(value: &str) -> Result<Month, MapError> {
        let bytes = value.as_bytes();
        let shape_ok = bytes.len() == 10
            && bytes[..4].iter().all(u8::is_ascii_digit)
            && bytes[4] == b'-'
            && bytes[5..7].iter().all(u8::is_ascii_digit)
            && &bytes[7..] == b"-01";
        if !shape_ok {
            return Err(MapError::BadMonth(value.to_string()));
        }
        let month = (bytes[5] - b'0') * 10 + (bytes[6] - b'0');
        if !(1..=12).contains(&month) {
            return Err(MapError::BadMonth(value.to_string()));
        }
        Ok(Month(value[..7].to_string()))
    }

    /// The `YYYY-MM` text of the month (R-156, D-39).
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The kind of a row in `ynab_links`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkKind {
    Account,
    CategoryGroup,
    Category,
    Transaction,
    Subtransaction,
}

impl LinkKind {
    /// The value stored in `ynab_links.kind`.
    pub fn as_str(self) -> &'static str {
        match self {
            LinkKind::Account => "account",
            LinkKind::CategoryGroup => "category_group",
            LinkKind::Category => "category",
            LinkKind::Transaction => "transaction",
            LinkKind::Subtransaction => "subtransaction",
        }
    }
}

/// Replace: the first sync, which reads the whole export. Delta: every later sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncMode {
    Replace,
    Delta,
}

/// State from earlier syncs that a delta export can refer to but does not contain.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    /// YNAB payee id -> payee name.
    pub payees: HashMap<String, String>,
    /// YNAB ids of known subtransactions.
    pub subtransaction_ids: HashSet<String>,
    /// Name of a linked account of kind `credit` -> YNAB account id (R-066).
    pub credit_accounts: HashMap<String, String>,
    /// YNAB category id -> YNAB account id of each linked payment envelope (R-066, D-55).
    pub payment_categories: HashMap<String, String>,
}

/// A mapping error. The texts are D-30 and D-31.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MapError {
    #[error("YNAB plan currency {iso} uses {digits} decimal digits; Altitude supports at most 2")]
    CurrencyDigits { iso: String, digits: i32 },
    #[error("YNAB plan currency format is unknown")]
    CurrencyUnknown,
    #[error("YNAB month not understood: {0}")]
    BadMonth(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    // R-036, S3-I379: YYYY-MM-01 becomes YYYY-MM.
    #[test]
    fn month_from_ynab_keeps_year_and_month() {
        assert_eq!(Month::from_ynab("2026-03-01").unwrap().0, "2026-03");
        assert_eq!(Month::from_ynab("1999-12-01").unwrap().0, "1999-12");
    }

    // R-036, D-31: any other text is refused and the text names the value.
    #[test]
    fn month_from_ynab_refuses_other_text() {
        for bad in [
            "2026-03-15",
            "2026-3-01",
            "",
            "2o26-03-01",
            "2026-0x-01",
            "2026/03-01",
        ] {
            let err = match Month::from_ynab(bad) {
                Ok(m) => panic!("accepted {bad:?} as {}", m.0),
                Err(e) => e,
            };
            assert!(matches!(&err, MapError::BadMonth(v) if v == bad), "{bad:?}");
            assert_eq!(err.to_string(), format!("YNAB month not understood: {bad}"));
        }
    }

    // R-155, S3-I379, D-39: month numbers 01 to 12 only; each digit counts.
    #[test]
    fn month_from_ynab_checks_the_month_number() {
        for (text, want) in [
            ("2026-01-01", "2026-01"),
            ("2026-02-01", "2026-02"),
            ("2026-09-01", "2026-09"),
            ("2026-10-01", "2026-10"),
            ("2026-11-01", "2026-11"),
            ("2026-12-01", "2026-12"),
        ] {
            assert_eq!(Month::from_ynab(text), Ok(Month(want.to_string())));
        }
        for bad in ["2026-00-01", "2026-13-01", "2026-19-01", "2026-20-01"] {
            let err = MapError::BadMonth(bad.to_string());
            assert_eq!(Month::from_ynab(bad), Err(err));
        }
    }

    // R-156, R-155, D-39: as_str gives the YYYY-MM text of the month.
    #[test]
    fn month_as_str_gives_year_and_month() {
        for (text, want) in [
            ("2026-03-01", "2026-03"),
            ("1999-11-01", "1999-11"),
            ("2026-12-01", "2026-12"),
        ] {
            assert_eq!(Month::from_ynab(text).unwrap().as_str(), want);
        }
    }

    // Interface shape: DB values of LinkKind (architecture.md Interfaces; names per ynab_links).
    #[test]
    fn link_kind_and_sync_mode_exist() {
        for (kind, stored) in [
            (LinkKind::Account, "account"),
            (LinkKind::CategoryGroup, "category_group"),
            (LinkKind::Category, "category"),
            (LinkKind::Transaction, "transaction"),
            (LinkKind::Subtransaction, "subtransaction"),
        ] {
            assert_eq!(kind.as_str(), stored);
        }
        let _ = [SyncMode::Replace, SyncMode::Delta];
        let k = Known {
            payees: Default::default(),
            subtransaction_ids: Default::default(),
            credit_accounts: Default::default(),
            payment_categories: Default::default(),
        };
        assert!(k.payees.is_empty());
    }
}
