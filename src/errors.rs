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

impl IntoResponse for TaskError {
    fn into_response(self) -> Response {
        match self {
            TaskError::NotFound => error(StatusCode::NOT_FOUND, "Cette tâche n'existe pas"),
            TaskError::Forbidden => {
                error(StatusCode::FORBIDDEN, "Cette tâche ne vous appartient pas")
            }
            TaskError::BadCursor => error(StatusCode::BAD_REQUEST, "Curseur invalide"),
            TaskError::EmptyTitle => error(StatusCode::UNPROCESSABLE_ENTITY, "Le titre est vide"),
            TaskError::Database(e) => {
                tracing::error!(error = %e, "erreur de base de données");
                error(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne")
            }
        }
    }
}
