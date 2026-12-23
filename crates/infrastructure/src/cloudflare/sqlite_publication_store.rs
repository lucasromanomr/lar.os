//! SQLite adapter for tunnel publications (`cloudflare_publications`).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloudflare::{NewPublication, Publication, PublicationStore};
use lar_domain::gateway::Hostname;
use sqlx::SqlitePool;

/// Publications in `cloudflare_publications`, oldest first.
#[derive(Debug, Clone)]
pub struct SqlitePublicationStore {
    pool: SqlitePool,
}

impl SqlitePublicationStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    hostname: String,
    zone_id: String,
    dns_record_id: Option<String>,
    route_id: Option<i64>,
    created_route: bool,
}

impl TryFrom<Row> for Publication {
    type Error = DomainError;

    fn try_from(row: Row) -> Result<Self, DomainError> {
        Ok(Publication {
            id: row.id,
            hostname: Hostname::parse(&row.hostname)?,
            zone_id: row.zone_id,
            dns_record_id: row.dns_record_id,
            route_id: row.route_id,
            created_route: row.created_route,
        })
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

/// Reads rows on the caller's SQLite snapshot.
pub(crate) async fn list_on(conn: &mut sqlx::SqliteConnection) -> Result<Vec<Publication>, DomainError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, hostname, zone_id, dns_record_id, route_id, created_route
             FROM cloudflare_publications ORDER BY id",
    )
    .fetch_all(conn)
    .await
    .map_err(db)?;
    rows.into_iter().map(Publication::try_from).collect()
}

#[async_trait]
impl PublicationStore for SqlitePublicationStore {
    async fn list(&self) -> Result<Vec<Publication>, DomainError> {
        list_on(&mut *self.pool.acquire().await.map_err(db)?).await
    }

    async fn insert(&self, new: NewPublication) -> Result<Publication, DomainError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO cloudflare_publications (hostname, zone_id, dns_record_id, route_id, created_route)
             VALUES (?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(new.hostname.as_str())
        .bind(&new.zone_id)
        .bind(&new.dns_record_id)
        .bind(new.route_id)
        .bind(new.created_route)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(d) if d.is_unique_violation() => {
                DomainError::Conflict(format!("{} is already published", new.hostname))
            }
            _ => db(e),
        })?;
        Ok(Publication {
            id,
            hostname: new.hostname,
            zone_id: new.zone_id,
            dns_record_id: new.dns_record_id,
            route_id: new.route_id,
            created_route: new.created_route,
        })
    }

    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM cloudflare_publications WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("publication {id}")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::db;

    fn new(host: &str) -> NewPublication {
        NewPublication {
            hostname: Hostname::parse(host).unwrap(),
            zone_id: "z1".into(),
            dns_record_id: Some("r1".into()),
            route_id: Some(7),
            created_route: true,
        }
    }

    #[tokio::test]
    async fn round_trip() {
        let store = SqlitePublicationStore::new(db::memory().await.unwrap());
        let a = store.insert(new("a.example.com")).await.unwrap();
        let b = store.insert(new("b.example.com")).await.unwrap();
        assert_eq!(store.list().await.unwrap(), vec![a.clone(), b]);
        assert!(matches!(
            store.insert(new("a.example.com")).await,
            Err(DomainError::Conflict(_))
        ));
        store.delete(a.id).await.unwrap();
        assert!(matches!(store.delete(a.id).await, Err(DomainError::NotFound(_))));
        assert_eq!(store.list().await.unwrap().len(), 1);
    }
}
