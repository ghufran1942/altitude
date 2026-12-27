use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// Every error a handler can return. The JSON body is `{"error": "..."}`.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    BadRequest(String),
    #[error("not signed in")]
    Unauthorized,
    #[error("wrong email or password")]
    BadLogin,
    #[error("{0}")]
    Forbidden(String),
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Conflict(String),
    #[error("the server is a read-only standby")]
    ReadOnly,
    /// YNAB failed, or its data cannot be used (D-11).
    #[error("{0}")]
    Upstream(String),
    #[error("internal error")]
    Internal(#[from] anyhow::Error),
}

pub type ApiResult<T> = Result<T, ApiError>;

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        if let sqlx::Error::RowNotFound = e {
            return ApiError::NotFound;
        }
        if let Some(db) = e.as_database_error() {
            // https://www.postgresql.org/docs/current/errcodes-appendix.html
            match db.code().as_deref() {
                Some("23505") => return ApiError::Conflict("already exists".into()),
                Some("23503") => return ApiError::BadRequest("unknown reference".into()),
                Some("23514") | Some("23502") | Some("22P02") | Some("22007") | Some("22008")
                | Some("22003") => {
                    tracing::warn!(error = db.message(), "invalid value");
                    return ApiError::BadRequest("invalid value".into());
                }
                Some("25006") => return ApiError::ReadOnly,
                _ => {}
            }
        }
        ApiError::Internal(e.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self {
            ApiError::BadRequest(_) => StatusCode::BAD_REQUEST,
            ApiError::Unauthorized | ApiError::BadLogin => StatusCode::UNAUTHORIZED,
            ApiError::Forbidden(_) => StatusCode::FORBIDDEN,
            ApiError::NotFound => StatusCode::NOT_FOUND,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::ReadOnly => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::Upstream(_) => StatusCode::BAD_GATEWAY,
            ApiError::Internal(e) => {
                tracing::error!(error = ?e, "internal error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        (status, Json(json!({ "error": self.to_string() }))).into_response()
    }
}
