//! HTTP client for the YNAB API (effectful).
//!
//! Each call sends exactly one request and never retries (R-031, ST-05). The token goes only
//! in the `Authorization: Bearer` header (R-014, ST-01, S1-R11).

use std::time::Duration;

use serde::Deserialize;

use crate::config::{Secret, YnabConfig};
use crate::ynab::wire::{ErrorResponse, PlanExport, PlanSummary};

/// Query parameter of a delta request (S1-I38, S3-I6).
const LAST_KNOWLEDGE_PARAM: &str = "last_knowledge_of_server";

/// Error id of a 403 response when a data limit is reached (S1-I27).
const DATA_LIMIT_ID: &str = "403.4";

/// Text for a 429 response and for a 403 response with `DATA_LIMIT_ID` (R-021, K4).
const LIMIT_TEXT: &str = "YNAB limit reached; try later";

/// Largest response body that is read: 128 MiB (R-026, D-10).
const MAX_BODY_BYTES: usize = 134_217_728;

/// A failed YNAB call. Texts name no token and no URL (D-11, ST-03).
#[derive(Debug, thiserror::Error)]
pub enum YnabError {
    /// A non-2xx response. `id`, `name` and `detail` are the values of the error body, or all
    /// `None` when the body does not parse as `ErrorResponse` (R-024, K2).
    #[error(
        "YNAB HTTP {status}{}: {}",
        http_label(.id.as_deref(), .name.as_deref()),
        http_text(*.status, .id.as_deref(), .detail.as_deref())
    )]
    Http {
        status: u16,
        id: Option<String>,
        name: Option<String>,
        detail: Option<String>,
    },
    /// The request, with its body, took longer than the configured timeout (R-027).
    #[error("YNAB request timed out after {secs} s")]
    Timeout { secs: u64 },
    /// The response body is larger than `MAX_BODY_BYTES` (R-026).
    #[error("YNAB response larger than 128 MiB")]
    TooLarge,
    /// The request did not complete for another reason. Holds the error text without the URL.
    #[error("YNAB unreachable: {0}")]
    Transport(String),
    /// A 2xx body that does not match the wire types. Holds the serde text (R-025, A33).
    #[error("YNAB response not understood: {0}")]
    Parse(String),
}

/// The body of `GET /plans/{plan_id}` (S3-I7, S3-I85).
#[derive(Deserialize)]
struct PlanExportResponse {
    data: PlanExport,
}

/// The body of `GET /plans` (S3-I4, S3-I75).
#[derive(Deserialize)]
struct PlanListResponse {
    data: PlanList,
}

/// `data` of `GET /plans`. S3 requires `plans`, so a body without it is refused (S3-I75).
#[derive(Deserialize)]
struct PlanList {
    plans: Vec<PlanSummary>,
}

/// Client for one YNAB token. `Debug` prints the token masked (`Secret`).
#[derive(Debug)]
pub struct YnabClient {
    http: reqwest::Client,
    base_url: String,
    token: Secret,
    timeout: Duration,
}

impl YnabClient {
    /// Builds a client with the base URL, token and timeout of `cfg`.
    pub fn new(cfg: &YnabConfig) -> Result<Self, YnabError> {
        let http = reqwest::Client::builder()
            .timeout(cfg.timeout)
            // A followed redirect is a second request with the token (R-031).
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(transport_error)?;
        Ok(Self {
            http,
            base_url: cfg.base_url.clone(),
            token: cfg.token.clone(),
            timeout: cfg.timeout,
        })
    }

    /// `GET <base>/plans/<plan_id>`, with `last_knowledge_of_server=<k>` when `last_knowledge`
    /// is `Some(k)` and no query when it is `None` (R-014, R-015). Returns `data.plan` and
    /// `data.server_knowledge` of a 2xx response (R-016).
    pub async fn get_plan(
        &self,
        plan_id: &str,
        last_knowledge: Option<i64>,
    ) -> Result<PlanExport, YnabError> {
        let url = format!("{}/plans/{}", self.base_url, plan_id);
        let mut request = self.http.get(url);
        if let Some(knowledge) = last_knowledge {
            request = request.query(&[(LAST_KNOWLEDGE_PARAM, knowledge)]);
        }
        let body = self.send(request).await?;
        let parsed: PlanExportResponse =
            serde_json::from_slice(&body).map_err(|e| YnabError::Parse(e.to_string()))?;
        Ok(parsed.data)
    }

