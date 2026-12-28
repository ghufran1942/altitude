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

use std::io::BufRead;
use std::net::SocketAddr;

use altitude_backend::config::{scheduler_period, YnabConfig};
use altitude_backend::ynab::scheduler::run_every;
use altitude_backend::{import, realtime, AppState, Config};
use anyhow::Context;
use chrono::Duration;
use clap::{Parser, Subcommand};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tokio::task::JoinHandle;

/// Altitude v2 backend.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// PostgreSQL connection URL of the v2 database. Every command but
    /// `healthcheck` needs it.
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: Option<String>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Apply migrations and serve the API (the default).
    Serve(ServeArgs),
    /// Apply migrations and exit.
    Migrate,
    /// Copy users and data from a v1 Supabase project into this database.
    ImportSupabase {
        /// Connection URL of the Supabase Postgres database.
        #[arg(long, env = "SUPABASE_DB_URL", hide_env_values = true)]
        from: String,
    },
    /// Create a user, or set the password of an existing one. Reads the
    /// password from ALTITUDE_PASSWORD, or else from the first line of stdin.
    CreateUser {
        #[arg(long)]
        email: String,
    },
    /// Exit 0 if the server on this host answers GET /healthz. For the
    /// container health check: the runtime image has no curl.
    Healthcheck {
        #[arg(long, default_value = "127.0.0.1:8080")]
        addr: SocketAddr,
    },
}

#[derive(clap::Args, Clone)]
struct ServeArgs {
    /// Address to listen on.
    #[arg(long, env = "BIND", default_value = "0.0.0.0:8080")]
    bind: SocketAddr,
    /// HMAC key for access tokens, at least 32 bytes.
    #[arg(long, env = "JWT_SECRET", hide_env_values = true)]
    jwt_secret: String,
    /// Access token lifetime in seconds.
    #[arg(long, env = "ACCESS_TTL_SECS", default_value_t = 900)]
    access_ttl_secs: i64,
    /// Refresh token lifetime in days.
    #[arg(long, env = "REFRESH_TTL_DAYS", default_value_t = 30)]
    refresh_ttl_days: i64,
    /// Allow POST /api/auth/signup.
    #[arg(long, env = "ALLOW_SIGNUP", default_value_t = false)]
    allow_signup: bool,
    /// Comma-separated origins allowed by CORS, for the native apps,
    /// for example capacitor://localhost,http://localhost.
    #[arg(long, env = "CORS_ORIGINS", value_delimiter = ',', default_value = "")]
    cors_origins: Vec<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "altitude_backend=info,tower_http=info".into()),
        )
        // No colour codes in container logs.
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .init();

    let cli = Cli::parse();
    if let Some(Command::Healthcheck { addr }) = cli.command {
        return healthcheck(addr).await;
    }
    let url = cli.database_url.context("set DATABASE_URL")?;
    let pool = connect(&url).await?;

    match cli.command {
        None => {
            // `serve` is the default; read its settings from the environment.
            let args = ServeArgs::try_parse_from_env()?;
            serve(pool, args).await
        }
        Some(Command::Serve(args)) => serve(pool, args).await,
        Some(Command::Migrate) => {
            altitude_backend::migrate(&pool).await?;
            println!("migrations applied");
            Ok(())
        }
        Some(Command::ImportSupabase { from }) => {
            altitude_backend::migrate(&pool).await?;
            let source = connect(&from).await.context("connect to Supabase")?;
            let report = import::import_supabase(&source, &pool).await?;
            println!("{:<14} {:>8} {:>9}", "table", "read", "inserted");
            for r in report {
                println!("{:<14} {:>8} {:>9}", r.table, r.read, r.inserted);
            }
            Ok(())
        }
        Some(Command::Healthcheck { .. }) => unreachable!("handled above"),
        Some(Command::CreateUser { email }) => {
            altitude_backend::migrate(&pool).await?;
            let password = match std::env::var("ALTITUDE_PASSWORD") {
                Ok(p) => p,
                Err(_) => std::io::stdin()
                    .lock()
                    .lines()
                    .next()
                    .context("no password on stdin")??,
            };
            let id = altitude_backend::create_user(&pool, &email, &password).await?;
            println!("user {id} ready: {email}");
            Ok(())
        }
    }
}

impl ServeArgs {
    /// Parse only the serve flags from the environment, for the default command.
    fn try_parse_from_env() -> anyhow::Result<Self> {
        #[derive(Parser)]
        struct Only {
            #[command(flatten)]
            args: ServeArgs,
        }
        Ok(Only::try_parse_from(["altitude-backend"])?.args)
    }
}

async fn healthcheck(addr: SocketAddr) -> anyhow::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let check = async {
        let mut stream = tokio::net::TcpStream::connect(addr).await?;
        stream
            .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut head = [0u8; 12];
        stream.read_exact(&mut head).await?;
        anyhow::ensure!(
            head.ends_with(b" 200"),
            "unhealthy: {}",
            String::from_utf8_lossy(&head)
        );
        Ok(())
    };
    tokio::time::timeout(std::time::Duration::from_secs(3), check).await?
}

async fn connect(url: &str) -> anyhow::Result<PgPool> {
    Ok(PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(url)
        .await?)
}

