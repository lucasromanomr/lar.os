//! SQLite snapshot and atomic edits for per-app Cloudflare names.

use std::collections::BTreeSet;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::cloudflare::{
    AppAddressChange, AppAddressNames, AppAddressPreference, AppAddressSettings, AppAddressSnapshot,
    TunnelToken, address_taken,
};
use sqlx::{SqliteConnection, SqlitePool};

const REVISION_SQL: &str = "SELECT revision FROM cloudflare_app_address_revision WHERE id = 1";

/// Uses the same database as installed apps, routes, publications and gate sessions.
#[derive(Debug, Clone)]
pub struct SqliteAppAddressNames(SqlitePool);

impl SqliteAppAddressNames {
    /// Opens the naming adapter on the migrated LarOS database.
    pub fn new(pool: SqlitePool) -> Self {
        Self(pool)
    }
}

async fn read(conn: &mut SqliteConnection) -> Result<AppAddressSnapshot, DomainError> {
    let revision = sqlx::query_scalar(REVISION_SQL)
        .fetch_one(&mut *conn)
        .await
        .map_err(db)?;
    let settings = super::sqlite_app_address_store::load_on(conn).await?;
    let apps = crate::apps::sqlite_app_repository::list_on(conn).await?;
    let routes = crate::gateway::sqlite_route_repository::list_on(conn).await?;
    let publications = super::sqlite_publication_store::list_on(conn).await?;
    let rows = sqlx::query_as::<_, (String, Option<String>, bool)>(
        "SELECT app_id, label, enabled FROM cloudflare_app_address_names",
    )
    .fetch_all(conn)
    .await
    .map_err(db)?;
    let names = rows
        .into_iter()
        .map(|(id, label, enabled)| Ok((AppId::parse(&id)?, AppAddressPreference { label, enabled })))
        .collect::<Result<_, DomainError>>()?;
    Ok(AppAddressSnapshot {
        revision,
        settings,
        apps,
        routes,
        publications,
        names,
    })
}

#[async_trait]
impl AppAddressNames for SqliteAppAddressNames {
    async fn revision(&self) -> Result<i64, DomainError> {
        sqlx::query_scalar(REVISION_SQL)
            .fetch_one(&self.0)
            .await
            .map_err(db)
    }

    async fn snapshot(&self) -> Result<AppAddressSnapshot, DomainError> {
        let mut tx = self.0.begin().await.map_err(db)?;
        let snapshot = read(&mut tx).await?;
        tx.commit().await.map_err(db)?;
        Ok(snapshot)
    }

    async fn change(
        &self,
        app: &AppId,
        change: &AppAddressChange,
        expected: Option<&AppAddressSettings>,
        laros_port: u16,
    ) -> Result<(), DomainError> {
        // Acquire the SQLite write lock before reading: all directory inputs share this database.
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
        let mut local = read(&mut tx).await?;
        local.validate(app, change, laros_port)?;
        if let Some(checked) = expected {
            check_scope(&mut tx, local.settings.as_ref(), checked).await?;
        }
        let previous = local.names.get(app).cloned().unwrap_or_default();
        let next = change.apply(&previous);
        if next != previous {
            let before = local.directory(laros_port)?;
            local.names.insert(app.clone(), next.clone());
            let after = local.directory(laros_port)?;
            persist(&mut tx, app, &next).await?;
            let affected: BTreeSet<_> = before
                .hosts
                .keys()
                .chain(after.hosts.keys())
                .filter(|host| before.hosts.get(*host) != after.hosts.get(*host))
                .collect();
            for host in affected {
                sqlx::query("DELETE FROM gateway_gate_sessions WHERE hostname = ?")
                    .bind(host.as_str())
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
            }
        }
        tx.commit().await.map_err(db)
    }
}

async fn check_scope(
    conn: &mut SqliteConnection,
    current: Option<&AppAddressSettings>,
    checked: &AppAddressSettings,
) -> Result<(), DomainError> {
    let changed = || {
        DomainError::conflict(
            "app_address_scope_changed",
            "the app addresses changed, try again",
        )
    };
    if current != Some(checked) {
        return Err(changed());
    }
    let token = sqlx::query_scalar::<_, String>("SELECT token FROM cloudflare_tunnel WHERE id = 1")
        .fetch_optional(conn)
        .await
        .map_err(db)?;
    if token
        .as_deref()
        .and_then(|raw| TunnelToken::parse(raw).ok())
        .as_ref()
        .map(TunnelToken::tunnel_id)
        != Some(checked.tunnel_id.as_str())
    {
        return Err(changed());
    }
    Ok(())
}

async fn persist(
    conn: &mut SqliteConnection,
    app: &AppId,
    next: &AppAddressPreference,
) -> Result<(), DomainError> {
    if *next == AppAddressPreference::default() {
        sqlx::query("DELETE FROM cloudflare_app_address_names WHERE app_id = ?")
            .bind(app.as_str())
            .execute(conn)
            .await
            .map_err(db)?;
    } else {
        sqlx::query(
            "INSERT INTO cloudflare_app_address_names (app_id, label, enabled) VALUES (?, ?, ?)
             ON CONFLICT(app_id) DO UPDATE SET label = excluded.label, enabled = excluded.enabled",
        )
        .bind(app.as_str())
        .bind(next.label.as_deref())
        .bind(next.enabled)
        .execute(conn)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(error) if error.is_unique_violation() => address_taken(),
            _ => db(e),
        })?;
    }
    Ok(())
}

fn db(error: sqlx::Error) -> DomainError {
    DomainError::external("database", error)
}

#[cfg(test)]
mod tests;
