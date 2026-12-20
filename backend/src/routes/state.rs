//! The workspace: one JSON document per user, with live sync.

use std::time::Duration;

use axum::extract::ws::{Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use crate::auth::{self, AuthUser};
use crate::error::ApiResult;
use crate::AppState;

#[derive(Serialize, sqlx::FromRow)]
pub struct StateOut {
    pub data: Option<Value>,
    pub writer_id: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct StateIn {
    pub data: Value,
    pub writer_id: Option<String>,
}

async fn load(s: &AppState, user_id: Uuid) -> ApiResult<StateOut> {
    Ok(sqlx::query_as::<_, StateOut>(
        "select data, writer_id, updated_at from app_state where user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&s.pool)
    .await?
    .unwrap_or(StateOut {
        data: None,
        writer_id: None,
        updated_at: None,
    }))
}

/// The user's workspace. `data` is null if the user never saved one.
pub async fn get_state(State(s): State<AppState>, user: AuthUser) -> ApiResult<Json<StateOut>> {
    Ok(Json(load(&s, user.id).await?))
}

/// Replace the workspace. Last write wins.
pub async fn put_state(
    State(s): State<AppState>,
    user: AuthUser,
    Json(body): Json<StateIn>,
) -> ApiResult<Json<Value>> {
    let updated_at: DateTime<Utc> = sqlx::query_scalar(
        "insert into app_state (user_id, data, writer_id, updated_at) values ($1, $2, $3, now())
         on conflict (user_id) do update
           set data = excluded.data, writer_id = excluded.writer_id, updated_at = now()
         returning updated_at",
    )
    .bind(user.id)
    .bind(&body.data)
    .bind(&body.writer_id)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(json!({ "updated_at": updated_at })))
}

/// WebSocket for live changes. Browsers cannot set headers on a WebSocket,
/// so the protocol starts with a message instead of a header:
///
/// 1. Client sends `{"type":"auth","token":"<access token>"}` within 10 s.
/// 2. Server sends `{"type":"ready"}`.
/// 3. Server sends `{"type":"state","data":...,"writer_id":...,"updated_at":...}`
///    after every write to the user's workspace, from any device. The client
///    ignores messages with its own writer_id.
///
/// The server closes the socket when the access token expires. The client
/// then refreshes its token and connects again.
pub async fn ws(State(s): State<AppState>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |socket| async move {
        if let Err(e) = run_socket(s, socket).await {
            tracing::debug!(error = %e, "websocket closed");
        }
    })
}

#[derive(Deserialize)]
struct AuthMessage {
    #[serde(rename = "type")]
    kind: String,
    token: String,
}

async fn send_json(socket: &mut WebSocket, v: Value) -> anyhow::Result<()> {
    socket
        .send(Message::Text(Utf8Bytes::from(v.to_string())))
        .await?;
    Ok(())
}

async fn run_socket(s: AppState, mut socket: WebSocket) -> anyhow::Result<()> {
    // Subscribe before auth, so no change between auth and the first recv is lost.
    let mut changes = s.hub.subscribe();

    let first = tokio::time::timeout(Duration::from_secs(10), socket.recv()).await;
    let Ok(Some(Ok(Message::Text(text)))) = first else {
        return Ok(());
    };
    let auth = serde_json::from_str::<AuthMessage>(&text)
        .ok()
        .filter(|m| m.kind == "auth");
    let checked = auth.and_then(|m| auth::check_access_token(&s.config, &m.token).ok());
    let Some((user_id, exp)) = checked else {
        send_json(
            &mut socket,
            json!({ "type": "error", "error": "not signed in" }),
        )
        .await?;
        return Ok(());
    };
    send_json(&mut socket, json!({ "type": "ready" })).await?;

    let left = (exp - Utc::now().timestamp()).max(0) as u64;
    let expiry = tokio::time::sleep(Duration::from_secs(left));
    tokio::pin!(expiry);

    loop {
        tokio::select! {
            _ = &mut expiry => {
                send_json(&mut socket, json!({ "type": "expired" })).await?;
                return Ok(());
            }
            change = changes.recv() => match change {
                Ok(c) if c.user_id == user_id => {
                    let st = load(&s, user_id).await.map_err(|e| anyhow::anyhow!("{e}"))?;
                    send_json(&mut socket, json!({
                        "type": "state",
                        "data": st.data,
                        "writer_id": st.writer_id,
                        "updated_at": st.updated_at,
                    })).await?;
                }
                Ok(_) => {}
                // Too slow to keep up: send the current state once.
                Err(RecvError::Lagged(_)) => {
                    let st = load(&s, user_id).await.map_err(|e| anyhow::anyhow!("{e}"))?;
                    send_json(&mut socket, json!({
                        "type": "state", "data": st.data, "writer_id": st.writer_id, "updated_at": st.updated_at,
                    })).await?;
                }
                Err(RecvError::Closed) => return Ok(()),
            },
            msg = socket.recv() => match msg {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return Ok(()),
                // Pings are answered by axum. Other client messages are ignored.
                Some(Ok(_)) => {}
            },
        }
    }
}
