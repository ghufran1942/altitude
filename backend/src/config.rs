use chrono::Duration;

/// Runtime settings. `main.rs` fills them from the environment.
#[derive(Clone, Debug)]
pub struct Config {
    /// HMAC key for access tokens. At least 32 bytes.
    pub jwt_secret: Vec<u8>,
    /// Lifetime of an access token.
    pub access_ttl: Duration,
    /// Lifetime of a refresh token (one signed-in device).
    pub refresh_ttl: Duration,
    /// If false, POST /api/auth/signup is refused. Create users with the
    /// `create-user` command instead.
    pub allow_signup: bool,
    /// Origins allowed by CORS, for the native apps. The web app is served
    /// from the same origin as the API and needs no entry.
    pub cors_origins: Vec<String>,
}

impl Config {
    /// Settings for tests and local runs.
    pub fn for_tests() -> Self {
        Self {
            jwt_secret: b"test-secret-test-secret-test-secret!".to_vec(),
            access_ttl: Duration::minutes(15),
            refresh_ttl: Duration::days(30),
            allow_signup: true,
            cors_origins: vec![],
        }
    }
}
