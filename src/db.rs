use sqlx::SqlitePool;

pub async fn create_pool() -> Result<SqlitePool, sqlx::Error> {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://kontena.db".to_string());
    SqlitePool::connect(&url).await
}
