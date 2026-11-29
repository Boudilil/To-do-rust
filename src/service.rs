use crate::models::{NewTask, Page, Task, TaskChanges, TaskPage};
use crate::repository::Repository;

// Ce qui peut mal se passer
pub enum TaskError {
    NotFound,
    EmptyTitle,
    Database(sqlx::Error),
}

// Permet d'écrire "?" après un appel à la base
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

pub async fn list(repository: &Repository, page: Page) -> Result<TaskPage, TaskError> {
    let limit = page.limit.unwrap_or(20).clamp(1, 100);
    let after = page.after.unwrap_or(0);

    // on demande une tâche de plus pour savoir s'il y a une page suivante
    let mut items = repository.list_after(after, limit as i64 + 1).await?;
    let has_more = items.len() > limit;
    items.truncate(limit);
    let next = if has_more {
        items.last().map(|task| task.id)
    } else {
        None
    };

    Ok(TaskPage { items, next })
}

pub async fn create(repository: &Repository, new: NewTask) -> Result<Task, TaskError> {
    check_title(&new.title)?;
    Ok(repository.insert(new.title).await?)
}

pub async fn read(repository: &Repository, id: i64) -> Result<Task, TaskError> {
    repository.find(id).await?.ok_or(TaskError::NotFound)
}

pub async fn update(
    repository: &Repository,
    id: i64,
    changes: TaskChanges,
) -> Result<Task, TaskError> {
    if let Some(title) = &changes.title {
        check_title(title)?;
    }
    repository
        .update(id, changes)
        .await?
        .ok_or(TaskError::NotFound)
}

pub async fn delete(repository: &Repository, id: i64) -> Result<(), TaskError> {
    if repository.delete(id).await? {
        Ok(())
    } else {
        Err(TaskError::NotFound)
    }
}
