// Les données échangées
use serde::{Deserialize, Serialize};

// Une tâche
#[derive(Serialize, sqlx::FromRow)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub done: bool,
}

// Ce que le client envoie pour créer une tâche
#[derive(Deserialize)]
pub struct NewTask {
    pub title: String,
}

// Ce que le client envoie pour modifier une tâche
#[derive(Deserialize)]
pub struct TaskChanges {
    pub title: Option<String>,
    pub done: Option<bool>,
}

// Les paramètres de pagination : /tasks?limit=2&after=4
#[derive(Deserialize)]
pub struct Page {
    pub limit: Option<usize>,
    pub after: Option<i64>, //l'id de la dernière tâche déjà reçue
}

// Une page de résultats
#[derive(Serialize)]
pub struct TaskPage {
    pub items: Vec<Task>,
    pub next: Option<i64>, //null s'il n'y a plus rien
}
