use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::remote_mounts::{
    Protocol, RemoteMount, RemoteMountId, RemoteMountInput, RemoteMountRepository, RemoteMountSpec, Secret,
    ShareKind,
};
use sqlx::SqlitePool;

/// Remote mounts in `remote_mounts_entries`. Passwords are stored in clear
/// text (see the migration) and never leave this adapter except inside the
/// domain's redacted [`Secret`].
#[derive(Debug)]
pub struct SqliteRemoteMountRepository {
    pool: SqlitePool,
}

impl SqliteRemoteMountRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

const SELECT: &str = "SELECT id, name, kind, host, share, username, password, version, read_only, auto_mount, \
                      mount_point FROM remote_mounts_entries";

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    kind: String,
    host: String,
    share: String,
    username: Option<String>,
    password: Option<String>,
    version: Option<String>,
    read_only: bool,
    auto_mount: bool,
    mount_point: Option<String>,
}

impl Row {
    fn into_mount(self) -> Result<RemoteMount, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored remote mount", e);
        let spec = RemoteMountSpec::parse(RemoteMountInput {
            name: self.name,
            kind: ShareKind::parse(&self.kind).map_err(stored)?,
            host: self.host,
            share: self.share,
            username: self.username,
            password: self
                .password
                .as_deref()
                .map(Secret::parse)
                .transpose()
                .map_err(stored)?,
            version: self.version,
            read_only: self.read_only,
            auto_mount: self.auto_mount,
        })
        .map_err(stored)?;
        Ok(RemoteMount {
            id: self.id,
            spec,
            mount_point: self.mount_point.map(PathBuf::from),
        })
    }
}

/// The columns of a spec: `(username, password, version)`.
fn protocol_columns(spec: &RemoteMountSpec) -> (Option<&str>, Option<&str>, Option<&'static str>) {
    match &spec.protocol {
        Protocol::Smb { login, version } => (
            login.as_ref().map(|l| l.username.as_str()),
            login.as_ref().map(|l| l.password.expose()),
            version.map(|v| v.as_str()),
        ),
        Protocol::Nfs { version } => (None, None, version.map(|v| v.as_str())),
    }
}

fn db(e: sqlx::Error) -> DomainError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            DomainError::Conflict("another remote mount already has that name".into())
        }
        _ => DomainError::external("database", e),
    }
}

fn not_found() -> DomainError {
    DomainError::NotFound("remote mount".into())
}

#[async_trait]
impl RemoteMountRepository for SqliteRemoteMountRepository {
    async fn list(&self) -> Result<Vec<RemoteMount>, DomainError> {
        sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!("{SELECT} ORDER BY name")))
            .fetch_all(&self.pool)
            .await
            .map_err(db)?
            .into_iter()
            .map(Row::into_mount)
            .collect()
    }

    async fn get(&self, id: RemoteMountId) -> Result<RemoteMount, DomainError> {
        sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!("{SELECT} WHERE id = ?")))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?
            .ok_or_else(not_found)?
            .into_mount()
    }

    async fn insert(&self, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        let (username, password, version) = protocol_columns(spec);
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO remote_mounts_entries
                (name, kind, host, share, username, password, version, read_only, auto_mount)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(spec.name.as_str())
        .bind(spec.kind().as_str())
        .bind(spec.host.as_str())
        .bind(spec.share.as_str())
        .bind(username)
        .bind(password)
        .bind(version)
        .bind(spec.read_only)
        .bind(spec.auto_mount)
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        self.get(id).await
    }

    async fn update(&self, id: RemoteMountId, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        let (username, password, version) = protocol_columns(spec);
        let done = sqlx::query(
            "UPDATE remote_mounts_entries SET
                name = ?, host = ?, share = ?, username = ?, password = ?, version = ?,
                read_only = ?, auto_mount = ?
             WHERE id = ?",
        )
        .bind(spec.name.as_str())
        .bind(spec.host.as_str())
        .bind(spec.share.as_str())
        .bind(username)
        .bind(password)
        .bind(version)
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

    async fn set_mount_point(&self, id: RemoteMountId, at: Option<&Path>) -> Result<(), DomainError> {
        let at = at
            .map(|p| {
                p.to_str()
                    .ok_or_else(|| DomainError::external("database", "mount point is not UTF-8"))
            })
            .transpose()?;
        sqlx::query("UPDATE remote_mounts_entries SET mount_point = ? WHERE id = ?")
            .bind(at)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn delete(&self, id: RemoteMountId) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM remote_mounts_entries WHERE id = ?")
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

    use lar_domain::remote_mounts::RemoteMountPatch;

    use super::*;
    use crate::db;

    fn smb(name: &str) -> RemoteMountSpec {
        RemoteMountSpec::parse(RemoteMountInput {
            name: name.into(),
            kind: ShareKind::Smb,
            host: "nas.local".into(),
            share: "Photos".into(),
            username: Some("lucas".into()),
            password: Some(Secret::parse("p,w=1").unwrap()),
            version: Some("3.0".into()),
            read_only: true,
            auto_mount: true,
        })
        .unwrap()
    }

    async fn repo() -> SqliteRemoteMountRepository {
        SqliteRemoteMountRepository::new(db::memory().await.unwrap())
    }

    #[tokio::test]
    async fn round_trips_every_field_including_the_password() {
        let repo = repo().await;
        let saved = repo.insert(&smb("NAS")).await.unwrap();
        assert_eq!(saved.spec, smb("NAS"));
        assert_eq!(saved.mount_point, None);
        assert_eq!(repo.list().await.unwrap(), std::slice::from_ref(&saved));
        repo.set_mount_point(saved.id, Some(Path::new("/DATA/Volumes/NAS")))
            .await
            .unwrap();
        assert_eq!(
            repo.get(saved.id).await.unwrap().mount_point,
            Some(PathBuf::from("/DATA/Volumes/NAS"))
        );
    }

    #[tokio::test]
    async fn names_are_unique() {
        let repo = repo().await;
        let a = repo.insert(&smb("NAS")).await.unwrap();
        assert!(matches!(
            repo.insert(&smb("NAS")).await,
            Err(DomainError::Conflict(_))
        ));
        let b = repo.insert(&smb("Other")).await.unwrap();
        assert!(matches!(
            repo.update(b.id, &a.spec).await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn update_and_delete() {
        let repo = repo().await;
        let a = repo.insert(&smb("NAS")).await.unwrap();
        let guest = a
            .spec
            .patched(RemoteMountPatch {
                username: Some(String::new()),
                ..Default::default()
            })
            .unwrap();
        let updated = repo.update(a.id, &guest).await.unwrap();
        assert!(matches!(updated.spec.protocol, Protocol::Smb { login: None, .. }));
        repo.delete(a.id).await.unwrap();
        assert!(matches!(repo.get(a.id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(repo.delete(a.id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(
            repo.update(a.id, &guest).await,
            Err(DomainError::NotFound(_))
        ));
        // AUTOINCREMENT: a deleted id is never handed out again.
        assert!(repo.insert(&smb("New")).await.unwrap().id > a.id);
    }
}
