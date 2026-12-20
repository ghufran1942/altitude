//! Passwords, tokens and the `AuthUser` extractor.
//!
//! * Passwords: argon2id PHC strings. Accounts migrated from Supabase have
//!   bcrypt hashes (`$2a$...`); they still verify, and `verify_password`
//!   tells the caller to re-hash them with argon2id.
//! * Access token: a short-lived HS256 JWT with the user id in `sub`.
//! * Refresh token: 32 random bytes, base64url. The database stores only
//!   its SHA-256 hash (table `sessions`), one row per signed-in device.

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::config::Config;
use crate::error::ApiError;
use crate::AppState;

/// A hash that matches no password. Used for accounts with no password
/// (for example Supabase OAuth users) and to keep the login time the same
/// when the email is unknown.
pub const NO_PASSWORD: &str = "!";

const DUMMY_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$4R+1vYbn7yfu3W0yJTqyMlFqtzzGdyGvjMpoOUBlYsk";

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!("hash password: {e}"))?;
    Ok(hash.to_string())
}

/// Result of a password check.
#[derive(Debug, PartialEq, Eq)]
pub enum Verified {
    No,
    Yes,
    /// The password is right, but the stored hash is bcrypt. Re-hash it.
    YesRehash,
}

pub fn verify_password(password: &str, stored: &str) -> Verified {
    if stored.starts_with("$2") {
        return match bcrypt::verify(password, stored) {
            Ok(true) => Verified::YesRehash,
            _ => Verified::No,
        };
    }
    match PasswordHash::new(stored) {
        Ok(parsed)
            if Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok() =>
        {
            Verified::Yes
        }
        _ => Verified::No,
    }
}

/// Spend the same time as a real check, for an unknown email.
pub fn verify_dummy(password: &str) {
    let _ = verify_password(password, DUMMY_HASH);
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: Uuid,
    iat: i64,
    exp: i64,
}

pub fn issue_access_token(config: &Config, user_id: Uuid) -> anyhow::Result<String> {
    let now = Utc::now();
    let claims = Claims {
        sub: user_id,
        iat: now.timestamp(),
        exp: (now + config.access_ttl).timestamp(),
    };
    Ok(encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(&config.jwt_secret),
    )?)
}

/// The user id and expiry time of a valid access token.
pub fn check_access_token(config: &Config, token: &str) -> Result<(Uuid, i64), ApiError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = 5;
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(&config.jwt_secret),
        &validation,
    )
    .map_err(|_| ApiError::Unauthorized)?;
    Ok((data.claims.sub, data.claims.exp))
}

/// A new refresh token and the hash to store for it.
pub fn new_refresh_token() -> (String, Vec<u8>) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_refresh_token(&token);
    (token, hash)
}

pub fn hash_refresh_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// The signed-in user of a request, from `Authorization: Bearer <token>`.
#[derive(Debug, Clone, Copy)]
pub struct AuthUser {
    pub id: Uuid,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(ApiError::Unauthorized)?;
        let token = header
            .strip_prefix("Bearer ")
            .ok_or(ApiError::Unauthorized)?;
        let (id, _) = check_access_token(&state.config, token)?;
        Ok(AuthUser { id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2_round_trip() {
        let h = hash_password("correct horse").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert_eq!(verify_password("correct horse", &h), Verified::Yes);
        assert_eq!(verify_password("wrong", &h), Verified::No);
    }

    #[test]
    fn bcrypt_hash_verifies_and_asks_for_rehash() {
        // Supabase stores bcrypt with the $2a$ prefix and cost 10.
        let h = bcrypt::hash_with_result("legacy-pass", 10)
            .unwrap()
            .format_for_version(bcrypt::Version::TwoA);
        assert!(h.starts_with("$2a$10$"));
        assert_eq!(verify_password("legacy-pass", &h), Verified::YesRehash);
        assert_eq!(verify_password("nope", &h), Verified::No);
    }

    #[test]
    fn no_password_never_matches() {
        assert_eq!(verify_password("", NO_PASSWORD), Verified::No);
        assert_eq!(verify_password("!", NO_PASSWORD), Verified::No);
    }

    #[test]
    fn dummy_hash_is_valid_phc() {
        assert!(PasswordHash::new(DUMMY_HASH).is_ok());
    }

    #[test]
    fn access_token_round_trip_and_tamper() {
        let cfg = Config::for_tests();
        let id = Uuid::new_v4();
        let t = issue_access_token(&cfg, id).unwrap();
        assert_eq!(check_access_token(&cfg, &t).unwrap().0, id);
        let mut other = cfg.clone();
        other.jwt_secret = b"another-secret-another-secret-0000".to_vec();
        assert!(check_access_token(&other, &t).is_err());
    }

    #[test]
    fn refresh_token_hash_matches() {
        let (t, h) = new_refresh_token();
        assert_eq!(t.len(), 43);
        assert_eq!(hash_refresh_token(&t), h);
    }
}
