// Les routes : lire la requête HTTP, appeler la logique, construire la réponse
use crate::errors::error;
use crate::models::{NewTask, Page, Task, TaskChanges, TaskPage};
use crate::repository::Repository;
use crate::service;
use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};

pub fn create_router(repository: Repository) -> Router {
    Router::new()
        .route("/tasks", get(list_tasks).post(create_task))
        .route(
            "/tasks/{id}",
            get(read_task).patch(update_task).delete(delete_task),
        )
        .fallback(|| async { error(StatusCode::NOT_FOUND, "Adresse inconnue") })
        .method_not_allowed_fallback(|| async {
            error(StatusCode::METHOD_NOT_ALLOWED, "Méthode non autorisée")
        })
        .with_state(repository)
}

// Lit le JSON ou l'id reçu ; s'il est invalide, répond avec notre format d'erreur
fn read_json<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, Response> {
    body.map(|Json(value)| value)
        .map_err(|e| error(e.status(), e.body_text()))
}

fn read_id(id: Result<Path<i64>, PathRejection>) -> Result<i64, Response> {
    id.map(|Path(id)| id)
        .map_err(|e| error(e.status(), e.body_text()))
}

// GET /tasks
async fn list_tasks(
    State(repository): State<Repository>,
    page: Result<Query<Page>, QueryRejection>,
) -> Result<Json<TaskPage>, Response> {
    let Query(page) = page.map_err(|e| error(e.status(), e.body_text()))?;
    let tasks = service::list(&repository, page)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(Json(tasks))
}

// POST /tasks (201 Created + en-tête Location)
async fn create_task(
    State(repository): State<Repository>,
    body: Result<Json<NewTask>, JsonRejection>,
) -> Result<Response, Response> {
    let new = read_json(body)?;
    let task = service::create(&repository, new)
        .await
        .map_err(IntoResponse::into_response)?;
    let headers = [(header::LOCATION, format!("/tasks/{}", task.id))];
    Ok((StatusCode::CREATED, headers, Json(task)).into_response())
}

// GET /tasks/{id}
async fn read_task(
    State(repository): State<Repository>,
    id: Result<Path<i64>, PathRejection>,
) -> Result<Json<Task>, Response> {
    let id = read_id(id)?;
    let task = service::read(&repository, id)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(Json(task))
}

// PATCH /tasks/{id}
async fn update_task(
    State(repository): State<Repository>,
    id: Result<Path<i64>, PathRejection>,
    body: Result<Json<TaskChanges>, JsonRejection>,
) -> Result<Json<Task>, Response> {
    let id = read_id(id)?;
    let changes = read_json(body)?;
    let task =
        service::update(&repository, id, changes)
            .await
            .map_err(IntoResponse::into_response)?;
    Ok(Json(task))
}

// DELETE /tasks/{id} (204 No Content)
async fn delete_task(
    State(repository): State<Repository>,
    id: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, Response> {
    let id = read_id(id)?;
    service::delete(&repository, id)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(StatusCode::NO_CONTENT)
}
