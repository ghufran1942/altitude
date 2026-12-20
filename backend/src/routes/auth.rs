use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::{self, AuthUser, Verified};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

#[derive(Deserialize)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct UserOut {
    pub id: Uuid,
    pub email: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Session {
    pub access_token: String,
    pub token_type: &'static str,
    /// Seconds until the access token expires.
    pub expires_in: i64,
    pub refresh_token: String,
    pub user: UserOut,
}

const MIN_PASSWORD: usize = 8;
const MAX_PASSWORD: usize = 1024;

fn check_email(email: &str) -> ApiResult<String> {
    let email = email.trim();
    let ok = email.len() <= 254
        && email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    if !ok {
        return Err(ApiError::BadRequest("enter a valid email address".into()));
    }
    Ok(email.to_string())
}

fn check_password(password: &str) -> ApiResult<()> {
    if password.len() < MIN_PASSWORD || password.len() > MAX_PASSWORD {
        return Err(ApiError::BadRequest(format!(
            "the password must have {MIN_PASSWORD} to {MAX_PASSWORD} characters"
        )));
    }
    Ok(())
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(256).collect())
}

/// Hash on a blocking thread: argon2 takes tens of milliseconds of CPU.
async fn hash(password: String) -> ApiResult<String> {
    tokio::task::spawn_blocking(move || auth::hash_password(&password))
        .await
        .map_err(|e| ApiError::Internal(e.into()))?
        .map_err(ApiError::Internal)
}

async fn verify(password: String, stored: Option<String>) -> ApiResult<Verified> {
    tokio::task::spawn_blocking(move || match stored {
        Some(h) => auth::verify_password(&password, &h),
        None => {
            auth::verify_dummy(&password);
            Verified::No
        }
    })
    .await
    .map_err(|e| ApiError::Internal(e.into()))
}

/// Create a session row and the tokens for it.
async fn open_session(
    s: &AppState,
    exec: impl sqlx::PgExecutor<'_>,
    user: UserOut,
    agent: Option<String>,
) -> ApiResult<Session> {
    let (refresh_token, refresh_hash) = auth::new_refresh_token();
    sqlx::query(
        "insert into sessions (user_id, refresh_token_hash, user_agent, expires_at)
         values ($1, $2, $3, $4)",
    )
    .bind(user.id)
    .bind(&refresh_hash)
    .bind(agent)
    .bind(Utc::now() + s.config.refresh_ttl)
    .execute(exec)
    .await?;
    Ok(Session {
        access_token: auth::issue_access_token(&s.config, user.id)?,
        token_type: "Bearer",
        expires_in: s.config.access_ttl.num_seconds(),
        refresh_token,
        user,
    })
}

pub async fn signup(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(c): Json<Credentials>,
) -> ApiResult<(StatusCode, Json<Session>)> {
    if !s.config.allow_signup {
        return Err(ApiError::Forbidden(
            "sign-up is turned off on this server".into(),
        ));
    }
    let email = check_email(&c.email)?;
    check_password(&c.password)?;
    let password_hash = hash(c.password).await?;
    let user = sqlx::query_as::<_, UserOut>(
        "insert into users (email, password_hash) values ($1, $2)
         returning id, email::text, created_at",
    )
    .bind(&email)
    .bind(&password_hash)
    .fetch_one(&s.pool)
    .await
    .map_err(|e| match ApiError::from(e) {
        ApiError::Conflict(_) => ApiError::Conflict("this email already has an account".into()),
        other => other,
    })?;
    let session = open_session(&s, &s.pool, user, user_agent(&headers)).await?;
    Ok((StatusCode::CREATED, Json(session)))
}

#[derive(sqlx::FromRow)]
struct LoginRow {
    id: Uuid,
    email: String,
    created_at: DateTime<Utc>,
    password_hash: String,
}

pub async fn login(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(c): Json<Credentials>,
) -> ApiResult<Json<Session>> {
    let row = sqlx::query_as::<_, LoginRow>(
        "select id, email::text, created_at, password_hash from users where email = $1::citext",
    )
    .bind(c.email.trim())
    .fetch_optional(&s.pool)
    .await?;

    let stored = row.as_ref().map(|r| r.password_hash.clone());
    let verdict = verify(c.password.clone(), stored).await?;
    let Some(row) = row else {
        return Err(ApiError::BadLogin);
    };
    match verdict {
        Verified::No => return Err(ApiError::BadLogin),
        Verified::Yes => {}
        Verified::YesRehash => {
            // A bcrypt hash from Supabase: replace it with argon2id now that
            // the plain password is known.
            let new_hash = hash(c.password).await?;
            sqlx::query("update users set password_hash = $2, updated_at = now() where id = $1")
                .bind(row.id)
                .bind(new_hash)
                .execute(&s.pool)
                .await?;
        }
    }
    // Refresh tokens of devices that never came back: remove the expired ones.
    sqlx::query("delete from sessions where user_id = $1 and expires_at <= now()")
        .bind(row.id)
        .execute(&s.pool)
        .await?;
    let user = UserOut {
        id: row.id,
        email: row.email,
        created_at: row.created_at,
    };
    Ok(Json(
        open_session(&s, &s.pool, user, user_agent(&headers)).await?,
    ))
}

/// Swap a refresh token for a new session. The old refresh token stops
/// working, so a stolen token that is used twice fails.
pub async fn refresh(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(r): Json<RefreshRequest>,
) -> ApiResult<Json<Session>> {
    let mut tx = s.pool.begin().await?;
    let user_id: Option<Uuid> = sqlx::query_scalar(
        "delete from sessions where refresh_token_hash = $1 and expires_at > now()
         returning user_id",
    )
    .bind(auth::hash_refresh_token(&r.refresh_token))
    .fetch_optional(&mut *tx)
    .await?;
    let user_id = user_id.ok_or(ApiError::Unauthorized)?;
    let user =
        sqlx::query_as::<_, UserOut>("select id, email::text, created_at from users where id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
    let session = open_session(&s, &mut *tx, user, user_agent(&headers)).await?;
    tx.commit().await?;
    Ok(Json(session))
}

pub async fn logout(
    State(s): State<AppState>,
    Json(r): Json<RefreshRequest>,
) -> ApiResult<StatusCode> {
    sqlx::query("delete from sessions where refresh_token_hash = $1")
        .bind(auth::hash_refresh_token(&r.refresh_token))
        .execute(&s.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(State(s): State<AppState>, user: AuthUser) -> ApiResult<Json<UserOut>> {
    let u =
        sqlx::query_as::<_, UserOut>("select id, email::text, created_at from users where id = $1")
            .bind(user.id)
            .fetch_optional(&s.pool)
            .await?
            .ok_or(ApiError::Unauthorized)?;
    Ok(Json(u))
}

/// Create a user from the command line (`altitude-backend create-user`).
pub async fn create_user(pool: &sqlx::PgPool, email: &str, password: &str) -> anyhow::Result<Uuid> {
    let email = check_email(email).map_err(|e| anyhow::anyhow!("{e}"))?;
    check_password(password).map_err(|e| anyhow::anyhow!("{e}"))?;
    let hash = auth::hash_password(password)?;
    let id = sqlx::query_scalar(
        "insert into users (email, password_hash) values ($1, $2)
         on conflict (email) do update set password_hash = excluded.password_hash, updated_at = now()
         returning id",
    )
    .bind(email)
    .bind(hash)
    .fetch_one(pool)
    .await?;
    Ok(id)
}
