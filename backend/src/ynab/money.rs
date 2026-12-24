//! Milliunits to cents and the plan currency check (pure).

use crate::ynab::model::{MapError, SyncMode};
use crate::ynab::wire::CurrencyFormat;

/// Converts YNAB milliunits to cents (S1-D12, S1-F02: 1000 milliunits = 1 unit, so 10 milliunits
/// = 1 cent). Rounds half away from zero and returns whether the value was rounded (R-032).
/// Uses only `/` and `%` by 10, so no value of `i64` overflows (R-033).
pub fn cents_from_milliunits(m: i64) -> (i64, bool) {
    let quotient = m / 10;
    let remainder = m % 10;
    if remainder == 0 {
        return (quotient, false);
    }
    if remainder >= 5 {
        return (quotient + 1, true);
    }
    if remainder <= -5 {
        return (quotient - 1, true);
    }
    (quotient, true)
}

/// Refuses a plan currency that Altitude cannot hold in cents (D-30, S3-I66, S3-R22).
/// A missing format is refused in replace mode and accepted in delta mode (R-035).
/// More than 2 decimal digits is refused in both modes (R-034, S1-C16).
pub fn check_currency(f: Option<&CurrencyFormat>, mode: SyncMode) -> Result<(), MapError> {
    match f {
        None if mode == SyncMode::Replace => Err(MapError::CurrencyUnknown),
        None => Ok(()),
        Some(format) if format.decimal_digits > 2 => Err(MapError::CurrencyDigits {
            iso: format.iso_code.clone(),
            digits: format.decimal_digits,
        }),
        Some(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ynab::model::{MapError, SyncMode};
    use crate::ynab::wire::CurrencyFormat;

    fn format(iso: &str, digits: i32) -> CurrencyFormat {
        CurrencyFormat {
            iso_code: iso.to_string(),
            example_format: String::new(),
            decimal_digits: digits,
            decimal_separator: ".".to_string(),
            symbol_first: true,
            group_separator: ",".to_string(),
            currency_symbol: "$".to_string(),
            display_symbol: true,
        }
    }

    // R-032, S1-F02, S1-C12, S1-C13: exact conversion, rounding half away from zero.
    #[test]
    fn cents_from_milliunits_table() {
        let table: [(i64, (i64, bool)); 10] = [
            (123930, (12393, false)),
            (-220, (-22, false)),
            (0, (0, false)),
            (15, (2, true)),
            (-15, (-2, true)),
            (14, (1, true)),
            (-14, (-1, true)),
            (5, (1, true)),
            (-5, (-1, true)),
            (4, (0, true)),
        ];
        for (m, want) in table {
            assert_eq!(cents_from_milliunits(m), want, "milliunits {m}");
        }
    }

    // R-033: no overflow at the i64 limits.
    #[test]
    fn cents_from_milliunits_at_i64_limits() {
        assert_eq!(cents_from_milliunits(i64::MAX), (922337203685477581, true));
        assert_eq!(cents_from_milliunits(i64::MIN), (-922337203685477581, true));
    }

    // R-034, S1-C16, D-30: more than 2 digits is refused with the exact text.
    #[test]
    fn check_currency_refuses_three_digits() {
        let f = format("JOD", 3);
        for mode in [SyncMode::Replace, SyncMode::Delta] {
            let err = check_currency(Some(&f), mode).unwrap_err();
            assert!(matches!(
                &err,
                MapError::CurrencyDigits { iso, digits } if iso == "JOD" && *digits == 3
            ));
            assert_eq!(
                err.to_string(),
                "YNAB plan currency JOD uses 3 decimal digits; Altitude supports at most 2"
            );
        }
    }

    // R-034: 2 and 0 digits are accepted.
    #[test]
    fn check_currency_accepts_two_and_zero_digits() {
        for digits in [2, 0] {
            let f = format("USD", digits);
            assert!(
                check_currency(Some(&f), SyncMode::Replace).is_ok(),
                "digits {digits}"
            );
            assert!(
                check_currency(Some(&f), SyncMode::Delta).is_ok(),
                "digits {digits}"
            );
        }
    }

    // R-035, S3-R22, D-30: a missing format is refused in replace mode, accepted in delta mode.
    #[test]
    fn check_currency_missing_format_refused_in_replace_only() {
        let err = check_currency(None, SyncMode::Replace).unwrap_err();
        assert!(matches!(err, MapError::CurrencyUnknown));
        assert_eq!(err.to_string(), "YNAB plan currency format is unknown");
        assert!(check_currency(None, SyncMode::Delta).is_ok());
    }
}
