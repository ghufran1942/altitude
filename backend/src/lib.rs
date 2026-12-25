//! Altitude v2 backend: auth, workspace sync and budget API on PostgreSQL.
//!
//! The binary (`main.rs`) is a thin CLI around this library, so the
//! integration tests in `tests/` can build the same router.

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::float_arithmetic
    )
)]

pub mod auth;
pub mod config;
pub mod error;
pub mod import;
pub mod realtime;
pub mod routes;
pub mod ynab;

use std::sync::Arc;

use sqlx::PgPool;

pub use config::Config;

/// The schema migrations in `database/migrations/`, embedded at compile time.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../database/migrations");

/// Shared state for every request handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub hub: realtime::Hub,
}

impl AppState {
    pub fn new(pool: PgPool, config: Config, hub: realtime::Hub) -> Self {
        Self {
            pool,
            config: Arc::new(config),
            hub,
        }
    }
}

/// Apply pending migrations, unless this server is a read-only standby.
/// Returns true if migrations ran.
pub async fn migrate(pool: &PgPool) -> anyhow::Result<bool> {
    let standby: bool = sqlx::query_scalar("select pg_is_in_recovery()")
        .fetch_one(pool)
        .await?;
    if standby {
        tracing::warn!("database is a read-only standby: migrations skipped");
        return Ok(false);
    }
    MIGRATOR.run(pool).await?;
    Ok(true)
}

pub use routes::{create_user, router};
