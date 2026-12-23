use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::gateway::{Hostname, NewRoute, Route, RouteChange, RouteId, RouteRepository, Upstream};
use sqlx::SqlitePool;

type Table = Arc<HashMap<Hostname, Route>>;

/// Routes in `gateway_routes`, with the enabled ones copied into memory so the
/// per-request lookup never touches the database. Every write reloads the copy.
#[derive(Debug)]
pub struct SqliteRouteRepository {
    pool: SqlitePool,
    // Readers clone the `Arc` and drop the lock at once; writers swap in a new table.
    enabled: RwLock<Option<Table>>,
    // Reloads take turns, query to publish, so an older read can never be
    // published over a newer one (a gate just turned on staying off, say).
    reloading: tokio::sync::Mutex<()>,
}

impl SqliteRouteRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self {
            pool,
            enabled: RwLock::new(None),
            reloading: tokio::sync::Mutex::new(()),
        }
    }

    async fn table(&self) -> Result<Table, DomainError> {
        let cached = self
            .enabled
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match cached {
            Some(table) => Ok(table),
            None => self.reload().await,
        }
    }

    async fn reload(&self) -> Result<Table, DomainError> {
        let _turn = self.reloading.lock().await;
        let table: Table = Arc::new(
            self.list()
                .await?
                .into_iter()
                .filter(|r| r.enabled)
                .map(|r| (r.hostname.clone(), r))
                .collect(),
        );
        *self.enabled.write().unwrap_or_else(PoisonError::into_inner) = Some(table.clone());
        Ok(table)
    }

    async fn get(&self, id: RouteId) -> Result<Route, DomainError> {
        sqlx::query_as::<_, RouteRow>(sqlx::AssertSqlSafe(format!("{SELECT} WHERE id = ?")))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?
            .ok_or_else(not_found)?
            .into_route()
    }
}

const SELECT: &str = "SELECT id, hostname, target, gate, app_id, enabled FROM gateway_routes";

#[derive(sqlx::FromRow)]
struct RouteRow {
    id: i64,
    hostname: String,
    target: String,
    gate: bool,
    app_id: Option<String>,
    enabled: bool,
}

impl RouteRow {
    fn into_route(self) -> Result<Route, DomainError> {
        Ok(Route {
            id: self.id,
            hostname: Hostname::parse(&self.hostname)
                .map_err(|e| DomainError::external("stored route", e))?,
            target: Upstream::parse(&self.target).map_err(|e| DomainError::external("stored route", e))?,
            gate: self.gate,
            app_id: self.app_id,
            enabled: self.enabled,
        })
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn not_found() -> DomainError {
    DomainError::NotFound("route".into())
}

/// Reads rows on the caller's SQLite snapshot.
pub(crate) async fn list_on(conn: &mut sqlx::SqliteConnection) -> Result<Vec<Route>, DomainError> {
    sqlx::query_as::<_, RouteRow>(sqlx::AssertSqlSafe(format!("{SELECT} ORDER BY hostname")))
        .fetch_all(conn)
        .await
        .map_err(db)?
        .into_iter()
        .map(RouteRow::into_route)
        .collect()
}

#[async_trait]
impl RouteRepository for SqliteRouteRepository {
    async fn list(&self) -> Result<Vec<Route>, DomainError> {
        list_on(&mut *self.pool.acquire().await.map_err(db)?).await
    }

    async fn find_enabled(&self, hostname: &Hostname) -> Result<Option<Route>, DomainError> {
        Ok(self.table().await?.get(hostname).cloned())
    }

    async fn insert(&self, route: NewRoute) -> Result<Route, DomainError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO gateway_routes (hostname, target, gate, app_id) VALUES (?, ?, ?, ?)
             ON CONFLICT (hostname) DO NOTHING RETURNING id",
        )
        .bind(route.hostname.as_str())
        .bind(route.target.to_string())
        .bind(route.gate)
        .bind(&route.app_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .ok_or_else(|| DomainError::Conflict(format!("{} already has a route", route.hostname)))?;
        self.reload().await?;
        self.get(id).await
    }

    async fn update(&self, id: RouteId, change: RouteChange) -> Result<Route, DomainError> {
        let done = sqlx::query(
            "UPDATE gateway_routes SET
                target = COALESCE(?, target), gate = COALESCE(?, gate), enabled = COALESCE(?, enabled)
             WHERE id = ?",
        )
        .bind(change.target.map(|t| t.to_string()))
        .bind(change.gate)
        .bind(change.enabled)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found());
        }
        self.reload().await?;
        self.get(id).await
    }

    async fn delete(&self, id: RouteId) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM gateway_routes WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found());
        }
        self.reload().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::db;

    fn new(host: &str) -> NewRoute {
        NewRoute {
            hostname: Hostname::parse(host).unwrap(),
            target: Upstream::parse("http://127.0.0.1:8096").unwrap(),
            gate: true,
            app_id: Some("jellyfin".into()),
        }
    }

    async fn repo() -> SqliteRouteRepository {
        SqliteRouteRepository::new(db::memory().await.unwrap())
    }

    #[tokio::test]
    async fn insert_find_and_list() {
        let repo = repo().await;
        let host = Hostname::parse("tv.example.com").unwrap();
        // Warm the cache while empty: the insert must refresh it.
        assert!(repo.find_enabled(&host).await.unwrap().is_none());
        let route = repo.insert(new("tv.example.com")).await.unwrap();
        assert!(route.enabled && route.gate);
        assert_eq!(route.app_id.as_deref(), Some("jellyfin"));
        assert_eq!(repo.find_enabled(&host).await.unwrap(), Some(route.clone()));
        assert_eq!(repo.list().await.unwrap(), [route]);
    }

    #[tokio::test]
    async fn duplicate_host_is_a_conflict() {
        let repo = repo().await;
        repo.insert(new("tv.example.com")).await.unwrap();
        assert!(matches!(
            repo.insert(new("tv.example.com")).await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn update_keeps_unset_fields_and_disabling_hides_the_route() {
        let repo = repo().await;
        let id = repo.insert(new("tv.example.com")).await.unwrap().id;
        let target = Upstream::parse("http://192.168.0.9:9000").unwrap();
        let change = RouteChange {
            target: Some(target.clone()),
            enabled: Some(false),
            gate: None,
        };
        let route = repo.update(id, change).await.unwrap();
        assert_eq!(route.target, target);
        assert!(route.gate && !route.enabled);
        let host = Hostname::parse("tv.example.com").unwrap();
        assert!(repo.find_enabled(&host).await.unwrap().is_none());
        assert!(matches!(
            repo.update(99, RouteChange::default()).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn delete_removes_from_lookup() {
        let repo = repo().await;
        let id = repo.insert(new("tv.example.com")).await.unwrap().id;
        repo.delete(id).await.unwrap();
        let host = Hostname::parse("tv.example.com").unwrap();
        assert!(repo.find_enabled(&host).await.unwrap().is_none());
        assert!(matches!(repo.delete(id).await, Err(DomainError::NotFound(_))));
    }

    #[tokio::test]
    async fn a_deleted_id_is_never_handed_out_again() {
        let repo = repo().await;
        let first = repo.insert(new("tv.example.com")).await.unwrap().id;
        repo.delete(first).await.unwrap();
        let next = repo.insert(new("films.example.com")).await.unwrap().id;
        assert!(next > first, "{next} reused {first}");
    }
}
