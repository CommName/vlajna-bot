use anyhow::Result;
use sqlx::migrate;

pub mod agent_repository;
pub mod credentials_repository;
pub mod user_repository;

pub async fn establish_connection() -> Result<sqlx::Pool<sqlx::Postgres>> {
    let database = std::env::var("DATABASE_HOST").expect("DATABASE_URL must be set");
    let username = std::env::var("DATABASE_USER").expect("DATABASE_USER must be set");
    let password = std::env::var("DATABASE_PASSWORD").expect("DATABASE_PASSWORD must be set");
    let db_name = std::env::var("DATABASE_NAME").expect("DATABASE_NAME must be set");

    let database_url = format!("postgres://{username}:{password}@{database}/{db_name}");

    tracing::info!(host = %database, database = %db_name, "connecting to database");
    Ok(sqlx::PgPool::connect(&database_url).await?)
}

pub async fn run_migrations(pg_pool: &sqlx::Pool<sqlx::Postgres>) {
    migrate!("./migrations")
        .run(pg_pool)
        .await
        .expect("Failed to run database migrations");
}
