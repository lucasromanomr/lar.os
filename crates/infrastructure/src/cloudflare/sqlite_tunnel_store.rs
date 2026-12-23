//! SQLite adapter for the tunnel token (`cloudflare_tunnel`, one row).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloudflare::{CloudflareDisplayName, SavedTunnel, TunnelStore, TunnelToken};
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
    async fn load_saved(&self) -> Result<Option<SavedTunnel>, DomainError> {
        let row: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT token, created_tunnel_id, account_name FROM cloudflare_tunnel WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.map(|(raw, created_id, account_name)| {
            let token = TunnelToken::parse(&raw)?;
            Ok(SavedTunnel {
                created_by_laros: created_id.as_deref() == Some(token.tunnel_id()),
                account_name: account_name.as_deref().and_then(CloudflareDisplayName::new),
                token,
            })
        })
        .transpose()
    }

    async fn save_connection(
        &self,
        token: &TunnelToken,
        account_name: Option<&CloudflareDisplayName>,
        created: bool,
    ) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO cloudflare_tunnel (id, token, created_tunnel_id, account_name) VALUES (1, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET token = excluded.token, updated_at = unixepoch(),
                 account_name = excluded.account_name,
                 created_tunnel_id = CASE
                     WHEN excluded.created_tunnel_id IS NOT NULL THEN excluded.created_tunnel_id
                     WHEN cloudflare_tunnel.created_tunnel_id = ? THEN cloudflare_tunnel.created_tunnel_id
                 END",
        )
        .bind(token.expose())
        .bind(created.then_some(token.tunnel_id()))
        .bind(account_name.map(CloudflareDisplayName::as_str))
        .bind(token.tunnel_id())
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
    async fn account_name_is_saved_replaced_and_cleared_with_the_token() {
        let pool = db::memory().await.unwrap();
        let store = SqliteTunnelStore::new(pool.clone());
        let token = TunnelToken::parse(TOKEN).unwrap();
        sqlx::query("INSERT INTO cloudflare_tunnel (id, token) VALUES (1, ?)")
            .bind(token.expose())
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.load_saved().await.unwrap().unwrap().account_name.is_none());

        let name = CloudflareDisplayName::new("Home account");
        store.save_connection(&token, name.as_ref(), true).await.unwrap();
        let created = store.load_saved().await.unwrap().unwrap();
        assert_eq!(created.token, token);
        assert_eq!(created.account_name, name);
        assert!(created.created_by_laros);

        let updated = CloudflareDisplayName::new("New account name");
        store
            .save_connection(&token, updated.as_ref(), false)
            .await
            .unwrap();
        assert_eq!(store.load_saved().await.unwrap().unwrap().account_name, updated);

        store.save(&token).await.unwrap();
        let manual = store.load_saved().await.unwrap().unwrap();
        assert!(manual.account_name.is_none());
        assert!(manual.created_by_laros);
        store.clear().await.unwrap();
        assert!(store.load_saved().await.unwrap().is_none());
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
