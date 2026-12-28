//! A local fake of the YNAB API for client tests (ST-36, D-34). It records each request. A fake
//! from `start` answers every request with one fixed status and body. A fake from `start_answers`
//! answers the listed paths, and 404 with an empty body to every other request. A 3xx answer has
//! a `Location` header that points back to the fake.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use axum::extract::{Request, State};
use axum::http::header::{HeaderValue, LOCATION};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Router;
use tokio::net::TcpListener;

/// One request as the fake saw it.
#[derive(Debug, Clone)]
pub struct Recorded {
    /// When the request arrived.
    pub at: chrono::DateTime<chrono::Utc>,
    pub method: String,
    pub path: String,
    /// The raw query, empty when the URL has none.
    pub query: String,
    /// Header name (lower case) and value.
    pub headers: Vec<(String, String)>,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Clone)]
struct Shared {
    /// `(path and query, status, body)`.
    answers: Vec<(String, u16, String)>,
    /// The answer to a request that `answers` does not list.
    status: u16,
    body: String,
    log: Arc<Mutex<Vec<Recorded>>>,
}

pub struct FakeYnab {
    url: String,
    log: Arc<Mutex<Vec<Recorded>>>,
}

impl FakeYnab {
    /// Starts a server on a free local port that answers `status` and `body`.
    pub async fn start(status: u16, body: &str) -> Self {
        Self::serve(Vec::new(), status, body).await
    }

    /// Starts a server that answers each listed `(path and query, status, body)`, for example
    /// `/plans/p1?last_knowledge_of_server=42`, and 404 with an empty body to any other request.
    pub async fn start_answers(answers: Vec<(String, u16, String)>) -> Self {
        Self::serve(answers, 404, "").await
    }

    async fn serve(answers: Vec<(String, u16, String)>, status: u16, body: &str) -> Self {
        let log = Arc::new(Mutex::new(Vec::new()));
        let shared = Shared {
            answers,
            status,
            body: body.to_string(),
            log: log.clone(),
        };
        let app = Router::new().fallback(answer).with_state(shared);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self { url, log }
    }

    /// Base URL without a trailing slash.
    pub fn url(&self) -> String {
        self.url.clone()
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.log.lock().unwrap().clone()
    }
}

async fn answer(State(shared): State<Shared>, req: Request) -> Response {
    let recorded = Recorded {
        at: chrono::Utc::now(),
        method: req.method().to_string(),
        path: req.uri().path().to_string(),
        query: req.uri().query().unwrap_or("").to_string(),
        headers: req
            .headers()
            .iter()
            .map(|(n, v)| (n.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
            .collect(),
    };
    shared.log.lock().unwrap().push(recorded);
    let target = req.uri().path_and_query().map_or("", |t| t.as_str());
    let listed = shared.answers.into_iter().find(|a| a.0 == target);
    let (status, body) = listed.map_or((shared.status, shared.body), |a| (a.1, a.2));
    let mut response = (
        StatusCode::from_u16(status).unwrap(),
        [("content-type", "application/json")],
        body,
    )
        .into_response();
    if response.status().is_redirection() {
        let location = HeaderValue::from_static("/plans/redirected");
        response.headers_mut().insert(LOCATION, location);
    }
    response
}
