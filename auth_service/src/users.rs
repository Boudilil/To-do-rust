use sqlx::PgPool;
use uuid::Uuid;

pub async fn create_table(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            google_sub TEXT NOT NULL UNIQUE,
            email TEXT NOT NULL,
            name TEXT,
            role TEXT NOT NULL DEFAULT 'user',
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )",
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn find_or_create(
    pool: &PgPool,
    google_sub: &str,
    email: &str,
    name: Option<&str>,
    admin: bool,
) -> Result<(Uuid, String), sqlx::Error> {
    sqlx::query_as(
        "INSERT INTO users (google_sub, email, name, role)
         VALUES ($1, $2, $3, CASE WHEN $4::boolean THEN 'admin' ELSE 'user' END)
         ON CONFLICT (google_sub) DO UPDATE
         SET email = EXCLUDED.email,
             name = EXCLUDED.name,
             role = CASE WHEN $4::boolean THEN 'admin' ELSE users.role END
         RETURNING id, role",
    )
    .bind(google_sub)
    .bind(email)
    .bind(name)
    .bind(admin)
    .fetch_one(pool)
    .await
}
