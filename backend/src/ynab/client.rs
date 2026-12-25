//! HTTP client for the YNAB API (effectful).
//!
//! Each call sends exactly one request and never retries (R-031, ST-05). The token goes only
//! in the `Authorization: Bearer` header (R-014, ST-01, S1-R11).

use serde::Deserialize;

use crate::config::{Secret, YnabConfig};
use crate::ynab::wire::{ErrorResponse, PlanExport};

/// Query parameter of a delta request (S1-I38, S3-I6).
const LAST_KNOWLEDGE_PARAM: &str = "last_knowledge_of_server";

/// Error id of a 403 response when a data limit is reached (S1-I27).
const DATA_LIMIT_ID: &str = "403.4";

/// Text for a 429 response and for a 403 response with `DATA_LIMIT_ID` (R-021, K4).
const LIMIT_TEXT: &str = "YNAB limit reached; try later";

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
    /// The request did not complete. Holds the error text without the URL.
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

/// Client for one YNAB token. `Debug` prints the token masked (`Secret`).
#[derive(Debug)]
pub struct YnabClient {
    http: reqwest::Client,
    base_url: String,
    token: Secret,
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
        let mut request = self.http.get(url).bearer_auth(self.token.expose());
        if let Some(knowledge) = last_knowledge {
            request = request.query(&[(LAST_KNOWLEDGE_PARAM, knowledge)]);
        }
        let response = request.send().await.map_err(transport_error)?;
        let status = response.status();
        if !status.is_success() {
            return Err(http_error(response).await);
        }
        let body = response.bytes().await.map_err(transport_error)?;
        let parsed: PlanExportResponse =
            serde_json::from_slice(&body).map_err(|e| YnabError::Parse(e.to_string()))?;
        Ok(parsed.data)
    }
}

/// Maps a non-2xx response to `Http`. A body that cannot be read counts as one that does not
/// parse, so that the status is kept (R-024).
async fn http_error(response: reqwest::Response) -> YnabError {
    let status = response.status().as_u16();
    let parsed = match response.bytes().await {
        Ok(body) => serde_json::from_slice::<ErrorResponse>(&body).ok(),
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

/// Maps a reqwest error to `Transport`, dropping the URL from its text (D-11).
fn transport_error(error: reqwest::Error) -> YnabError {
    YnabError::Transport(error.without_url().to_string())
}
