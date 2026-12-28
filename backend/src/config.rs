use std::fmt;

use chrono::Duration;

/// YNAB API base URL (S1-C10, S1-X09). ST-02: the only file under `src`
/// that names it.
pub const YNAB_BASE_URL: &str = "https://api.ynab.com/v1";

/// Request timeout of the YNAB client (D-10).
const YNAB_TIMEOUT_SECS: u64 = 60;

/// Scheduler interval when `YNAB_SYNC_INTERVAL_MINUTES` is unset (D-22).
const DEFAULT_INTERVAL_MINUTES: u32 = 30;

/// Text when `YNAB_SYNC_INTERVAL_MINUTES` is not 0 or 5 to 1440 (R-100).
const INTERVAL_ERROR: &str = "YNAB_SYNC_INTERVAL_MINUTES must be 0 or 5..1440";

/// A value that must not appear in logs or error texts (ST-03, ST-04,
/// S1-X12). `Debug` prints `Secret(***)`.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: &str) -> Self {
        Self(value.to_string())
    }

    /// The value. Only the YNAB client calls this (ST-04).
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// Settings of the YNAB sync. Present only when the sync is on (R-099).
#[derive(Clone, Debug)]
pub struct YnabConfig {
    pub token: Secret,
    /// Email of the one Altitude user who syncs.
    pub user_email: String,
    /// `YNAB_PLAN_ID`; `None` lets the first sync select the plan (D-5).
    pub plan_id: Option<String>,
    /// Scheduler interval in minutes; 0 turns the scheduler off.
    pub interval_minutes: u32,
    pub base_url: String,
    pub timeout: std::time::Duration,
}

impl YnabConfig {
    /// Builds the sync settings from the values of `YNAB_TOKEN`,
    /// `YNAB_USER_EMAIL`, `YNAB_PLAN_ID` and `YNAB_SYNC_INTERVAL_MINUTES`.
    /// An unset or empty value is unset. Returns `None` unless the token and
    /// the email are both set (R-099), and an error when the interval is not
    /// 0 or 5 to 1440 (R-100).
    pub fn from_values(
        token: Option<String>,
        user_email: Option<String>,
        plan_id: Option<String>,
        interval: Option<String>,
    ) -> anyhow::Result<Option<Self>> {
        let interval_minutes = parse_interval(non_empty(interval))?;
        let (Some(token), Some(user_email)) = (non_empty(token), non_empty(user_email)) else {
            return Ok(None);
        };
        Ok(Some(Self {
            token: Secret(token),
            user_email,
            plan_id: non_empty(plan_id),
            interval_minutes,
            base_url: YNAB_BASE_URL.to_string(),
            timeout: std::time::Duration::from_secs(YNAB_TIMEOUT_SECS),
        }))
    }
}

