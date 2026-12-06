mod config;
mod errors;
mod oauth;
mod token;
mod users;

use axum::{Router, http::StatusCode, routing::get};
use jsonwebtoken::EncodingKey;
use sqlx::postgres::PgPoolOptions;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing_subscriber::EnvFilter;

async fn health() -> StatusCode {
    StatusCode::OK
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("Impossible d'écouter SIGTERM")
            .recv()
            .await;
    };
    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
    tracing::info!("arrêt demandé");
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let config = config::Config::from_env();
    let path = &config.private_key_path;
    let pem = std::fs::read(path).unwrap_or_else(|_| panic!("Clé privée illisible : {path}"));
    let key = EncodingKey::from_rsa_pem(&pem).expect("Clé privée invalide");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .expect("Impossible de se connecter à la base");
    users::create_table(&pool)
        .await
        .expect("Impossible de créer la table users");
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("Client HTTP invalide");
    let bind_addr = config.bind_addr.clone();
    let state = Arc::new(oauth::AppState {
        config,
        key,
        pool,
        http,
        pending: Mutex::new(HashMap::new()),
    });

    let app = Router::new()
        .route("/login", get(oauth::login))
        .route("/callback", get(oauth::callback))
        .route("/health", get(health))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .expect("Impossible d'ouvrir le port");
    tracing::info!(addr = %bind_addr, "service d'authentification lancé");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap();
    tracing::info!("service d'authentification arrêté");
}
