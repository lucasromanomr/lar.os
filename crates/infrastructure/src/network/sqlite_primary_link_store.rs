use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::network::{InterfaceName, PrimaryLink, PrimaryLinkStore};
use sqlx::SqlitePool;

/// The primary-link choice in the single row of `network_settings`.
#[derive(Debug, Clone)]
pub struct SqlitePrimaryLinkStore {
    pool: SqlitePool,
}

impl SqlitePrimaryLinkStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl PrimaryLinkStore for SqlitePrimaryLinkStore {
    async fn load(&self) -> Result<PrimaryLink, DomainError> {
        let row: Option<Option<String>> =
            sqlx::query_scalar("SELECT primary_interface FROM network_settings WHERE id = 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        match row.flatten() {
            None => Ok(PrimaryLink::Automatic),
            Some(name) => InterfaceName::parse(&name)
                .map(PrimaryLink::Interface)
                .map_err(|e| DomainError::external("stored primary link", e)),
        }
    }

    async fn save(&self, link: &PrimaryLink) -> Result<(), DomainError> {
        let name = match link {
            PrimaryLink::Automatic => None,
            PrimaryLink::Interface(name) => Some(name.as_str()),
        };
        sqlx::query(
            "INSERT INTO network_settings (id, primary_interface) VALUES (1, ?)
             ON CONFLICT (id) DO UPDATE SET primary_interface = excluded.primary_interface",
        )
        .bind(name)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn defaults_to_automatic_and_round_trips() {
        let store = SqlitePrimaryLinkStore::new(crate::db::memory().await.unwrap());
        assert_eq!(store.load().await.unwrap(), PrimaryLink::Automatic);
        let wlan = PrimaryLink::Interface(InterfaceName::parse("wlan0").unwrap());
        store.save(&wlan).await.unwrap();
        assert_eq!(store.load().await.unwrap(), wlan);
        store.save(&PrimaryLink::Automatic).await.unwrap();
        assert_eq!(store.load().await.unwrap(), PrimaryLink::Automatic);
    }
}
