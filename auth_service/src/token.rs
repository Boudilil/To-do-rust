use crate::config::Config;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize)]
struct Claims<'a> {
    iss: &'a str,
    sub: &'a str,
    aud: &'a str,
    role: &'a str,
    iat: u64,
    exp: u64,
}

pub fn issue(
    config: &Config,
    key: &EncodingKey,
    sub: &str,
    role: &str,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let claims = Claims {
        iss: &config.issuer,
        sub,
        aud: &config.audience,
        role,
        iat: now,
        exp: now + config.token_ttl_seconds,
    };
    encode(&Header::new(Algorithm::RS256), &claims, key)
}
