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
             ON CONFLICT (id) DO UPDATE SET token = excluded.token, updated_at = unixepoch(),
                 created_tunnel_id = CASE WHEN created_tunnel_id = ? THEN created_tunnel_id END",
        )
        .bind(token.expose())
        .bind(token.tunnel_id())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn save_created(&self, token: &TunnelToken) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO cloudflare_tunnel (id, token, created_tunnel_id) VALUES (1, ?, ?)
             ON CONFLICT (id) DO UPDATE SET token = excluded.token, updated_at = unixepoch(),
                 created_tunnel_id = excluded.created_tunnel_id",
        )
        .bind(token.expose())
        .bind(token.tunnel_id())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn created_by_laros(&self) -> Result<bool, DomainError> {
        let row: Option<(String, Option<String>)> =
            sqlx::query_as("SELECT token, created_tunnel_id FROM cloudflare_tunnel WHERE id = 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        match row {
            Some((raw, Some(id))) => Ok(TunnelToken::parse(&raw)?.tunnel_id() == id),
            _ => Ok(false),
        }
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
    use base64::Engine;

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
    #[tokio::test]
    async fn ownership_survives_same_tunnel_and_is_cleared_by_replacement() {
        let store = SqliteTunnelStore::new(db::memory().await.unwrap());
        assert!(!store.created_by_laros().await.unwrap());
        let original = TunnelToken::parse(TOKEN).unwrap();
        let encode = |id: &str| {
            TunnelToken::parse(
                &base64::engine::general_purpose::STANDARD
                    .encode(format!(r#"{{"a":"acc","t":"{id}","s":"test-rotation"}}"#)),
            )
            .unwrap()
        };
        let rotated = encode(original.tunnel_id());
        let other = encode("7ff42ae2-765d-4adf-8112-31c55c1551ef");
        store.save(&original).await.unwrap();
        assert!(!store.created_by_laros().await.unwrap());
        store.save_created(&original).await.unwrap();
        store.save(&rotated).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(rotated));
        assert!(store.created_by_laros().await.unwrap());

        store.save(&other).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(other));
        assert!(!store.created_by_laros().await.unwrap());
        store.save(&original).await.unwrap();
        assert!(!store.created_by_laros().await.unwrap());
        store.save_created(&original).await.unwrap();
        store.clear().await.unwrap();
        assert!(!store.created_by_laros().await.unwrap());
    }
}
