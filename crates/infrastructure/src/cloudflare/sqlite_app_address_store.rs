//! SQLite persistence for the wildcard's scope and resource ownership.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloudflare::{AppAddressScope, AppAddressSettings, AppAddressStore};
use lar_domain::gateway::Hostname;
use sqlx::SqlitePool;

/// Stores the setting independently of the tunnel token so replacing or
/// clearing the token does not discard wildcard ownership information.
#[derive(Debug, Clone)]
pub struct SqliteAppAddressStore {
    pool: SqlitePool,
}

impl SqliteAppAddressStore {
    /// Creates the adapter using the already migrated LarOS database.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct SettingsRow {
    laros_name: String,
    zone: String,
    zone_id: String,
    tunnel_id: String,
    origin: String,
    dns_record_id: Option<String>,
    created_ingress: bool,
    auto_new_apps: bool,
}

impl SettingsRow {
    fn into_settings(self) -> Result<AppAddressSettings, DomainError> {
        let scope = Hostname::parse(&self.laros_name)
            .and_then(|name| AppAddressScope::new(name, Hostname::parse(&self.zone)?))
            .map_err(|error| DomainError::external("stored app address scope", error))?;
        Ok(AppAddressSettings {
            scope,
            zone_id: self.zone_id,
            tunnel_id: self.tunnel_id,
            origin: self.origin,
            dns_record_id: self.dns_record_id,
            created_ingress: self.created_ingress,
            auto_new_apps: self.auto_new_apps,
        })
    }
}

/// Reads rows on the caller's SQLite snapshot.
pub(crate) async fn load_on(
    conn: &mut sqlx::SqliteConnection,
) -> Result<Option<AppAddressSettings>, DomainError> {
    sqlx::query_as::<_, SettingsRow>(
        "SELECT laros_name, zone, zone_id, tunnel_id, origin, dns_record_id, created_ingress, auto_new_apps
             FROM cloudflare_app_addresses WHERE id = 1",
    )
    .fetch_optional(conn)
    .await
    .map_err(db)?
    .map(SettingsRow::into_settings)
    .transpose()
}

#[async_trait]
impl AppAddressStore for SqliteAppAddressStore {
    async fn load(&self) -> Result<Option<AppAddressSettings>, DomainError> {
        load_on(&mut *self.pool.acquire().await.map_err(db)?).await
    }

    async fn save(&self, settings: &AppAddressSettings) -> Result<(), DomainError> {
        save_on(&mut *self.pool.acquire().await.map_err(db)?, settings).await
    }

    async fn activate(&self, settings: &AppAddressSettings) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        save_on(&mut tx, settings).await?;
        if !settings.auto_new_apps {
            sqlx::query(
                "INSERT INTO cloudflare_app_address_names (app_id, label, enabled)
                 SELECT id, NULL, 0 FROM apps_installed WHERE true
                 ON CONFLICT(app_id) DO UPDATE SET enabled = 0
                 WHERE cloudflare_app_address_names.enabled = 1",
            )
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        tx.commit().await.map_err(db)
    }

    async fn set_auto_new_apps(&self, enabled: bool) -> Result<(), DomainError> {
        let result = sqlx::query("UPDATE cloudflare_app_addresses SET auto_new_apps = ? WHERE id = 1")
            .bind(enabled)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if result.rows_affected() == 0 {
            return Err(DomainError::conflict(
                "app_address_feature_off",
                "turn on app addresses first",
            ));
        }
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM cloudflare_app_addresses WHERE id = 1")
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }
}

async fn save_on(
    conn: &mut sqlx::SqliteConnection,
    settings: &AppAddressSettings,
) -> Result<(), DomainError> {
    sqlx::query(
        "INSERT INTO cloudflare_app_addresses
            (id, laros_name, zone, zone_id, tunnel_id, origin, dns_record_id, created_ingress, auto_new_apps)
         VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET
            laros_name = excluded.laros_name, zone = excluded.zone, zone_id = excluded.zone_id,
            tunnel_id = excluded.tunnel_id, origin = excluded.origin,
            dns_record_id = excluded.dns_record_id, created_ingress = excluded.created_ingress,
            auto_new_apps = excluded.auto_new_apps",
    )
    .bind(settings.scope.laros_name().as_str())
    .bind(settings.scope.zone().as_str())
    .bind(&settings.zone_id)
    .bind(&settings.tunnel_id)
    .bind(&settings.origin)
    .bind(&settings.dns_record_id)
    .bind(settings.created_ingress)
    .bind(settings.auto_new_apps)
    .execute(conn)
    .await
    .map_err(db)?;
    Ok(())
}

fn db(error: sqlx::Error) -> DomainError {
    DomainError::external("database", error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn persists_and_clears_the_scope_and_ownership_as_one_setting() {
        let store = SqliteAppAddressStore::new(crate::db::memory().await.unwrap());
        assert_eq!(store.load().await.unwrap(), None);
        let mut settings = AppAddressSettings {
            scope: AppAddressScope::new(
                Hostname::parse("home.example.com").unwrap(),
                Hostname::parse("example.com").unwrap(),
            )
            .unwrap(),
            zone_id: "zone".into(),
            tunnel_id: "tunnel".into(),
            origin: "http://127.0.0.1:3000".into(),
            dns_record_id: Some("record".into()),
            created_ingress: true,
            auto_new_apps: true,
        };
        store.save(&settings).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(settings.clone()));
        settings.dns_record_id = None;
        settings.created_ingress = false;
        store.save(&settings).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(settings));
        store.clear().await.unwrap();
        store.clear().await.unwrap();
        assert_eq!(store.load().await.unwrap(), None);
    }
}
