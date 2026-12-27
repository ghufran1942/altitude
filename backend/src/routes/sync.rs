//! The YNAB sync: its status and a run on request. Only the sync user sees
//! these routes; everyone else gets 404 (R-102, D-23).

use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::Json;
use serde_json::{Map, Value};

use crate::auth::AuthUser;
use crate::config::YnabConfig;
use crate::error::{ApiError, ApiResult};
use crate::ynab::model::SyncMode;
use crate::ynab::sync::{self, SyncError, SyncReport, SyncStatus};
use crate::AppState;

/// Start of the text that a run stores for a database failure (`SyncError::Db`).
const STORED_DB_ERROR: &str = "database error: ";

/// The sync state of the signed-in user (R-103). A stored database error is shortened, because
/// its full text can name SQL objects (ST-31).
pub async fn get_status(State(s): State<AppState>, user: AuthUser) -> ApiResult<Json<SyncStatus>> {
    let cfg = visible_config(&s, user).await?;
    let mut status = sync::status(&s.pool, cfg, user.id)
        .await
        .map_err(db_error)?;
    if let Some(run) = &mut status.last_run {
        if let Some(text) = &mut run.error {
            if text.starts_with(STORED_DB_ERROR) {
                *text = "database error".to_string();
            }
        }
    }
    Ok(Json(status))
}

/// Run one sync and return its report. `{"replace": true}` replaces all budget data; `{}` and
/// `{"replace": false}` run a delta sync (R-104, R-106, R-107).
pub async fn post_sync(
    State(s): State<AppState>,
    user: AuthUser,
    body: Result<Json<Map<String, Value>>, JsonRejection>,
) -> ApiResult<Json<SyncReport>> {
    // Before the body check, so that a bad body does not reveal the route (R-102).
    let cfg = visible_config(&s, user).await?.clone();
    let Json(body) = body.map_err(|e| ApiError::BadRequest(e.body_text()))?;
    let mode = requested_mode(&body)?;
    // In its own task, so that the run ends and stores its outcome when the client goes away.
    let run = tokio::spawn(async move { sync::run_sync(&s.pool, &cfg, user.id, mode).await });
    let report = run.await.map_err(join_error)?.map_err(sync_error)?;
    Ok(Json(report))
}

/// The sync settings, or `NotFound` when the sync is off, no user has the sync email or the
/// caller is another user (R-102).
async fn visible_config(s: &AppState, user: AuthUser) -> ApiResult<&YnabConfig> {
    let cfg = s.config.ynab.as_ref().ok_or(ApiError::NotFound)?;
    let sync_user = sync::sync_user(&s.pool, cfg).await.map_err(db_error)?;
    if sync_user != Some(user.id) {
        return Err(ApiError::NotFound);
    }
    Ok(cfg)
}

/// The mode of a request body: `{}` or `{"replace": <bool>}`, nothing else (R-108). The body is
/// a map and not a derived struct, because a derived struct also accepts `[]` and `[true]`.
fn requested_mode(body: &Map<String, Value>) -> ApiResult<SyncMode> {
    match (body.len(), body.get("replace")) {
        (0, _) | (1, Some(Value::Bool(false))) => Ok(SyncMode::Delta),
        (1, Some(Value::Bool(true))) => Ok(SyncMode::Replace),
        _ => Err(ApiError::BadRequest(
            "body must be {} or {\"replace\": true or false}".into(),
        )),
    }
}

/// The answer to a failed run (R-104, R-107, ST-29).
fn sync_error(e: SyncError) -> ApiError {
    match e {
        SyncError::FirstSyncRequired | SyncError::Busy | SyncError::PlanChanged { .. } => {
            ApiError::Conflict(e.to_string())
        }
        SyncError::Standby => ApiError::ReadOnly,
        SyncError::Ynab(_) | SyncError::Map(_) | SyncError::Plan(_) => {
            ApiError::Upstream(e.to_string())
        }
        SyncError::Db(e) => db_error(e),
        SyncError::Internal => ApiError::Internal(anyhow::anyhow!("ynab sync run panicked")),
    }
}

/// Always `Internal` (R-107): `From<sqlx::Error>` answers 400, 404, 409 or 503 for some errors.
fn db_error(e: sqlx::Error) -> ApiError {
    ApiError::Internal(e.into())
}

/// Answers as `Internal`. The panic text can hold any value, so it is left out (ST-03).
fn join_error(e: tokio::task::JoinError) -> anyhow::Error {
    anyhow::anyhow!("sync task lost, panic: {}", e.is_panic())
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use serde_json::{json, Value};

    use crate::ynab::sync::SyncError;

    // R-162, R-107, ST-42: a run that ended in a panic answers 500 with the fixed text.
    #[tokio::test]
    async fn internal_answers_500_internal_error() {
        let response = super::sync_error(SyncError::Internal).into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body, json!({"error": "internal error"}));
    }

    #[tokio::test]
    async fn join_error_leaves_out_the_panic_text() {
        let run = tokio::spawn(async { panic!("tok-secret-123") });
        let error = super::join_error(run.await.unwrap_err());
        assert_eq!(format!("{error:#}"), "sync task lost, panic: true");
    }
}
