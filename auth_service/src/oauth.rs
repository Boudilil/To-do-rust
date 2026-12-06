use crate::config::Config;
use crate::errors::problem;
use crate::{token, users};
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::EncodingKey;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const STATE_LIFETIME: Duration = Duration::from_secs(600);
const MAX_PENDING: usize = 10_000;
const STATE_COOKIE: &str = "oauth_state";

pub struct AppState {
    pub config: Config,
    pub key: EncodingKey,
    pub pool: PgPool,
    pub http: reqwest::Client,
    pub pending: Mutex<HashMap<String, Pending>>,
}

pub struct Pending {
    verifier: String,
    created: Instant,
}

#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct GoogleToken {
    access_token: String,
}

#[derive(Deserialize)]
struct UserInfo {
    sub: String,
    email: String,
    email_verified: Option<bool>,
    name: Option<String>,
}

#[derive(Serialize)]
struct Token {
    token: String,
}

fn random_token(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::rng().fill_bytes(&mut buffer);
    URL_SAFE_NO_PAD.encode(buffer)
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

fn state_cookie(state: &AppState, value: &str, max_age: u64) -> String {
    let secure = if state.config.redirect_uri.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!("{STATE_COOKIE}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}")
}

pub async fn login(State(state): State<Arc<AppState>>) -> Response {
    let oauth_state = random_token(24);
    let verifier = random_token(32);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    {
        let mut pending = state.pending.lock().unwrap();
        pending.retain(|_, entry| entry.created.elapsed() < STATE_LIFETIME);
        if pending.len() >= MAX_PENDING {
            return problem(StatusCode::SERVICE_UNAVAILABLE, "Trop de connexions en cours");
        }
        pending.insert(
            oauth_state.clone(),
            Pending {
                verifier,
                created: Instant::now(),
            },
        );
    }
    let url = reqwest::Url::parse_with_params(
        &state.config.google_auth_url,
        &[
            ("response_type", "code"),
            ("client_id", state.config.google_client_id.as_str()),
            ("redirect_uri", state.config.redirect_uri.as_str()),
            ("scope", "openid email profile"),
            ("state", oauth_state.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
        ],
    );
    let Ok(url) = url else {
        tracing::error!("GOOGLE_AUTH_URL invalide");
        return problem(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne");
    };
    let headers = [
        (header::LOCATION, url.to_string()),
        (header::SET_COOKIE, state_cookie(&state, &oauth_state, 600)),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    (StatusCode::FOUND, headers).into_response()
}

pub async fn callback(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(callback): Query<Callback>,
) -> Response {
    let Some(returned_state) = callback.state else {
        return problem(StatusCode::BAD_REQUEST, "Paramètre state manquant");
    };
    let pending = state.pending.lock().unwrap().remove(&returned_state);
    let cookie_matches = cookie_value(&headers, STATE_COOKIE).as_deref() == Some(&returned_state);
    let verifier = match pending {
        Some(entry) if cookie_matches && entry.created.elapsed() < STATE_LIFETIME => entry.verifier,
        _ => {
            tracing::warn!("state invalide, expiré ou déjà utilisé");
            return problem(StatusCode::BAD_REQUEST, "Connexion invalide ou expirée");
        }
    };
    if let Some(error) = callback.error {
        tracing::info!(error = %error, "connexion refusée côté Google");
        return problem(StatusCode::UNAUTHORIZED, "Connexion refusée");
    }
    let Some(code) = callback.code else {
        return problem(StatusCode::BAD_REQUEST, "Paramètre code manquant");
    };

    let google_token = state
        .http
        .post(&state.config.google_token_url)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", state.config.redirect_uri.as_str()),
            ("client_id", state.config.google_client_id.as_str()),
            ("client_secret", state.config.google_client_secret.as_str()),
            ("code_verifier", verifier.as_str()),
        ])
        .send()
        .await
        .and_then(|response| response.error_for_status());
    let google_token: GoogleToken = match google_token {
        Ok(response) => match response.json().await {
            Ok(token) => token,
            Err(e) => {
                tracing::error!(error = %e, "réponse du endpoint token illisible");
                return problem(StatusCode::BAD_GATEWAY, "Réponse de Google invalide");
            }
        },
        Err(e) => {
            tracing::error!(error = %e, "échange du code refusé");
            return problem(StatusCode::BAD_GATEWAY, "Échange avec Google impossible");
        }
    };

    let info = state
        .http
        .get(&state.config.google_userinfo_url)
        .bearer_auth(&google_token.access_token)
        .send()
        .await
        .and_then(|response| response.error_for_status());
    let info: UserInfo = match info {
        Ok(response) => match response.json().await {
            Ok(info) => info,
            Err(e) => {
                tracing::error!(error = %e, "réponse userinfo illisible");
                return problem(StatusCode::BAD_GATEWAY, "Réponse de Google invalide");
            }
        },
        Err(e) => {
            tracing::error!(error = %e, "lecture du profil impossible");
            return problem(StatusCode::BAD_GATEWAY, "Lecture du profil Google impossible");
        }
    };
    if info.email_verified != Some(true) {
        return problem(StatusCode::FORBIDDEN, "Adresse e-mail non vérifiée par Google");
    }

    let email = info.email.to_lowercase();
    let admin = state.config.admin_emails.contains(&email);
    let (user_id, role) =
        match users::find_or_create(&state.pool, &info.sub, &email, info.name.as_deref(), admin)
            .await
        {
            Ok(user) => user,
            Err(e) => {
                tracing::error!(error = %e, "erreur de base de données");
                return problem(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne");
            }
        };

    let jwt = match token::issue(&state.config, &state.key, &user_id.to_string(), &role) {
        Ok(jwt) => jwt,
        Err(e) => {
            tracing::error!(error = %e, "signature du jeton impossible");
            return problem(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne");
        }
    };
    tracing::info!(user_id = %user_id, role = %role, "jeton émis");
    let headers = [
        (header::SET_COOKIE, state_cookie(&state, "", 0)),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    (headers, Json(Token { token: jwt })).into_response()
}
