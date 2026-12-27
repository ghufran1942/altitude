//! `YnabClient::list_plans` against the local fake server (R-030).

mod fake_ynab;

use std::net::TcpListener;
use std::time::Duration;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::client::{YnabClient, YnabError};
use altitude_backend::ynab::wire::PlanSummary;
use fake_ynab::FakeYnab;

fn client(base_url: String) -> YnabClient {
    let cfg = YnabConfig {
        token: Secret::new("tok-1"),
        user_email: "me@example.com".to_string(),
        plan_id: None,
        interval_minutes: 30,
        base_url,
        timeout: Duration::from_secs(60),
    };
    YnabClient::new(&cfg).unwrap()
}

fn plan(id: &str, name: &str) -> PlanSummary {
    PlanSummary {
        id: id.to_string(),
        name: name.to_string(),
    }
}

// R-030, S2-I7, S3-I4, S3-I75 to S3-I78: one `GET <base>/plans` with no query and the bearer
// token; id and name of each plan, in response order (E5), which is neither by id nor by name.
// `default_plan` and the other fields add no entry.
#[tokio::test]
async fn list_plans_returns_id_and_name_of_each_plan_in_response_order() {
    let body = r#"{"data":{"plans":[
        {"id":"p2","name":"Work","last_modified_on":"2026-12-24T02:20:01.866Z",
         "first_month":"2026-01-01","currency_format":null,"date_format":null},
        {"id":"p1","name":"Caf\u00e9 \"Home\""},
        {"id":"p3","name":"Trips"}],
        "default_plan":{"id":"p9","name":"Default"}}}"#;
    let fake = FakeYnab::start(200, body).await;
    let base = format!("{}/v1", fake.url());
    let plans = client(base).list_plans().await.unwrap();
    let expected = [
        plan("p2", "Work"),
        plan("p1", "Café \"Home\""),
        plan("p3", "Trips"),
    ];
    assert_eq!(plans, expected);
    let log = fake.requests();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].method, "GET");
    assert_eq!(log[0].path, "/v1/plans");
    assert_eq!(log[0].query, "");
    assert_eq!(log[0].header("authorization"), Some("Bearer tok-1"));
}

// R-030 (E1): an empty list is a result, not an error; `default_plan` may be null.
#[tokio::test]
async fn list_plans_returns_an_empty_list() {
    let fake = FakeYnab::start(200, r#"{"data":{"plans":[],"default_plan":null}}"#).await;
    let plans = client(fake.url()).list_plans().await.unwrap();
    assert_eq!(plans, []);
}

// R-030: a non-2xx response gives the same error as `get_plan` (D-11), after one request.
// The body also holds a plan list, which must not turn an error status into a result.
#[tokio::test]
async fn list_plans_maps_error_statuses_like_get_plan() {
    let limit = "YNAB limit reached; try later";
    for (status, id, text) in [
        (401, "401", "token invalid or revoked"),
        (403, "403.4", limit),
        (403, "403.1", "Boom"),
        (404, "404.2", "plan not found"),
        (429, "429", limit),
        (500, "500", "Boom"),
        (503, "503", "retry later"),
    ] {
        let body = serde_json::json!({
            "error": {"id": id, "name": "n", "detail": "Boom"},
            "data": {"plans": []}
        });
        let fake = FakeYnab::start(status, &body.to_string()).await;
        let err = client(fake.url()).list_plans().await.unwrap_err();
        assert_eq!(fake.requests().len(), 1, "status {status}");
        let expected = format!("YNAB HTTP {status} ({id} n): {text}");
        assert_eq!(err.to_string(), expected);
        let other = client(fake.url()).get_plan("p1", None).await.unwrap_err();
        assert_eq!(format!("{err:?}"), format!("{other:?}"));
    }
}

// R-030: an error body that does not parse keeps the status; a redirect is not followed.
#[tokio::test]
async fn list_plans_maps_an_error_without_body_to_the_status_text() {
    for (status, text) in [(500, "request failed"), (302, "request failed")] {
        let fake = FakeYnab::start(status, "").await;
        let err = client(fake.url()).list_plans().await.unwrap_err();
        assert_eq!(err.to_string(), format!("YNAB HTTP {status}: {text}"));
        assert!(
            matches!(&err, YnabError::Http { status: got, id: None, name: None, detail: None }
                if *got == status),
            "{err:?}"
        );
        assert_eq!(fake.requests().len(), 1, "status {status}");
    }
}

// R-030, S3-I75 to S3-I78: a 2xx body that is not a plan list gives `Parse`.
#[tokio::test]
async fn list_plans_maps_a_body_that_is_not_understood_to_parse_error() {
    for body in [
        "not json",
        "",
        "{}",
        r#"{"data":{"plans":null}}"#,
        r#"{"data":{"plans":[{"id":"p1"}]}}"#,
        r#"{"data":{"plans":[{"name":"Home"}]}}"#,
    ] {
        let fake = FakeYnab::start(200, body).await;
        let err = client(fake.url()).list_plans().await.unwrap_err();
        assert!(matches!(err, YnabError::Parse(_)), "{body}: {err:?}");
        let text = err.to_string();
        assert!(
            text.starts_with("YNAB response not understood: "),
            "{body}: {text}"
        );
    }
}

// R-030: no connection gives `Transport`, without the URL in its text.
#[tokio::test]
async fn list_plans_maps_a_refused_connection_to_transport_error() {
    // The listener is dropped at once, so nothing listens on its port.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let err = client(url).list_plans().await.unwrap_err();
    assert!(matches!(err, YnabError::Transport(_)), "got {err:?}");
    let text = err.to_string();
    assert!(text.starts_with("YNAB unreachable: "), "{text}");
    for part in ["127.0.0.1", "http://", "/plans"] {
        assert!(!text.contains(part), "{part} in {text}");
    }
}