/// The period of the scheduler (R-110, D-73): the interval in minutes as a duration, or `None`
/// when the sync is off or the interval is 0.
pub fn scheduler_period(config: &Config) -> Option<std::time::Duration> {
    let minutes = config.ynab.as_ref()?.interval_minutes;
    (minutes > 0).then(|| std::time::Duration::from_secs(u64::from(minutes) * 60))
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

/// R-100: unset is 30; valid values are 0 and 5 to 1440.
fn parse_interval(value: Option<String>) -> anyhow::Result<u32> {
    let Some(text) = value else {
        return Ok(DEFAULT_INTERVAL_MINUTES);
    };
    let minutes: u32 = match text.parse() {
        Ok(n) => n,
        Err(_) => anyhow::bail!(INTERVAL_ERROR),
    };
    if minutes == 0 || (5..=1440).contains(&minutes) {
        Ok(minutes)
    } else {
        anyhow::bail!(INTERVAL_ERROR)
    }
}

/// Runtime settings. `main.rs` fills them from the environment.
#[derive(Clone, Debug)]
pub struct Config {
    /// HMAC key for access tokens. At least 32 bytes.
    pub jwt_secret: Vec<u8>,
    /// Lifetime of an access token.
    pub access_ttl: Duration,
    /// Lifetime of a refresh token (one signed-in device).
    pub refresh_ttl: Duration,
    /// If false, POST /api/auth/signup is refused. Create users with the
    /// `create-user` command instead.
    pub allow_signup: bool,
    /// Origins allowed by CORS, for the native apps. The web app is served
    /// from the same origin as the API and needs no entry.
    pub cors_origins: Vec<String>,
    /// YNAB sync settings; `None` turns the sync off (R-099).
    pub ynab: Option<YnabConfig>,
}

impl Config {
    /// Settings for tests and local runs.
    pub fn for_tests() -> Self {
        Self {
            jwt_secret: b"test-secret-test-secret-test-secret!".to_vec(),
            access_ttl: Duration::minutes(15),
            refresh_ttl: Duration::days(30),
            allow_signup: true,
            cors_origins: vec![],
            ynab: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // R-101, S1-X12: Debug hides the value.
    #[test]
    fn secret_debug_prints_masked_text() {
        assert_eq!(format!("{:?}", Secret::new("tok")), "Secret(***)");
    }

    // R-101: the mask does not depend on the value, and the value is not in it.
    #[test]
    fn secret_debug_does_not_contain_the_value() {
        let text = format!("{:?}", Secret::new("tok-secret-123"));
        assert_eq!(text, "Secret(***)");
        assert!(!text.contains("tok-secret-123"));
    }

    // R-101: an empty secret is masked the same way.
    #[test]
    fn secret_debug_masks_an_empty_value() {
        assert_eq!(format!("{:?}", Secret::new("")), "Secret(***)");
    }

    // Architecture Interfaces: `expose` returns the value.
    #[test]
    fn secret_expose_returns_the_value() {
        assert_eq!(Secret::new("tok-1").expose(), "tok-1");
    }

    // R-101, ST-03: Debug of a config holding a token does not print it.
    #[test]
    fn config_debug_does_not_print_the_token() {
        let mut cfg = Config::for_tests();
        cfg.ynab = Some(YnabConfig {
            token: Secret::new("tok-secret-123"),
            user_email: "me@example.com".to_string(),
            plan_id: None,
            interval_minutes: 30,
            base_url: "http://127.0.0.1:1".to_string(),
            timeout: std::time::Duration::from_secs(60),
        });
        let text = format!("{:?}", cfg);
        assert!(text.contains("Secret(***)"));
        assert!(!text.contains("tok-secret-123"));
    }

    // Architecture Interfaces: for_tests() has ynab = None (R-099: sync off).
    #[test]
    fn for_tests_config_has_the_sync_off() {
        assert!(Config::for_tests().ynab.is_none());
    }

    fn values(
        token: Option<&str>,
        email: Option<&str>,
        plan: Option<&str>,
        interval: Option<&str>,
    ) -> anyhow::Result<Option<YnabConfig>> {
        let own = |v: Option<&str>| v.map(str::to_string);
        YnabConfig::from_values(own(token), own(email), own(plan), own(interval))
    }

    // R-099: the sync is on only when token and email are both set and not empty.
    #[test]
    fn from_values_needs_token_and_email() {
        let cases = [
            (Some("tok"), Some("me@example.com"), true),
            (None, Some("me@example.com"), false),
            (Some(""), Some("me@example.com"), false),
            (Some("tok"), None, false),
            (Some("tok"), Some(""), false),
            (None, None, false),
            (Some(""), Some(""), false),
        ];
        for (token, email, on) in cases {
            let cfg = values(token, email, None, None).unwrap();
            assert_eq!(cfg.is_some(), on, "token {token:?}, email {email:?}");
        }
    }

    // R-099, D-5, D-10: each value goes to its field; an empty plan id is unset.
    #[test]
    fn from_values_fills_the_fields() {
        for (plan, expected) in [(Some("p1"), Some("p1")), (Some(""), None), (None, None)] {
            let cfg = values(Some("tok"), Some("me@example.com"), plan, Some("5"))
                .unwrap()
                .unwrap();
            assert_eq!(cfg.token.expose(), "tok");
            assert_eq!(cfg.user_email, "me@example.com");
            assert_eq!(cfg.plan_id.as_deref(), expected, "plan {plan:?}");
            assert_eq!(cfg.interval_minutes, 5);
            assert_eq!(cfg.base_url, "https://api.ynab.com/v1");
            assert_eq!(cfg.timeout, std::time::Duration::from_secs(60));
        }
    }

    // R-100: unset is 30; 0 and 5 to 1440 are accepted.
    #[test]
    fn interval_defaults_to_30_and_accepts_0_and_5_to_1440() {
        let cases = [
            (None, 30),
            (Some(""), 30),
            (Some("0"), 0),
            (Some("5"), 5),
            (Some("1440"), 1440),
        ];
        for (text, minutes) in cases {
            let cfg = values(Some("tok"), Some("me@example.com"), None, text).unwrap();
            assert_eq!(cfg.unwrap().interval_minutes, minutes, "interval {text:?}");
        }
    }

    // R-100: any other value is refused with the exact text, also when the sync is off.
    #[test]
    fn interval_refuses_other_values() {
        for text in ["1", "4", "1441", "-1", "abc"] {
            for token in [Some("tok"), None] {
                let err = values(token, Some("me@example.com"), None, Some(text)).unwrap_err();
                assert_eq!(
                    err.to_string(),
                    "YNAB_SYNC_INTERVAL_MINUTES must be 0 or 5..1440",
                    "interval {text}, token {token:?}"
                );
            }
        }
    }

    // R-110, D-22, D-73, A142, A167: minutes as seconds; no period when off or when 0.
    #[test]
    fn scheduler_period_is_the_interval_in_minutes_or_none() {
        let cases = [
            (Some("tok"), "30", Some(1800)),
            (Some("tok"), "5", Some(300)),
            (Some("tok"), "0", None),
            (None, "30", None),
        ];
        for (token, interval, secs) in cases {
            let mut config = Config::for_tests();
            config.ynab = values(token, Some("me@example.com"), None, Some(interval)).unwrap();
            let period = secs.map(std::time::Duration::from_secs);
            assert_eq!(scheduler_period(&config), period, "{token:?}, {interval}");
        }
    }
}
