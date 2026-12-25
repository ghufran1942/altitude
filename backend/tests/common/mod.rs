//! Test harness: each test gets its own new database and its own server.
//!
//! Needs a PostgreSQL server. Start the sandbox with `sandbox/run.sh`, or set
//! TEST_DATABASE_URL (application role, CREATEDB) and TEST_SUPERUSER_URL.
#![allow(dead_code)]

use std::str::FromStr;

use altitude_backend::{realtime, AppState, Config};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, PgPool};
use uuid::Uuid;

pub fn admin_url() -> String {
    std::env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgres://altitude:altitude@localhost:55432/altitude".into())
}

pub fn superuser_url() -> String {
    std::env::var("TEST_SUPERUSER_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:55432/postgres".into())
}

/// A new empty database. Returns its pool and a guard that drops it.
pub async fn new_database(url: &str) -> (PgPool, DbGuard) {
    let admin = PgConnectOptions::from_str(url).expect("database url");
    let name = format!("t_{}", Uuid::new_v4().simple());
    let mut conn = admin
        .connect()
        .await
        .expect("connect to test postgres: run sandbox/run.sh");
    sqlx::query(&format!("create database {name}"))
        .execute(&mut conn)
        .await
        .unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect_with(admin.clone().database(&name))
        .await
        .unwrap();
    (pool, DbGuard { admin, name })
}

pub struct DbGuard {
    admin: PgConnectOptions,
    name: String,
}

impl DbGuard {
    pub async fn drop_db(self, pool: PgPool) {
        pool.close().await;
        let mut conn = self.admin.connect().await.unwrap();
        // Not `with (force)`: it fails when an autovacuum worker is in the database,
        // which the application role may not end. `pool.close()` can leave a session
        // open, so end those of this role; the plain drop stops the workers itself.
        sqlx::query(
            "select pg_terminate_backend(pid) from pg_stat_activity
             where datname = $1 and usename = current_user",
        )
        .bind(&self.name)
        .execute(&mut conn)
        .await
        .unwrap();
        sqlx::query(&format!("drop database if exists {}", self.name))
            .execute(&mut conn)
            .await
            .unwrap();
    }
}

pub struct TestApp {
    pub base: String,
    pub pool: PgPool,
    pub http: reqwest::Client,
    guard: Option<DbGuard>,
}

pub async fn spawn() -> TestApp {
    spawn_with(Config::for_tests()).await
}

pub async fn spawn_with(config: Config) -> TestApp {
    let (pool, guard) = new_database(&admin_url()).await;
    altitude_backend::migrate(&pool).await.unwrap();
    let hub = realtime::Hub::new();
    hub.start(pool.clone());
    let app = altitude_backend::router(AppState::new(pool.clone(), config, hub));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    TestApp {
        base: format!("http://{addr}"),
        pool,
        http: reqwest::Client::new(),
        guard: Some(guard),
    }
}

impl TestApp {
    pub async fn cleanup(mut self) {
        if let Some(g) = self.guard.take() {
            g.drop_db(self.pool.clone()).await;
        }
    }

    /// Send a request. `token` is an access token or None.
    pub async fn call(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut req = self.http.request(method, format!("{}{}", self.base, path));
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let res = req.send().await.unwrap();
        let status = res.status();
        let text = res.text().await.unwrap();
        let value = if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or(Value::String(text))
        };
        (status, value)
    }

    pub async fn get(&self, path: &str, token: &str) -> (StatusCode, Value) {
        self.call(Method::GET, path, Some(token), None).await
    }
    pub async fn post(&self, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, path, Some(token), Some(body)).await
    }
    pub async fn put(&self, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::PUT, path, Some(token), Some(body)).await
    }
    pub async fn patch(&self, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::PATCH, path, Some(token), Some(body))
            .await
    }
    pub async fn delete(&self, path: &str, token: &str) -> (StatusCode, Value) {
        self.call(Method::DELETE, path, Some(token), None).await
    }

    /// Sign up and return the session JSON.
    pub async fn signup(&self, email: &str, password: &str) -> Value {
        let (s, v) = self
            .call(
                Method::POST,
                "/api/auth/signup",
                None,
                Some(json!({ "email": email, "password": password })),
            )
            .await;
        assert_eq!(s, StatusCode::CREATED, "signup: {v}");
        v
    }

    pub async fn login(&self, email: &str, password: &str) -> (StatusCode, Value) {
        self.call(
            Method::POST,
            "/api/auth/login",
            None,
            Some(json!({ "email": email, "password": password })),
        )
        .await
    }
}

pub fn token(session: &Value) -> String {
    session["access_token"].as_str().unwrap().to_string()
}
