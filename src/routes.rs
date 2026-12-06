use crate::auth::{self, Claims};
use crate::errors::error;
use crate::models::{NewTask, Page, Task, TaskChanges, TaskPage};
use crate::observability;
use crate::repository::Repository;
use crate::service;
use axum::{
    Json, Router,
    extract::{
        Extension, Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{HeaderMap, StatusCode, header},
    middleware,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::get,
};
use std::convert::Infallible;
use tokio_stream::{
    Stream, StreamExt,
    wrappers::{BroadcastStream, errors::BroadcastStreamRecvError},
};
use uuid::Uuid;

pub fn create_router(repository: Repository) -> Router {
    Router::new()
        .route("/tasks", get(list_tasks).post(create_task))
        .route(
            "/tasks/{id}",
            get(read_task).patch(update_task).delete(delete_task),
        )
        .route("/events", get(events))
        .layer(middleware::from_fn(auth::require_token))
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(observability::metrics))
        .fallback(|| async { error(StatusCode::NOT_FOUND, "Adresse inconnue") })
        .method_not_allowed_fallback(|| async {
            error(StatusCode::METHOD_NOT_ALLOWED, "Méthode non autorisée")
        })
        .with_state(repository)
        .layer(middleware::from_fn(observability::observe))
}

fn read_json<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, Response> {
    body.map(|Json(value)| value)
        .map_err(|e| error(e.status(), e.body_text()))
}

fn read_id(id: Result<Path<Uuid>, PathRejection>) -> Result<Uuid, Response> {
    id.map(|Path(id)| id)
        .map_err(|e| error(e.status(), e.body_text()))
}

async fn health() -> StatusCode {
    StatusCode::OK
}

async fn ready(State(repository): State<Repository>) -> Response {
    match repository.ping().await {
        Ok(()) => StatusCode::OK.into_response(),
        Err(e) => {
            tracing::error!(error = %e, "base injoignable");
            error(StatusCode::SERVICE_UNAVAILABLE, "Base de données injoignable")
        }
    }
}

async fn list_tasks(
    State(repository): State<Repository>,
    Extension(user): Extension<Claims>,
    page: Result<Query<Page>, QueryRejection>,
) -> Result<Json<TaskPage>, Response> {
    let Query(page) = page.map_err(|e| error(e.status(), e.body_text()))?;
    let tasks = service::list(&repository, &user, page)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(Json(tasks))
}

async fn create_task(
    State(repository): State<Repository>,
    Extension(user): Extension<Claims>,
    body: Result<Json<NewTask>, JsonRejection>,
) -> Result<Response, Response> {
    let new = read_json(body)?;
    let task = service::create(&repository, &user, new)
        .await
        .map_err(IntoResponse::into_response)?;
    let headers = [(header::LOCATION, format!("/tasks/{}", task.id))];
    Ok((StatusCode::CREATED, headers, Json(task)).into_response())
}

async fn read_task(
    State(repository): State<Repository>,
    Extension(user): Extension<Claims>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<Task>, Response> {
    let id = read_id(id)?;
    let task = service::read(&repository, &user, id)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(Json(task))
}

async fn update_task(
    State(repository): State<Repository>,
    Extension(user): Extension<Claims>,
    id: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<TaskChanges>, JsonRejection>,
) -> Result<Json<Task>, Response> {
    let id = read_id(id)?;
    let changes = read_json(body)?;
    let task = service::update(&repository, &user, id, changes)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(Json(task))
}

async fn delete_task(
    State(repository): State<Repository>,
    Extension(user): Extension<Claims>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<StatusCode, Response> {
    let id = read_id(id)?;
    service::delete(&repository, &user, id)
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn events(
    State(repository): State<Repository>,
    Extension(user): Extension<Claims>,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let last_id = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    let receiver = repository.subscribe();
    let backlog = last_id
        .map(|id| repository.backlog_after(id))
        .unwrap_or_default();
    let replay = tokio_stream::iter(
        backlog
            .into_iter()
            .map(|event| Ok::<_, BroadcastStreamRecvError>(Some(event))),
    );
    let mut seen = last_id.unwrap_or(0);
    let stream = replay
        .chain(BroadcastStream::new(receiver))
        .take_while(|message| !matches!(message, Ok(None)))
        .filter_map(move |message| match message {
            Ok(Some(event)) => {
                if event.id <= seen {
                    return None;
                }
                seen = event.id;
                if event.task.owner != user.sub {
                    return None;
                }
                Some(Ok(Event::default()
                    .id(event.id.to_string())
                    .event(event.kind)
                    .json_data(&event.task)
                    .unwrap()))
            }
            Ok(None) => None,
            Err(_) => Some(Ok(Event::default().event("resync").data(""))),
        });
    Sse::new(stream).keep_alive(KeepAlive::default())
}
