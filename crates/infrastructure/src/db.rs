use std::path::Path;
use std::str::FromStr;

use lar_domain::DomainError;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

/// Opens (or creates) the SQLite database and applies pending migrations.
///
/// Migrations live in `crates/infrastructure/migrations/`, named
/// `<UTC timestamp>_<feature>_<what>.sql` so parallel branches never collide.
pub async fn open(path: &Path) -> Result<SqlitePool, DomainError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        // A deleted token or password hash is overwritten, not left in a free page.
        .pragma("secure_delete", "ON")
        .foreign_keys(true);
    connect(options, 5).await
}

/// A private in-memory database with all migrations, for adapter tests.
pub async fn memory() -> Result<SqlitePool, DomainError> {
    let options = SqliteConnectOptions::from_str("sqlite::memory:")
        .map_err(|e| DomainError::external("database", e))?
        .foreign_keys(true);
    // One connection: each in-memory connection would otherwise be its own empty database.
    connect(options, 1).await
}

async fn connect(options: SqliteConnectOptions, max: u32) -> Result<SqlitePool, DomainError> {
    let pool = SqlitePoolOptions::new()
        .max_connections(max)
        .connect_with(options)
        .await
        .map_err(|e| DomainError::external("database", e))?;
    let mut migrator = sqlx::migrate!("./migrations");
    // An update that fails its health check rolls back to the previous binary, which does
    // not know the migrations the new one applied. Migrations only add, so the old binary
    // keeps working with them instead of refusing to start.
    migrator.set_ignore_missing(true);
    migrator
        .run(&pool)
        .await
        .map_err(|e| DomainError::external("database migration", e))?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn memory_database_opens_and_migrates() {
        let pool = super::memory().await.unwrap();
        let one: i64 = sqlx::query_scalar("SELECT 1").fetch_one(&pool).await.unwrap();
        assert_eq!(one, 1);
    }
}
