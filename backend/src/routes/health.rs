use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

use crate::AppState;

/// Liveness: the process answers.
pub async fn healthz() -> &'static str {
    "ok"
}

/// Readiness: the database answers. `role` is `primary` or `standby`, so a
/// load balancer or failover script can tell the two servers apart.
pub async fn readyz(State(s): State<AppState>) -> (StatusCode, Json<Value>) {
    match sqlx::query_scalar::<_, bool>("select pg_is_in_recovery()")
        .fetch_one(&s.pool)
        .await
    {
        Ok(standby) => (
            StatusCode::OK,
            Json(json!({ "db": "ok", "role": if standby { "standby" } else { "primary" } })),
        ),
        Err(e) => {
            tracing::warn!(error = %e, "readiness check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "db": "down" })),
            )
        }
    }
}
