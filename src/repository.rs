use crate::models::{Task, TaskChanges, TaskEvent};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use uuid::Uuid;

const HISTORY_SIZE: usize = 1000;

#[derive(Clone)]
pub struct Repository {
    pool: PgPool,
    events: broadcast::Sender<Option<TaskEvent>>,
    history: Arc<Mutex<VecDeque<TaskEvent>>>,
    next_event_id: Arc<AtomicU64>,
}

impl Repository {
    pub async fn connect(url: &str, max_connections: u32) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(url)
            .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS task_items (
                id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
                title TEXT NOT NULL,
                done BOOLEAN NOT NULL DEFAULT FALSE,
                owner TEXT NOT NULL,
                created_at TIMESTAMPTZ NOT NULL DEFAULT now()
            )",
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS task_items_owner_created
             ON task_items (owner, created_at, id)",
        )
        .execute(&pool)
        .await?;
        Ok(Repository {
            pool,
            events: broadcast::channel(256).0,
            history: Arc::new(Mutex::new(VecDeque::new())),
            next_event_id: Arc::new(AtomicU64::new(1)),
        })
    }

    pub async fn ping(&self) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    pub fn publish(&self, kind: &'static str, task: Task) {
        let mut history = self.history.lock().unwrap();
        let event = TaskEvent {
            id: self.next_event_id.fetch_add(1, Ordering::SeqCst),
            kind,
            task,
        };
        if history.len() >= HISTORY_SIZE {
            history.pop_front();
        }
        history.push_back(event.clone());
        self.events.send(Some(event)).ok();
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Option<TaskEvent>> {
        self.events.subscribe()
    }

    pub fn backlog_after(&self, last_id: u64) -> Vec<TaskEvent> {
        self.history
            .lock()
            .unwrap()
            .iter()
            .filter(|event| event.id > last_id)
            .cloned()
            .collect()
    }

    pub fn close(&self) {
        self.events.send(None).ok();
    }

    pub async fn insert(&self, owner: &str, title: String) -> Result<Task, sqlx::Error> {
        sqlx::query_as("INSERT INTO task_items (title, owner) VALUES ($1, $2) RETURNING id, title, done, owner, created_at")
        .bind(title)
        .bind(owner)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn list_after(
        &self,
        owner: &str,
        after: Option<(DateTime<Utc>, Uuid)>,
        count: i64,
    ) -> Result<Vec<Task>, sqlx::Error> {
        sqlx::query_as("SELECT id, title, done, owner, created_at FROM task_items
             WHERE owner = $1
               AND ($2::timestamptz IS NULL OR (created_at, id) > ($2::timestamptz, $3::uuid))
             ORDER BY created_at, id
             LIMIT $4")
        .bind(owner)
        .bind(after.map(|cursor| cursor.0))
        .bind(after.map(|cursor| cursor.1))
        .bind(count)
        .fetch_all(&self.pool)
        .await
    }

    pub async fn find(&self, id: Uuid) -> Result<Option<Task>, sqlx::Error> {
        sqlx::query_as("SELECT id, title, done, owner, created_at FROM task_items WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
    }

    pub async fn update(
        &self,
        id: Uuid,
        owner: Option<&str>,
        changes: TaskChanges,
    ) -> Result<Option<Task>, sqlx::Error> {
        sqlx::query_as("UPDATE task_items
             SET title = COALESCE($3, title), done = COALESCE($4, done)
             WHERE id = $1 AND ($2::text IS NULL OR owner = $2)
             RETURNING id, title, done, owner, created_at")
        .bind(id)
        .bind(owner)
        .bind(changes.title)
        .bind(changes.done)
        .fetch_optional(&self.pool)
        .await
    }

    pub async fn delete(&self, id: Uuid, owner: Option<&str>) -> Result<Option<Task>, sqlx::Error> {
        sqlx::query_as("DELETE FROM task_items
             WHERE id = $1 AND ($2::text IS NULL OR owner = $2)
             RETURNING id, title, done, owner, created_at")
        .bind(id)
        .bind(owner)
        .fetch_optional(&self.pool)
        .await
    }
}
