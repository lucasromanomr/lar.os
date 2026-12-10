//! SQLite adapter for the tunnel token (`cloudflare_tunnel`, one row).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloudflare::{TunnelStore, TunnelToken};
use sqlx::SqlitePool;

/// The token in `cloudflare_tunnel`. Like every secret, it never leaves the server.
#[derive(Debug, Clone)]
pub struct SqliteTunnelStore {
    pool: SqlitePool,
}

impl SqliteTunnelStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl TunnelStore for SqliteTunnelStore {
    async fn load(&self) -> Result<Option<TunnelToken>, DomainError> {
        let raw: Option<String> = sqlx::query_scalar("SELECT token FROM cloudflare_tunnel WHERE id = 1")
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        raw.map(|t| TunnelToken::parse(&t)).transpose()
    }

    async fn save(&self, token: &TunnelToken) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO cloudflare_tunnel (id, token) VALUES (1, ?)
             ON CONFLICT (id) DO UPDATE SET token = excluded.token, updated_at = unixepoch()",
        )
        .bind(token.expose())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM cloudflare_tunnel")
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const TOKEN: &str =
        "eyJhIjoiYWNjIiwidCI6IjZmZjQyYWUyLTc2NWQtNGFkZi04MTEyLTMxYzU1YzE1NTFlZiIsInMiOiJjMlZqIn0=";

    #[tokio::test]
    async fn round_trip() {
        let store = SqliteTunnelStore::new(db::memory().await.unwrap());
        assert!(store.load().await.unwrap().is_none());
        let token = TunnelToken::parse(TOKEN).unwrap();
        store.save(&token).await.unwrap();
        store.save(&token).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(token));
        store.clear().await.unwrap();
        assert!(store.load().await.unwrap().is_none());
    }
}
