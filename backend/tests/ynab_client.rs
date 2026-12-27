//! YNAB client against the local fake server (R-014 to R-016, R-019, R-025,
//! R-031).

mod fake_ynab;

use std::time::Duration;

use altitude_backend::config::{Secret, YnabConfig};
use altitude_backend::ynab::client::{YnabClient, YnabError};
use fake_ynab::FakeYnab;

const TOKEN: &str = "tok-1";
const PARSE_PREFIX: &str = "YNAB response not understood: ";

fn plan_body() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/ynab/plan_small.json"
    );
    std::fs::read_to_string(path).unwrap()
}

fn client_for(fake: &FakeYnab) -> YnabClient {
    let cfg = YnabConfig {
        token: Secret::new(TOKEN),
        user_email: "me@example.com".to_string(),
        plan_id: None,
        interval_minutes: 30,
        base_url: fake.url(),
        timeout: Duration::from_secs(60),
    };
    YnabClient::new(&cfg).unwrap()
}

// R-014, ST-01: path, method and bearer header; token nowhere else.
#[tokio::test]
async fn get_plan_sends_get_with_bearer_header_and_no_other_token_copy() {
    let fake = FakeYnab::start(200, &plan_body()).await;
    client_for(&fake).get_plan("p1", None).await.unwrap();
    let log = fake.requests();
    assert_eq!(log.len(), 1);
    let req = &log[0];
    assert_eq!(req.method, "GET");
    assert_eq!(req.path, "/plans/p1");
    assert_eq!(req.header("authorization"), Some("Bearer tok-1"));
    assert!(!req.path.contains(TOKEN));
    assert!(!req.query.contains(TOKEN));
    for (name, value) in &req.headers {
        if name != "authorization" {
            assert!(!value.contains(TOKEN), "token in header {name}");
        }
    }
}

// R-015, S3-I6: Some(k) adds the delta query, also for the knowledge 0.
#[tokio::test]
async fn get_plan_with_knowledge_sends_last_knowledge_of_server() {
    let fake = FakeYnab::start(200, &plan_body()).await;
    client_for(&fake).get_plan("p1", Some(100)).await.unwrap();
    client_for(&fake).get_plan("p1", Some(0)).await.unwrap();
    let log = fake.requests();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].path, "/plans/p1");
    assert_eq!(log[0].query, "last_knowledge_of_server=100");
    assert_eq!(log[1].query, "last_knowledge_of_server=0");
}

// R-015: None sends no query at all.
#[tokio::test]
async fn get_plan_without_knowledge_sends_empty_query() {
    let fake = FakeYnab::start(200, &plan_body()).await;
    client_for(&fake).get_plan("p1", None).await.unwrap();
    assert_eq!(fake.requests()[0].query, "");
}

// R-016: data.plan and data.server_knowledge of the fixture.
#[tokio::test]
async fn get_plan_returns_plan_and_server_knowledge_of_the_fixture() {
    let fake = FakeYnab::start(200, &plan_body()).await;
    let export = client_for(&fake).get_plan("p1", None).await.unwrap();
    assert_eq!(export.server_knowledge, 42);
    assert_eq!(export.plan.id, "11111111-1111-4111-8111-111111111111");
    assert_eq!(export.plan.name, "Household");
}

// R-016 edge E1: server_knowledge 0 parses.
#[tokio::test]
async fn get_plan_accepts_server_knowledge_zero() {
    let body = plan_body().replace("\"server_knowledge\": 42", "\"server_knowledge\": 0");
    assert!(body.contains("\"server_knowledge\": 0"));
    let fake = FakeYnab::start(200, &body).await;
    let export = client_for(&fake).get_plan("p1", None).await.unwrap();
    assert_eq!(export.server_knowledge, 0);
}

// R-019: a transaction dated 2026-02-30 gives Parse; only the prefix is checked.
#[tokio::test]
async fn get_plan_maps_an_impossible_date_to_parse_error() {
    let body = plan_body().replace("2026-03-02", "2026-02-30");
    assert!(body.contains("2026-02-30"));
    let fake = FakeYnab::start(200, &body).await;
    let err = client_for(&fake).get_plan("p1", None).await.unwrap_err();
    assert!(matches!(err, YnabError::Parse(_)), "got {err:?}");
    assert!(err.to_string().starts_with(PARSE_PREFIX), "got {err}");
}

// R-025: a 200 body that does not match the wire types gives Parse.
#[tokio::test]
async fn get_plan_maps_a_body_without_plan_to_parse_error() {
    let fake = FakeYnab::start(200, r#"{"data":{}}"#).await;
    let err = client_for(&fake).get_plan("p1", None).await.unwrap_err();
    assert!(matches!(err, YnabError::Parse(_)), "got {err:?}");
    assert!(err.to_string().starts_with(PARSE_PREFIX), "got {err}");
}

// R-025 edge E2: a body that is not JSON also gives Parse.
#[tokio::test]
async fn get_plan_maps_a_non_json_body_to_parse_error() {
    let fake = FakeYnab::start(200, "not json").await;
    let err = client_for(&fake).get_plan("p1", None).await.unwrap_err();
    assert!(matches!(err, YnabError::Parse(_)), "got {err:?}");
    assert!(err.to_string().starts_with(PARSE_PREFIX), "got {err}");
}

// R-031, ST-05: a failing call sends exactly one request.
#[tokio::test]
async fn get_plan_sends_one_request_when_the_server_answers_500() {
    let fake = FakeYnab::start(
        500,
        r#"{"error":{"id":"500","name":"internal_server_error","detail":"Boom"}}"#,
    )
    .await;
    let err = client_for(&fake).get_plan("p1", None).await.unwrap_err();
    assert!(
        matches!(err, YnabError::Http { status: 500, .. }),
        "got {err:?}"
    );
    assert_eq!(fake.requests().len(), 1);
}

// R-031: a 429 is not retried either.
#[tokio::test]
async fn get_plan_sends_one_request_when_the_server_answers_429() {
    let fake = FakeYnab::start(429, "").await;
    let err = client_for(&fake).get_plan("p1", Some(7)).await.unwrap_err();
    assert!(
        matches!(err, YnabError::Http { status: 429, .. }),
        "got {err:?}"
    );
    assert_eq!(fake.requests().len(), 1);
}

// R-031, A10: a redirect is not followed; it is an HTTP error like any other non-2xx.
#[tokio::test]
async fn get_plan_sends_one_request_when_the_server_answers_a_redirect() {
    for code in [301, 302, 303, 307, 308] {
        let fake = FakeYnab::start(code, "").await;
        let result = client_for(&fake).get_plan("p1", None).await;
        assert_eq!(fake.requests().len(), 1, "status {code}");
        let err = result.unwrap_err();
        assert!(
            matches!(err, YnabError::Http { status, .. } if status == code),
            "status {code}: got {err:?}"
        );
    }
}

// R-031: a successful call sends exactly one request.
#[tokio::test]
async fn get_plan_sends_one_request_when_it_succeeds() {
    let fake = FakeYnab::start(200, &plan_body()).await;
    client_for(&fake).get_plan("p1", None).await.unwrap();
    assert_eq!(fake.requests().len(), 1);
}
