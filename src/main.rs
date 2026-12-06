mod auth;
mod config;
mod errors;
mod models;
mod observability;
mod repository;
mod routes;
mod service;

use tracing_subscriber::EnvFilter;

async fn shutdown_signal(repository: repository::Repository) {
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
    repository.close();
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let config = config::Config::from_env();
    auth::load_key(&config);
    let repository = repository::Repository::connect(&config.database_url, config.db_max_connections)
        .await
        .expect("Impossible de se connecter à la base");
    let app = routes::create_router(repository.clone());

    let listener = tokio::net::TcpListener::bind(&config.bind_addr)
        .await
        .expect("Impossible d'ouvrir le port");
    tracing::info!(addr = %config.bind_addr, "serveur lancé");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(repository))
        .await
        .unwrap();
    tracing::info!("serveur arrêté");
}
