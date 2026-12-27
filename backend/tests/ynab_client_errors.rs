//! Error texts and fields of a failed YNAB call (R-020 to R-029, D-11).

mod fake_ynab;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use altitude_backend::config::{Config, Secret, YnabConfig};
use altitude_backend::ynab::client::{YnabClient, YnabError};
use fake_ynab::FakeYnab;

/// `id`, `name` and `detail` of the body; `None` when the body does not parse.
type Parsed<'a> = Option<(&'a str, &'a str, &'a str)>;

fn body((id, name, detail): (&str, &str, &str)) -> String {
    serde_json::json!({"error": {"id": id, "name": name, "detail": detail}}).to_string()
}

fn config(token: &str, base_url: String) -> YnabConfig {
    YnabConfig {
        token: Secret::new(token),
        user_email: "me@example.com".to_string(),
        plan_id: None,
        interval_minutes: 30,
        base_url,
        timeout: Duration::from_secs(60),
    }
}

/// A local base URL where nothing listens.
fn closed_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

async fn check(status: u16, raw: &str, parsed: Parsed<'_>, expected: &str) {
    let fake = FakeYnab::start(status, raw).await;
    let cfg = config("tok-1", fake.url());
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

// R-026, R-027: the texts of the two limits; seconds in plain decimal.
#[test]
fn size_and_time_limits_have_their_texts() {
    let large = YnabError::TooLarge.to_string();
    assert_eq!(large, "YNAB response larger than 128 MiB");
    for (secs, text) in [
        (60, "YNAB request timed out after 60 s"),
        (1, "YNAB request timed out after 1 s"),
    ] {
        assert_eq!(YnabError::Timeout { secs }.to_string(), text);
    }
}

// R-028, S1-R17: a refused connection gives a text without the URL.
#[tokio::test]
async fn refused_connection_says_unreachable_without_url() {
    let client = YnabClient::new(&config("tok-1", closed_url())).unwrap();
    let err = client.get_plan("p1", None).await.unwrap_err();
    assert!(matches!(err, YnabError::Transport(_)), "got {err:?}");
    let text = err.to_string();
    assert!(text.starts_with("YNAB unreachable: "), "{text}");
    for part in ["127.0.0.1", "http://", "/plans"] {
        assert!(!text.contains(part), "{part} in {text}");
    }
}

// R-029, S1-X12, ST-03: no error text and no Debug output holds the token.
#[tokio::test]
async fn token_is_in_no_error_text_and_no_debug_output() {
    const TOKEN: &str = "tok-secret-123";
    let mut errors = vec![YnabError::Timeout { secs: 60 }, YnabError::TooLarge];
    for (status, raw) in [
        (401, ""),
        (403, r#"{"error":{"id":"403.4","name":"n","detail":"d"}}"#),
        (404, ""),
        (429, ""),
        (500, ""),
        (503, ""),
        (200, "not json"),
    ] {
        let fake = FakeYnab::start(status, raw).await;
        let client = YnabClient::new(&config(TOKEN, fake.url())).unwrap();
        errors.push(client.get_plan("p1", None).await.unwrap_err());
        let sent = format!("Bearer {TOKEN}");
        assert_eq!(fake.requests()[0].header("authorization"), Some(&*sent));
    }
    let cfg = config(TOKEN, closed_url());
    let client = YnabClient::new(&cfg).unwrap();
    errors.push(client.get_plan("p1", None).await.unwrap_err());
    for err in errors {
        let text = format!("{err} {err:?}");
        assert!(!text.contains(TOKEN), "{text}");
    }
    let mut app = Config::for_tests();
    app.ynab = Some(cfg.clone());
    for text in [
        format!("{client:?}"),
        format!("{cfg:?}"),
        format!("{app:?}"),
    ] {
        assert!(text.contains("Secret(***)"), "{text}");
        assert!(!text.contains(TOKEN), "{text}");
    }
}

/// Accepts one request, writes `head` and then stays silent with the connection open.
fn silent_url(head: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        assert!(socket.read(&mut [0; 1024]).unwrap() > 0);
        socket.write_all(head.as_bytes()).unwrap();
        std::thread::park();
    });
    url
}

// R-027, R-024, R-026, D-10, S1-C11: no answer, or a body that stops, with a 2xx or a non-2xx
// status. A stopped non-2xx body is a timeout, not an Http error. The listener never completes
// its answer, so only the client timeout can end the call and no time is checked (ST-39, A100).
#[tokio::test]
async fn silent_server_gives_the_timeout_error() {
    for head in [
        "",
        "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n",
        "HTTP/1.1 500 X\r\nContent-Length: 9\r\n\r\n",
    ] {
        let mut cfg = config("tok-1", silent_url(head));
        cfg.timeout = Duration::from_millis(200);
        let client = YnabClient::new(&cfg).unwrap();
        let err = client.get_plan("p1", None).await.unwrap_err();
        assert!(
            matches!(err, YnabError::Timeout { secs: 0 }),
            "{head:?}: {err:?}"
        );
        // Whole seconds, cut: 200 ms is 0 s.
        assert_eq!(
            err.to_string(),
            "YNAB request timed out after 0 s",
            "{head:?}"
        );
    }
}

// R-027, D-10: <n> is the timeout in whole seconds. The 200 ms test above shows 0 s, which a
// client that always reports 0 would also give.
#[tokio::test]
#[ignore = "T3: waits for the request timeout (ST-39)"]
async fn timeout_error_names_the_configured_seconds() {
    let mut cfg = config("tok-1", silent_url(""));
    cfg.timeout = Duration::from_secs(1);
    let client = YnabClient::new(&cfg).unwrap();
    let err = client.get_plan("p1", None).await.unwrap_err();
    assert!(matches!(err, YnabError::Timeout { secs: 1 }), "{err:?}");
    assert_eq!(err.to_string(), "YNAB request timed out after 1 s");
}
