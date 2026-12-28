//! The test helper tries only a lost database connection again (R-208, R-209,
//! D-69, G-29). The proxy tests need the sandbox database (`sandbox/run.sh`).
//! No test checks the elapsed time or a printed line.

mod common;

use std::io::{Error as IoError, ErrorKind};
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use common::{admin_url, new_database, retry_lost};
use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection, PgPool};
use tokio::io::{copy_bidirectional, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The start of the text that sqlx 0.8.6 gives when the server closes the
/// connection (D-69). sqlx adds its source location after it.
const CLOSED: &str = "unexpected response from SSLRequest: 0x00";

// ----- proxy -----

struct Plan {
    /// Connections that the proxy still has to close.
    to_close: usize,
    /// It closes none before the server has answered this many connections.
    after_answered: usize,
    /// Connections that the proxy closed: the forced losses.
    forced: usize,
    /// Connections whose SSLRequest the server answered. A real lost connection
    /// (D-69) has no answer, so it is in neither count.
    answered: usize,
}

/// A local proxy to the sandbox database that closes chosen connections.
struct Proxy {
    url: String,
    plan: Arc<Mutex<Plan>>,
}

impl Proxy {
    /// Closes the next `to_close` connections after `after_answered` answered ones.
    async fn start(to_close: usize, after_answered: usize) -> Proxy {
        let mut url = reqwest::Url::parse(&admin_url()).unwrap();
        let server = format!("{}:{}", url.host_str().unwrap(), url.port().unwrap_or(5432));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        url.set_host(Some("127.0.0.1")).unwrap();
        url.set_port(Some(listener.local_addr().unwrap().port()))
            .unwrap();
        let plan = Arc::new(Mutex::new(Plan {
            to_close,
            after_answered,
            forced: 0,
            answered: 0,
        }));
        let shared = plan.clone();
        tokio::spawn(async move {
            loop {
                let (client, _) = listener.accept().await.unwrap();
                let close = {
                    let mut p = shared.lock().unwrap();
                    let close = p.to_close > 0 && p.answered >= p.after_answered;
                    if close {
                        p.to_close -= 1;
                        p.forced += 1;
                    }
                    close
                };
                let server = server.clone();
                let shared = shared.clone();
                // An error ends the task and closes the client: a real loss.
                tokio::spawn(async move { serve(client, close, &server, &shared).await });
            }
        });
        Proxy {
            url: url.to_string(),
            plan,
        }
    }

    fn forced(&self) -> usize {
        self.plan.lock().unwrap().forced
    }

    fn answered(&self) -> usize {
        self.plan.lock().unwrap().answered
    }

    fn close_next(&self, n: usize) {
        self.plan.lock().unwrap().to_close = n;
    }
}

/// Closes `client`, or forwards it to `server`.
async fn serve(
    mut client: TcpStream,
    close: bool,
    server: &str,
    plan: &Mutex<Plan>,
) -> std::io::Result<()> {
    // Read the 8 bytes of the SSLRequest before a close, so that the client
    // gets an end of stream and not a reset.
    let mut request = [0u8; 8];
    client.read_exact(&mut request).await?;
    if close {
        return Ok(());
    }
    let mut upstream = TcpStream::connect(server).await?;
    upstream.write_all(&request).await?;
    let answer = upstream.read_u8().await?;
    plan.lock().unwrap().answered += 1;
    client.write_u8(answer).await?;
    copy_bidirectional(&mut client, &mut upstream).await?;
    Ok(())
}

/// Asserts that the pool answers `select 1` and returns its database name.
async fn answers_select_1(pool: &PgPool) -> String {
    let (one, name): (i32, String) = sqlx::query_as("select 1, current_database()::text")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(one, 1);
    name
}

async fn database_count(name: &str) -> i64 {
    let options = PgConnectOptions::from_str(&admin_url()).unwrap();
    let mut conn = retry_lost("connect", || options.connect()).await.unwrap();
    let n = sqlx::query_scalar("select count(*) from pg_database where datname = $1")
        .bind(name)
        .fetch_one(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    n
}

// ----- new_database and drop_db through the proxy -----

// R-208, D-69: 2 lost connections at the first connect.
#[tokio::test]
async fn new_database_tries_a_lost_first_connect_again() {
    let proxy = Proxy::start(2, 0).await;
    let (pool, guard) = new_database(&proxy.url).await;
    answers_select_1(&pool).await;
    assert_eq!(proxy.forced(), 2);
    guard.drop_db(pool).await;
}

// R-208, D-69: 2 lost connections at `drop_db`.
#[tokio::test]
async fn drop_db_tries_a_lost_connect_again_and_drops_the_database() {
    let proxy = Proxy::start(0, 0).await;
    let (pool, guard) = new_database(&proxy.url).await;
    let name = answers_select_1(&pool).await;
    assert_eq!(database_count(&name).await, 1);
    proxy.close_next(2);
    guard.drop_db(pool).await;
    assert_eq!(proxy.forced(), 2);
    assert_eq!(database_count(&name).await, 0);
}

// R-208, D-69: the lost connection is the one of the pool, the first after the
// answered connection for `create database`.
#[tokio::test]
async fn new_database_tries_a_lost_pool_connect_again() {
    let proxy = Proxy::start(1, 1).await;
    let (pool, guard) = new_database(&proxy.url).await;
    answers_select_1(&pool).await;
    assert_eq!(proxy.forced(), 1);
    guard.drop_db(pool).await;
}

// R-208 (6 tries), D-69: a real closed connection, every time.
#[tokio::test]
async fn retry_lost_stops_after_6_lost_connections() {
    let proxy = Proxy::start(usize::MAX, 0).await;
    let options = PgConnectOptions::from_str(&proxy.url).unwrap();
    let result = retry_lost("connect", || options.connect()).await;
    match result {
        Err(sqlx::Error::Protocol(text)) => assert!(text.starts_with(CLOSED), "{text}"),
        other => panic!("expected the closed connection error, got {other:?}"),
    }
    assert_eq!(proxy.forced(), 6);
}

// R-209, G-29: a server error at the connect is not a lost connection.
#[tokio::test]
async fn new_database_ends_at_the_first_server_error() {
    let proxy = Proxy::start(0, 0).await;
    let mut url = reqwest::Url::parse(&proxy.url).unwrap();
    url.set_path("/no_such_database");
    let url = url.to_string();
    let joined = tokio::spawn(async move {
        new_database(&url).await;
    })
    .await;
    let panic = joined.expect_err("new_database must end").into_panic();
    let text = panic
        .downcast_ref::<String>()
        .expect("panic text with the error");
    for part in ["3D000", "no_such_database", "does not exist"] {
        assert!(text.contains(part), "{text}");
    }
    // Without real lost connections, which the helper may try again.
    assert_eq!(proxy.answered(), 1);
}

// ----- retry_lost with given errors -----

/// `retry_lost` with a call that always gives `error()`: the result and the calls.
async fn always(error: impl Fn(usize) -> sqlx::Error) -> (Result<u32, sqlx::Error>, usize) {
    let mut calls = 0;
    let result = retry_lost("connect", || {
        calls += 1;
        let e = error(calls);
        async move { Err(e) }
    })
    .await;
    (result, calls)
}

/// `retry_lost` with a call that gives `error`, then 7: the value and the calls.
async fn once_then_value(error: sqlx::Error) -> (u32, usize) {
    let mut calls = 0;
    let mut first = Some(error);
    let result = retry_lost("pool", || {
        calls += 1;
        let e = first.take();
        async move { e.map_or(Ok(7), Err) }
    })
    .await;
    (result.expect("the value of the second call"), calls)
}

fn io(kind: ErrorKind, text: &str) -> sqlx::Error {
    sqlx::Error::Io(IoError::new(kind, text.to_string()))
}

#[tokio::test]
async fn retry_lost_gives_the_first_value_with_1_call() {
    let mut calls = 0;
    let result = retry_lost("connect", || {
        calls += 1;
        async { Ok(7) }
    })
    .await;
    assert_eq!(result.unwrap(), 7);
    assert_eq!(calls, 1);
}

// R-209, D-69: each lost connection of the list is tried again.
#[tokio::test]
async fn retry_lost_tries_each_lost_connection_again() {
    for kind in [
        ErrorKind::UnexpectedEof,
        ErrorKind::ConnectionReset,
        ErrorKind::ConnectionAborted,
        ErrorKind::BrokenPipe,
    ] {
        assert_eq!(once_then_value(io(kind, "lost")).await, (7, 2), "{kind:?}");
    }
    // The bare text of D-69, and the text as sqlx 0.8.6 gives it.
    for text in [
        CLOSED.to_string(),
        format!("{CLOSED} (sqlx_postgres::connection::tls:95)"),
    ] {
        let closed = sqlx::Error::Protocol(text.clone());
        assert_eq!(once_then_value(closed).await, (7, 2), "{text}");
    }
}

// R-208 (6 tries): the error is that of the sixth call.
#[tokio::test]
async fn retry_lost_ends_with_the_error_of_the_sixth_call() {
    let (result, calls) = always(|n| io(ErrorKind::ConnectionReset, &format!("call {n}"))).await;
    assert_eq!(calls, 6);
    match result {
        Err(sqlx::Error::Io(e)) => {
            assert_eq!(e.kind(), ErrorKind::ConnectionReset);
            assert_eq!(e.to_string(), "call 6");
        }
        other => panic!("expected the sixth Io error, got {other:?}"),
    }
}

// R-209: connection refused ends at the first try.
#[tokio::test]
async fn retry_lost_does_not_try_a_refused_connection_again() {
    let (result, calls) = always(|_| io(ErrorKind::ConnectionRefused, "refused")).await;
    assert_eq!(calls, 1);
    match result {
        Err(sqlx::Error::Io(e)) => {
            assert_eq!(e.kind(), ErrorKind::ConnectionRefused);
            assert_eq!(e.to_string(), "refused");
        }
        other => panic!("expected the same Io error, got {other:?}"),
    }
}

// R-209: a pool timeout ends at the first try.
#[tokio::test]
async fn retry_lost_does_not_try_a_pool_timeout_again() {
    let (result, calls) = always(|_| sqlx::Error::PoolTimedOut).await;
    assert_eq!(calls, 1);
    assert!(
        matches!(result, Err(sqlx::Error::PoolTimedOut)),
        "{result:?}"
    );
}

// R-209, D-69: another protocol error, also another SSLRequest answer.
#[tokio::test]
async fn retry_lost_does_not_try_another_protocol_error_again() {
    for text in ["other", "unexpected response from SSLRequest: 0x45"] {
        let (result, calls) = always(|_| sqlx::Error::Protocol(text.to_string())).await;
        assert_eq!(calls, 1, "{text}");
        match result {
            Err(sqlx::Error::Protocol(got)) => assert_eq!(got, text),
            other => panic!("expected the same Protocol error, got {other:?}"),
        }
    }
}

// ----- the 4 connections of the pool (R-218, D-71) -----

/// Holds 4 connections at once, each answering `select 1` in its own session.
/// The pool then has no fifth one to give.
async fn holds_4_connections(pool: &PgPool) {
    let mut held = Vec::new();
    let mut sessions = std::collections::HashSet::new();
    for n in 1..=4 {
        let mut conn = pool.acquire().await.unwrap_or_else(|e| panic!("{n}: {e}"));
        let (one, pid): (i32, i32) = sqlx::query_as("select 1, pg_backend_pid()")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        assert_eq!(one, 1);
        sessions.insert(pid);
        held.push(conn);
    }
    assert_eq!(sessions.len(), 4);
    assert!(pool.try_acquire().is_none(), "a fifth connection");
}

// R-218, D-71: a loss at the second, third or fourth connection of the pool, after
// 1 answered connection for `create database` and those of the pool before it.
// The third connection of the proxy is the second of the pool. 5 losses are the
// most that the retry of R-208 gets over.
#[tokio::test]
async fn new_database_tries_each_lost_pool_connection_again() {
    for (lost, answered_before) in [(1, 2), (1, 3), (1, 4), (5, 2)] {
        let proxy = Proxy::start(lost, answered_before).await;
        let (pool, guard) = new_database(&proxy.url).await;
        // Read before `drop_db`, whose connect the proxy would close otherwise.
        assert_eq!(proxy.forced(), lost, "after {answered_before} answered");
        assert_eq!(pool.size(), 4);
        guard.drop_db(pool).await;
    }
}

// R-218, D-71: all 4 are open when `new_database` returns, so `migrate` and 4
// users at once need no new connection, and the pool opens none.
#[tokio::test]
async fn new_database_returns_a_pool_that_opens_no_new_connection() {
    let proxy = Proxy::start(0, 0).await;
    let (pool, guard) = new_database(&proxy.url).await;
    proxy.close_next(usize::MAX);
    assert_eq!(pool.size(), 4);
    assert_eq!(pool.options().get_max_connections(), 4);
    assert!(altitude_backend::migrate(&pool).await.expect("migrate"));
    holds_4_connections(&pool).await;
    assert_eq!(proxy.forced(), 0);
    proxy.close_next(0);
    guard.drop_db(pool).await;
}
