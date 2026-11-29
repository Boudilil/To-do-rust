use crate::models::{Task, TaskChanges};
use sqlx::{Connection, PgConnection};
use std::sync::Arc;
use tokio::sync::Mutex;

// Une seule connexion à la base, partagée entre les requêtes (une à la fois)
#[derive(Clone)]
pub struct Repository {
    connection: Arc<Mutex<PgConnection>>,
}

impl Repository {
    // Se connecte, et crée la table si elle n'existe pas encore
    pub async fn connect(url: &str) -> Result<Self, sqlx::Error> {
        let mut connection = PgConnection::connect(url).await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS tasks (
                id BIGSERIAL PRIMARY KEY,
                title TEXT NOT NULL,
                done BOOLEAN NOT NULL DEFAULT FALSE
            )",
        )
        .execute(&mut connection)
        .await?;

        Ok(Repository {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    pub async fn insert(&self, title: String) -> Result<Task, sqlx::Error> {
        let mut connection = self.connection.lock().await;
        sqlx::query_as("INSERT INTO tasks (title) VALUES ($1) RETURNING id, title, done")
            .bind(title)
            .fetch_one(&mut *connection)
            .await
    }

    // Au plus "count" tâches dont l'id vient après "after"
    pub async fn list_after(&self, after: i64, count: i64) -> Result<Vec<Task>, sqlx::Error> {
        let mut connection = self.connection.lock().await;
        sqlx::query_as("SELECT id, title, done FROM tasks WHERE id > $1 ORDER BY id LIMIT $2")
            .bind(after)
            .bind(count)
            .fetch_all(&mut *connection)
            .await
    }

    pub async fn find(&self, id: i64) -> Result<Option<Task>, sqlx::Error> {
        let mut connection = self.connection.lock().await;
        sqlx::query_as("SELECT id, title, done FROM tasks WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *connection)
            .await
    }

    // COALESCE : garde l'ancienne valeur si le champ n'a pas été envoyé
    pub async fn update(&self, id: i64, changes: TaskChanges) -> Result<Option<Task>, sqlx::Error> {
        let mut connection = self.connection.lock().await;
        sqlx::query_as(
            "UPDATE tasks SET title = COALESCE($2, title), done = COALESCE($3, done)
             WHERE id = $1 RETURNING id, title, done",
        )
        .bind(id)
        .bind(changes.title)
        .bind(changes.done)
        .fetch_optional(&mut *connection)
        .await
    }

    // Renvoie false si la tâche n'existait pas
    pub async fn delete(&self, id: i64) -> Result<bool, sqlx::Error> {
        let mut connection = self.connection.lock().await;
        let result = sqlx::query("DELETE FROM tasks WHERE id = $1")
            .bind(id)
            .execute(&mut *connection)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}
