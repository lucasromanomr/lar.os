use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloud_drives::{
    CloudDrive, CloudDriveId, CloudDriveRepository, CloudDriveSpec, CloudProvider, OAuthClient,
};
use sqlx::SqlitePool;

/// Cloud drives in `cloud_drives_entries`. No token is stored here; the
/// user's OAuth client is, and leaves this adapter only inside the domain's
/// redacted [`OAuthClient`].
#[derive(Debug)]
pub struct SqliteCloudDriveRepository {
    pool: SqlitePool,
}

impl SqliteCloudDriveRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

const SELECT: &str = "SELECT id, name, provider, client_id, client_secret, read_only, auto_mount, mount_point \
                      FROM cloud_drives_entries";

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    provider: String,
    client_id: Option<String>,
    client_secret: Option<String>,
    read_only: bool,
    auto_mount: bool,
    mount_point: Option<String>,
}

impl Row {
    fn into_drive(self) -> Result<CloudDrive, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored cloud drive", e);
        let provider = CloudProvider::parse(&self.provider).map_err(stored)?;
        let client = OAuthClient::from_optional(self.client_id.as_deref(), self.client_secret.as_deref())
            .map_err(stored)?;
        Ok(CloudDrive {
            id: self.id,
            spec: CloudDriveSpec::parse(&self.name, provider, client, self.read_only, self.auto_mount)
                .map_err(stored)?,
            mount_point: self.mount_point.map(PathBuf::from),
        })
    }
}

fn db(e: sqlx::Error) -> DomainError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            DomainError::Conflict("another cloud drive already has that name".into())
        }
        _ => DomainError::external("database", e),
    }
}

fn not_found() -> DomainError {
    DomainError::NotFound("cloud drive".into())
}

#[async_trait]
impl CloudDriveRepository for SqliteCloudDriveRepository {
    async fn list(&self) -> Result<Vec<CloudDrive>, DomainError> {
        sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!("{SELECT} ORDER BY name")))
            .fetch_all(&self.pool)
            .await
            .map_err(db)?
            .into_iter()
            .map(Row::into_drive)
            .collect()
    }

    async fn get(&self, id: CloudDriveId) -> Result<CloudDrive, DomainError> {
        sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!("{SELECT} WHERE id = ?")))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?
            .ok_or_else(not_found)?
            .into_drive()
    }

    async fn insert(&self, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO cloud_drives_entries (name, provider, client_id, client_secret, read_only, auto_mount)
             VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(spec.name.as_str())
        .bind(spec.provider.as_str())
        .bind(spec.client.as_ref().map(OAuthClient::id))
        .bind(spec.client.as_ref().map(OAuthClient::expose_secret))
        .bind(spec.read_only)
        .bind(spec.auto_mount)
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        self.get(id).await
    }

    async fn update(&self, id: CloudDriveId, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
        let done = sqlx::query(
            "UPDATE cloud_drives_entries
             SET name = ?, client_id = ?, client_secret = ?, read_only = ?, auto_mount = ?
             WHERE id = ?",
        )
        .bind(spec.name.as_str())
        .bind(spec.client.as_ref().map(OAuthClient::id))
        .bind(spec.client.as_ref().map(OAuthClient::expose_secret))
        .bind(spec.read_only)
        .bind(spec.auto_mount)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found());
        }
        self.get(id).await
    }

    async fn set_mount_point(&self, id: CloudDriveId, at: Option<&Path>) -> Result<(), DomainError> {
        let at = at
            .map(|p| {
                p.to_str()
                    .ok_or_else(|| DomainError::external("database", "mount point is not UTF-8"))
            })
            .transpose()?;
        sqlx::query("UPDATE cloud_drives_entries SET mount_point = ? WHERE id = ?")
            .bind(at)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn delete(&self, id: CloudDriveId) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM cloud_drives_entries WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::db;

    fn spec(name: &str) -> CloudDriveSpec {
        let client = OAuthClient::parse("id.apps.googleusercontent.com", "GOCSPX-s").unwrap();
        CloudDriveSpec::parse(name, CloudProvider::GoogleDrive, Some(client), true, false).unwrap()
    }

    async fn repo() -> SqliteCloudDriveRepository {
        SqliteCloudDriveRepository::new(db::memory().await.unwrap())
    }

    #[tokio::test]
    async fn round_trips_and_records_the_mount_point() {
        let repo = repo().await;
        let saved = repo.insert(&spec("Drive")).await.unwrap();
        assert_eq!(saved.spec, spec("Drive"));
        assert_eq!(saved.spec.client.as_ref().unwrap().expose_secret(), "GOCSPX-s");
        repo.set_mount_point(saved.id, Some(Path::new("/DATA/Volumes/Drive")))
            .await
            .unwrap();
        let got = repo.get(saved.id).await.unwrap();
        assert_eq!(got.mount_point, Some(PathBuf::from("/DATA/Volumes/Drive")));
        assert_eq!(repo.list().await.unwrap(), [got]);
    }

    #[tokio::test]
    async fn names_are_unique_and_ids_never_reused() {
        let repo = repo().await;
        let a = repo.insert(&spec("Drive")).await.unwrap();
        assert!(matches!(
            repo.insert(&spec("Drive")).await,
            Err(DomainError::Conflict(_))
        ));
        let b = repo.insert(&spec("Other")).await.unwrap();
        assert!(matches!(
            repo.update(b.id, &a.spec).await,
            Err(DomainError::Conflict(_))
        ));
        let mut next = a.spec.clone();
        next.auto_mount = true;
        assert!(repo.update(a.id, &next).await.unwrap().spec.auto_mount);
        repo.delete(a.id).await.unwrap();
        assert!(matches!(repo.get(a.id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(repo.delete(a.id).await, Err(DomainError::NotFound(_))));
        assert!(repo.insert(&spec("New")).await.unwrap().id > b.id);
    }
}
