use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Task {
    pub id: Uuid,
    pub title: String,
    pub done: bool,
    #[serde(skip_serializing)]
    pub owner: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct TaskEvent {
    pub id: u64,
    pub kind: &'static str,
    pub task: Task,
}

#[derive(Deserialize)]
pub struct NewTask {
    pub title: String,
}

#[derive(Deserialize)]
pub struct TaskChanges {
    pub title: Option<String>,
    pub done: Option<bool>,
}

#[derive(Deserialize)]
pub struct Page {
    pub limit: Option<usize>,
    pub after: Option<String>,
}

#[derive(Serialize)]
pub struct TaskPage {
    pub items: Vec<Task>,
    pub next: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct CursorData {
    c: DateTime<Utc>,
    i: Uuid,
}

pub fn encode_cursor(task: &Task) -> String {
    let data = CursorData {
        c: task.created_at,
        i: task.id,
    };
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(&data).unwrap())
}

pub fn decode_cursor(cursor: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let bytes = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    let data: CursorData = serde_json::from_slice(&bytes).ok()?;
    Some((data.c, data.i))
}
