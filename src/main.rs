// Point de départ : on assemble les morceaux et on lance le serveur
mod errors;
mod models;
mod repository;
mod routes;
mod service;

#[tokio::main]
async fn main() {
    // L'adresse de la base vient d'une variable d'environnement
    let url = std::env::var("DATABASE_URL").expect("Il manque la variable DATABASE_URL");
    let repository = repository::Repository::connect(&url)
        .await
        .expect("Impossible de se connecter à la base");
    let app = routes::create_router(repository);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await.unwrap();
    println!("Serveur lancé sur http://localhost:8080/tasks");
    axum::serve(listener, app).await.unwrap();
}
