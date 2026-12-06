use crate::config::Config;
use crate::errors::error;
use axum::{
    extract::Request,
    http::{StatusCode, header},
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::Deserialize;
use std::sync::OnceLock;

static KEY: OnceLock<DecodingKey> = OnceLock::new();
static VALIDATION: OnceLock<Validation> = OnceLock::new();

#[derive(Clone, Deserialize)]
pub struct Claims {
    pub sub: String,
    #[serde(default = "default_role")]
    pub role: String,
}

fn default_role() -> String {
    "user".into()
}

pub fn load_key(config: &Config) {
    let path = &config.public_key_path;
    let pem = std::fs::read(path).unwrap_or_else(|_| panic!("Clé publique illisible : {path}"));
    let key = DecodingKey::from_rsa_pem(&pem).expect("Clé publique invalide");
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&[config.issuer.as_str()]);
    validation.set_audience(&[config.audience.as_str()]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    KEY.set(key).ok();
    VALIDATION.set(validation).ok();
}

pub async fn require_token(mut request: Request, next: Next) -> Result<Response, Response> {
    let unauthorized = || {
        let mut response = error(StatusCode::UNAUTHORIZED, "Jeton manquant ou invalide");
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, "Bearer".parse().unwrap());
        response
    };
    let token = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(unauthorized)?;
    let claims = decode::<Claims>(token, KEY.get().unwrap(), VALIDATION.get().unwrap())
        .map_err(|_| unauthorized())?
        .claims;
    request.extensions_mut().insert(claims);
    Ok(next.run(request).await)
}
