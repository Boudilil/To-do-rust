use crate::service::TaskError;
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Serialize)]
struct Problem {
    r#type: &'static str,
    title: &'static str,
    status: u16,
    detail: String,
}

pub fn error(status: StatusCode, detail: impl Into<String>) -> Response {
    let problem = Problem {
        r#type: "about:blank",
        title: status.canonical_reason().unwrap_or("Error"),
        status: status.as_u16(),
        detail: detail.into(),
    };
    let headers = [(header::CONTENT_TYPE, "application/problem+json")];
    (status, headers, Json(problem)).into_response()
}

// Traduit une erreur de la logique en réponse HTTP
impl IntoResponse for TaskError {
    fn into_response(self) -> Response {
        match self {
            TaskError::NotFound => error(StatusCode::NOT_FOUND, "Cette tâche n'existe pas"),
            TaskError::EmptyTitle => error(StatusCode::UNPROCESSABLE_ENTITY, "Le titre est vide"),
            TaskError::Database(e) => {
                eprintln!("Erreur de base de données : {e}"); // le détail reste côté serveur
                error(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne")
            }
        }
    }
}