    /// `GET <base>/plans` without a query. Returns the id and name of each plan, in response
    /// order (R-030).
    pub async fn list_plans(&self) -> Result<Vec<PlanSummary>, YnabError> {
        let url = format!("{}/plans", self.base_url);
        let body = self.send(self.http.get(url)).await?;
        let parsed: PlanListResponse =
            serde_json::from_slice(&body).map_err(|e| YnabError::Parse(e.to_string()))?;
        Ok(parsed.data.plans)
    }

    /// Sends `request` once with the token and returns the body of a 2xx response. The size
    /// and time limits and the error mapping hold for every call (R-020 to R-028).
    async fn send(&self, request: reqwest::RequestBuilder) -> Result<Vec<u8>, YnabError> {
        let timeout_secs = self.timeout.as_secs();
        let response = request
            .bearer_auth(self.token.expose())
            .send()
            .await
            .map_err(|e| request_error(e, timeout_secs))?;
        if !response.status().is_success() {
            return Err(http_error(response, MAX_BODY_BYTES, timeout_secs).await);
        }
        read_limited(response, MAX_BODY_BYTES, timeout_secs).await
    }
}

/// Reads a body of at most `limit` bytes. A larger one gives `TooLarge` without reading the
/// rest (R-026).
async fn read_limited(
    mut response: reqwest::Response,
    limit: usize,
    timeout_secs: u64,
) -> Result<Vec<u8>, YnabError> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| request_error(e, timeout_secs))?
    {
        if body.len() + chunk.len() > limit {
            return Err(YnabError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Maps a non-2xx response to `Http`. A body over the limit or the timeout gives that error
/// (R-026, R-027). A body that cannot be read for another reason counts as one that does not
/// parse, so that the status is kept (R-024).
async fn http_error(response: reqwest::Response, limit: usize, timeout_secs: u64) -> YnabError {
    let status = response.status().as_u16();
    let parsed = match read_limited(response, limit, timeout_secs).await {
        Ok(body) => serde_json::from_slice::<ErrorResponse>(&body).ok(),
        Err(error @ (YnabError::TooLarge | YnabError::Timeout { .. })) => return error,
        Err(_) => None,
    };
    match parsed {
        Some(body) => YnabError::Http {
            status,
            id: Some(body.error.id),
            name: Some(body.error.name),
            detail: Some(body.error.detail),
        },
        None => YnabError::Http {
            status,
            id: None,
            name: None,
            detail: None,
        },
    }
}

/// ` (<id> <name>)`, or an empty text without both values (D-11).
fn http_label(id: Option<&str>, name: Option<&str>) -> String {
    match (id, name) {
        (Some(id), Some(name)) => format!(" ({id} {name})"),
        _ => String::new(),
    }
}

/// The `<text>` part of a non-2xx error (R-020 to R-023, D-11).
fn http_text<'a>(status: u16, id: Option<&str>, detail: Option<&'a str>) -> &'a str {
    match status {
        401 => "token invalid or revoked",
        429 => LIMIT_TEXT,
        403 if id == Some(DATA_LIMIT_ID) => LIMIT_TEXT,
        503 => "retry later",
        404 => "plan not found",
        _ => detail.unwrap_or("request failed"),
    }
}

/// Maps an error of a sent request: `Timeout` when the time ran out (R-027), else `Transport`.
fn request_error(error: reqwest::Error, timeout_secs: u64) -> YnabError {
    if error.is_timeout() {
        YnabError::Timeout { secs: timeout_secs }
    } else {
        transport_error(error)
    }
}

/// Maps a reqwest error to `Transport`, dropping the URL from its text (D-11).
fn transport_error(error: reqwest::Error) -> YnabError {
    YnabError::Transport(error.without_url().to_string())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    const TOO_LARGE: &str = "YNAB response larger than 128 MiB";

    /// Answers one request with `status` and a chunked body, one chunk per part, then closes.
    /// With `complete` false the last chunk is missing: the connection is cut.
    async fn response(status: u16, parts: &[&[u8]], complete: bool) -> reqwest::Response {
        let mut raw =
            format!("HTTP/1.1 {status} X\r\nTransfer-Encoding: chunked\r\n\r\n").into_bytes();
        for part in parts {
            raw.extend(format!("{:x}\r\n", part.len()).into_bytes());
            raw.extend_from_slice(part);
            raw.extend_from_slice(b"\r\n");
        }
        if complete {
            raw.extend_from_slice(b"0\r\n\r\n");
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = socket.read(&mut buffer).unwrap();
                assert!(n > 0, "request cut off");
                request.extend_from_slice(&buffer[..n]);
            }
            socket.write_all(&raw).unwrap();
        });
        reqwest::get(url).await.unwrap()
    }

    // R-026, D-10: 128 MiB.
    #[test]
    fn body_limit_is_128_mib() {
        assert_eq!(MAX_BODY_BYTES, 134_217_728);
    }

    // R-026: a body of at most the limit is returned whole.
    #[tokio::test]
    async fn reader_returns_a_body_up_to_the_limit() {
        let half = [b'a'; 512];
        let cases: [(&[&[u8]], usize); 3] = [(&[], 0), (&[&half], 512), (&[&half, &half], 1024)];
        for (parts, len) in cases {
            let body = read_limited(response(200, parts, true).await, 1024, 60).await;
            assert_eq!(body.unwrap(), vec![b'a'; len]);
        }
    }

    // R-026: one byte more is refused, in one chunk or summed over several. In the last case
    // the connection is cut after byte 1025, so reading on would give another error.
    #[tokio::test]
    async fn reader_refuses_a_body_over_the_limit_without_reading_the_rest() {
        let cases: [(&[&[u8]], bool); 3] = [
            (&[&[b'a'; 1025]], true),
            (&[&[b'a'; 512], &[b'a'; 513]], true),
            (&[&[b'a'; 1025]], false),
        ];
        for (parts, complete) in cases {
            let body = read_limited(response(200, parts, complete).await, 1024, 60).await;
            let err = body.unwrap_err();
            assert!(matches!(err, YnabError::TooLarge), "got {err:?}");
            assert_eq!(err.to_string(), TOO_LARGE);
        }
    }

    // R-028, D-11: a cut connection is not a size or time error.
    #[tokio::test]
    async fn reader_reports_a_cut_connection_as_unreachable() {
        let body = read_limited(response(200, &[b"abc"], false).await, 1024, 60).await;
        let err = body.unwrap_err();
        assert!(matches!(err, YnabError::Transport(_)), "got {err:?}");
        assert!(err.to_string().starts_with("YNAB unreachable: "), "{err}");
        assert!(!err.to_string().contains("127.0.0.1"), "{err}");
    }

    // R-026: the limit holds for a non-2xx response too, also when its body would parse.
    #[tokio::test]
    async fn oversized_error_body_is_too_large_not_http() {
        let json = br#"{"error":{"id":"500","name":"x","detail":"Boom"}}"#;
        let mut body = json.to_vec();
        body.resize(1025, b' ');
        for status in [429, 500] {
            let err = http_error(response(status, &[&body], true).await, 1024, 60).await;
            assert!(matches!(err, YnabError::TooLarge), "got {err:?}");
            assert_eq!(err.to_string(), TOO_LARGE);
        }
    }

    // R-024, R-021: a non-2xx body cut off keeps the status, without id, name and detail.
    #[tokio::test]
    async fn cut_error_body_keeps_the_status() {
        for (status, text) in [
            (429, "YNAB HTTP 429: YNAB limit reached; try later"),
            (500, "YNAB HTTP 500: request failed"),
        ] {
            let cut = response(status, &[br#"{"error":"#], false).await;
            let err = http_error(cut, 1024, 60).await;
            assert_eq!(err.to_string(), text);
            assert!(
                matches!(err, YnabError::Http { status: s, id: None, name: None, detail: None } if s == status),
                "got {err:?}"
            );
        }
    }
}