/// The settings of `serve`: its flags, and the YNAB variables read through `var`
/// (R-099, R-100).
fn build_config(args: ServeArgs, var: impl Fn(&str) -> Option<String>) -> anyhow::Result<Config> {
    let ynab = YnabConfig::from_values(
        var("YNAB_TOKEN"),
        var("YNAB_USER_EMAIL"),
        var("YNAB_PLAN_ID"),
        var("YNAB_SYNC_INTERVAL_MINUTES"),
    )?;
    Ok(Config {
        jwt_secret: args.jwt_secret.into_bytes(),
        access_ttl: Duration::seconds(args.access_ttl_secs),
        refresh_ttl: Duration::days(args.refresh_ttl_days),
        allow_signup: args.allow_signup,
        cors_origins: args
            .cors_origins
            .into_iter()
            .filter(|o| !o.is_empty())
            .collect(),
        ynab,
    })
}

/// Starts the scheduled sync (R-110, D-73). Returns `None` when the sync is off or its interval
/// is 0.
fn start_scheduler(pool: PgPool, config: &Config) -> Option<JoinHandle<()>> {
    let period = scheduler_period(config)?;
    let ynab = config.ynab.clone()?;
    Some(tokio::spawn(run_every(pool, ynab, period)))
}

async fn serve(pool: PgPool, args: ServeArgs) -> anyhow::Result<()> {
    if args.jwt_secret.len() < 32 {
        anyhow::bail!("JWT_SECRET must have at least 32 bytes");
    }
    let bind = args.bind;
    let config = build_config(args, |name| std::env::var(name).ok())?;
    altitude_backend::migrate(&pool).await?;
    start_scheduler(pool.clone(), &config);

    let hub = realtime::Hub::new();
    hub.start(pool.clone());
    let app = altitude_backend::router(AppState::new(pool, config, hub));

    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(addr = %bind, "listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(jwt_secret: String) -> ServeArgs {
        ServeArgs {
            bind: SocketAddr::from(([127, 0, 0, 1], 0)),
            jwt_secret,
            access_ttl_secs: 900,
            refresh_ttl_days: 30,
            allow_signup: true,
            cors_origins: vec![String::new(), "http://localhost".to_string()],
        }
    }

    fn vars(interval: &'static str) -> impl Fn(&str) -> Option<String> {
        move |name| {
            let value = match name {
                "YNAB_TOKEN" => "tok",
                "YNAB_USER_EMAIL" => "me@example.com",
                "YNAB_PLAN_ID" => "p1",
                "YNAB_SYNC_INTERVAL_MINUTES" => interval,
                _ => return None,
            };
            Some(value.to_string())
        }
    }

    // R-099, R-100: each variable reaches its own field; the flags reach theirs.
    #[test]
    fn build_config_fills_every_field() {
        let config = build_config(args("x".repeat(32)), vars("15")).unwrap();
        assert_eq!(config.jwt_secret, "x".repeat(32).into_bytes());
        assert_eq!(config.access_ttl, Duration::minutes(15));
        assert_eq!(config.refresh_ttl, Duration::days(30));
        assert!(config.allow_signup);
        assert_eq!(config.cors_origins, ["http://localhost"]);
        let ynab = config.ynab.unwrap();
        assert_eq!(ynab.token.expose(), "tok");
        assert_eq!(ynab.user_email, "me@example.com");
        assert_eq!(ynab.plan_id.as_deref(), Some("p1"));
        assert_eq!(ynab.interval_minutes, 15);
    }

    // R-099: no variable set turns the sync off. R-100: a bad interval is an error.
    #[test]
    fn build_config_without_ynab_and_with_a_bad_interval() {
        let off = build_config(args("x".repeat(32)), |_| None).unwrap();
        assert!(off.ynab.is_none());
        let err = build_config(args("x".repeat(32)), vars("4")).unwrap_err();
        let text = "YNAB_SYNC_INTERVAL_MINUTES must be 0 or 5..1440";
        assert_eq!(err.to_string(), text);
    }

    // `serve` checks its settings first and returns the error, so a closed pool, which
    // refuses every connection at once, is enough.
    #[tokio::test]
    async fn serve_refuses_a_short_jwt_secret() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://127.0.0.1:1/none")
            .unwrap();
        pool.close().await;
        let too_short = "JWT_SECRET must have at least 32 bytes";
        let err = serve(pool.clone(), args("x".repeat(31))).await.unwrap_err();
        assert_eq!(err.to_string(), too_short);
        // 32 bytes are enough: `serve` goes on and fails at the database.
        let err = serve(pool.clone(), args("x".repeat(32))).await.unwrap_err();
        assert_ne!(err.to_string(), too_short);
        // R-100: `serve` reads the process environment, and a bad interval stops it before it
        // uses the database. Only this test calls `serve`, so only this test sees the variable.
        std::env::set_var("YNAB_SYNC_INTERVAL_MINUTES", "4");
        let err = serve(pool, args("x".repeat(32))).await.unwrap_err();
        std::env::remove_var("YNAB_SYNC_INTERVAL_MINUTES");
        let text = "YNAB_SYNC_INTERVAL_MINUTES must be 0 or 5..1440";
        assert_eq!(err.to_string(), text);
    }

    // R-110, D-73, A167: a loop that stays alive when the sync is on and the interval is
    // not 0, and no task otherwise. The lazy pool is never used before the first period.
    #[tokio::test]
    async fn start_scheduler_starts_only_with_a_period() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://127.0.0.1:1/none")
            .unwrap();
        let config = |every| build_config(args("x".repeat(32)), vars(every)).unwrap();
        let task = start_scheduler(pool.clone(), &config("30")).expect("on, 30");
        tokio::task::yield_now().await;
        assert!(!task.is_finished());
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(start_scheduler(pool.clone(), &config("0")).is_none());
        let off = build_config(args("x".repeat(32)), |_| None).unwrap();
        assert!(start_scheduler(pool, &off).is_none());
    }
}
