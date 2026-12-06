use crate::auth::Claims;
use crate::models::{NewTask, Page, Task, TaskChanges, TaskPage, decode_cursor, encode_cursor};
use crate::repository::Repository;
use uuid::Uuid;

pub enum TaskError {
    NotFound,
    Forbidden,
    EmptyTitle,
    BadCursor,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for TaskError {
    fn from(e: sqlx::Error) -> Self {
        TaskError::Database(e)
    }
}

fn check_title(title: &str) -> Result<(), TaskError> {
    if title.trim().is_empty() {
        return Err(TaskError::EmptyTitle);
    }
    Ok(())
}

fn scope(user: &Claims) -> Option<&str> {
    if user.role == "admin" {
        None
    } else {
        Some(user.sub.as_str())
    }
}

async fn missing_or_forbidden(repository: &Repository, id: Uuid) -> TaskError {
    match repository.find(id).await {
        Ok(Some(_)) => TaskError::Forbidden,
        Ok(None) => TaskError::NotFound,
        Err(e) => TaskError::Database(e),
    }
}

pub async fn list(
    repository: &Repository,
    user: &Claims,
    page: Page,
) -> Result<TaskPage, TaskError> {
    let limit = page.limit.unwrap_or(20).clamp(1, 100);
    let after = match page.after.as_deref() {
        Some(cursor) => Some(decode_cursor(cursor).ok_or(TaskError::BadCursor)?),
        None => None,
    };
    let mut items = repository
        .list_after(&user.sub, after, limit as i64 + 1)
        .await?;
    let has_more = items.len() > limit;
    items.truncate(limit);
    let next = if has_more {
        items.last().map(encode_cursor)
    } else {
        None
    };
    Ok(TaskPage { items, next })
}

pub async fn create(
    repository: &Repository,
    user: &Claims,
    new: NewTask,
) -> Result<Task, TaskError> {
    check_title(&new.title)?;
    let task = repository.insert(&user.sub, new.title).await?;
    repository.publish("task.created", task.clone());
    Ok(task)
}

pub async fn read(repository: &Repository, user: &Claims, id: Uuid) -> Result<Task, TaskError> {
    let task = repository.find(id).await?.ok_or(TaskError::NotFound)?;
    if scope(user).is_some_and(|owner| owner != task.owner) {
        return Err(TaskError::Forbidden);
    }
    Ok(task)
}

pub async fn update(
    repository: &Repository,
    user: &Claims,
    id: Uuid,
    changes: TaskChanges,
) -> Result<Task, TaskError> {
    if let Some(title) = &changes.title {
        check_title(title)?;
    }
    match repository.update(id, scope(user), changes).await? {
        Some(task) => {
            repository.publish("task.updated", task.clone());
            Ok(task)
        }
        None => Err(missing_or_forbidden(repository, id).await),
    }
}

pub async fn delete(repository: &Repository, user: &Claims, id: Uuid) -> Result<(), TaskError> {
    match repository.delete(id, scope(user)).await? {
        Some(task) => {
            repository.publish("task.deleted", task);
            Ok(())
        }
        None => Err(missing_or_forbidden(repository, id).await),
    }
}
