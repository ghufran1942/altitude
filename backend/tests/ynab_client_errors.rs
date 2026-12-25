//! Error texts and fields of a non-2xx YNAB response (R-020 to R-024, D-11).

mod fake_ynab;

use std::time::Duration;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::client::{YnabClient, YnabError};
use fake_ynab::FakeYnab;

/// `id`, `name` and `detail` of the body; `None` when the body does not parse.
type Parsed<'a> = Option<(&'a str, &'a str, &'a str)>;

fn body((id, name, detail): (&str, &str, &str)) -> String {
    serde_json::json!({"error": {"id": id, "name": name, "detail": detail}}).to_string()
}

async fn check(status: u16, raw: &str, parsed: Parsed<'_>, expected: &str) {
    let fake = FakeYnab::start(status, raw).await;
    let cfg = YnabConfig {
        token: Secret::new("tok-1"),
        user_email: "me@example.com".to_string(),
        plan_id: None,
        interval_minutes: 30,
        base_url: fake.url(),
        timeout: Duration::from_secs(60),
    };
    let client = YnabClient::new(&cfg).unwrap();
    let err = client.get_plan("p1", None).await.unwrap_err();
    assert_eq!(err.to_string(), expected, "status {status}, body {raw}");
    let YnabError::Http {
        status: got,
        id,
        name,
        detail,
    } = err
    else {
        panic!("status {status}: not an Http error: {err:?}");
    };
    assert_eq!(got, status);
    assert_eq!(
        (id.as_deref(), name.as_deref(), detail.as_deref()),
        (
            parsed.map(|p| p.0),
            parsed.map(|p| p.1),
            parsed.map(|p| p.2)
        ),
        "status {status}, body {raw}"
    );
}

/// Each case has a parsable body; `text` follows `YNAB HTTP <status> (<id> <name>): `.
async fn check_parsed(cases: &[(u16, &str, &str, &str, &str)]) {
    for &(status, id, name, detail, text) in cases {
        let expected = format!("YNAB HTTP {status} ({id} {name}): {text}");
        let parsed = (id, name, detail);
        check(status, &body(parsed), Some(parsed), &expected).await;
    }
}

// R-020, S1-I23: the fixed text replaces the detail.
#[tokio::test]
async fn unauthorized_says_token_invalid_or_revoked() {
    let text = "token invalid or revoked";
    check_parsed(&[(401, "401", "not_authorized", "x", text)]).await;
}

// R-021, S1-I27, S1-I32, K4.
#[tokio::test]
async fn rate_and_data_limits_say_limit_reached() {
    let text = "YNAB limit reached; try later";
    check_parsed(&[
        (429, "429", "too_many_requests", "Too many requests", text),
        (403, "403.4", "data_limit_reached", "x", text),
    ])
    .await;
}

// R-022, S1-I30, S1-I34.
#[tokio::test]
async fn unavailable_and_not_found_have_fixed_texts() {
    check_parsed(&[
        (503, "503", "service_unavailable", "x", "retry later"),
        (404, "404.2", "resource_not_found", "x", "plan not found"),
    ])
    .await;
}

// R-023, S1-I22, S1-I24, S1-I31, S1-I33: every other status gives the detail as it is. The
// limit text needs both status 403 and id 403.4 (R-021).
#[tokio::test]
async fn other_statuses_give_the_detail_of_the_body() {
    let odd = "  Zahlung \"fehlt\" (100%): é  ";
    check_parsed(&[
        (500, "500", "internal_server_error", "Boom", "Boom"),
        (400, "400", "bad_request", odd, odd),
        (403, "403.1", "subscription_lapsed", "Lapsed", "Lapsed"),
        (409, "409", "conflict", "Taken", "Taken"),
        (500, "403.4", "data_limit_reached", "Boom", "Boom"),
    ])
    .await;
}

// R-024, K2, S1-I40, S3-I57: a body that is not an ErrorResponse gives no id and name.
#[tokio::test]
async fn unparsable_body_gives_the_status_and_text_only() {
    let no_commas = r#""error": {"id": "429" "name": "too_many_requests"}"#;
    let no_detail = r#"{"error":{"id":"500","name":"x"}}"#;
    let no_id = r#"{"error":{"name":"x","detail":"Boom"}}"#;
    let no_name = r#"{"error":{"id":"500","detail":"Boom"}}"#;
    let no_wrapper = r#"{"id":"500","name":"x","detail":"Boom"}"#;
    for (status, raw, text) in [
        (429, no_commas, "YNAB limit reached; try later"),
        (429, "", "YNAB limit reached; try later"),
        (401, "", "token invalid or revoked"),
        (503, "<html>down</html>", "retry later"),
        (404, "", "plan not found"),
        (403, "", "request failed"),
        (500, "", "request failed"),
        (500, no_detail, "request failed"),
        (500, no_id, "request failed"),
        (500, no_name, "request failed"),
        (500, no_wrapper, "request failed"),
        (302, "", "request failed"),
    ] {
        check(status, raw, None, &format!("YNAB HTTP {status}: {text}")).await;
    }
}
