//! Finds what each backup item is made of on this machine: the data folder
//! with a consistent database copy, an app's folder and mounts (from Docker),
//! or a folder of Files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use async_trait::async_trait;
use bollard::Docker;
use bollard::query_parameters::ListContainersOptionsBuilder;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::backups::{AppMount, BackupSources, SourcePaths, Subject, select_mounts};
use lar_domain::files::RelativePath;
use sqlx::SqlitePool;

use super::db;

/// The database file inside the data folder; copied through `VACUUM INTO`.
const DATABASE: &str = "lar.db";
/// Folder of the data folder holding the database copy of the last run.
pub const STAGING: &str = "backup-staging";

/// Where things live, from the server's configuration.
#[derive(Debug, Clone)]
pub struct SourceLayout {
    pub data_dir: PathBuf,
    pub files_root: PathBuf,
    /// `<data>/apps`: one folder per app with its Compose file.
    pub apps_dir: PathBuf,
    /// The cache folder (restic's cache, the restore test's scratch), never copied.
    pub cache: PathBuf,
}

/// The backups sources adapter.
#[derive(Debug, Clone)]
pub struct LocalBackupSources {
    layout: SourceLayout,
    pool: SqlitePool,
    docker: std::sync::Arc<OnceLock<Docker>>,
}

impl LocalBackupSources {
    pub fn new(layout: SourceLayout, pool: SqlitePool) -> Self {
        Self {
            layout,
            pool,
            docker: Default::default(),
        }
    }

    fn docker(&self) -> Result<&Docker, DomainError> {
        if let Some(d) = self.docker.get() {
            return Ok(d);
        }
        let d = Docker::connect_with_defaults().map_err(|e| DomainError::external("docker", e))?;
        Ok(self.docker.get_or_init(|| d))
    }

    /// The data folder, with the live database swapped for a fresh copy.
    async fn system(&self) -> Result<SourcePaths, DomainError> {
        let data = absolute(&self.layout.data_dir).await?;
        let staging = data.join(STAGING);
        tokio::fs::create_dir_all(&staging)
            .await
            .map_err(|e| DomainError::external("backup staging", e))?;
        let copy = staging.join(DATABASE);
        let _ = tokio::fs::remove_file(&copy).await;
        let target = copy
            .to_str()
            .ok_or_else(|| DomainError::external("backup staging", "path is not UTF-8"))?;
        sqlx::query("VACUUM INTO ?")
            .bind(target)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        let mut excludes: Vec<PathBuf> = ["", "-wal", "-shm", "-journal"]
            .iter()
            .map(|suffix| data.join(format!("{DATABASE}{suffix}")))
            .collect();
        excludes.push(data.join("backups"));
        excludes.push(absolute(&self.layout.cache).await?);
        let files = absolute(&self.layout.files_root).await?;
        if files.starts_with(&data) {
            excludes.push(files);
        }
        Ok(SourcePaths {
            paths: vec![data],
            excludes,
            skipped: Vec::new(),
        })
    }

    /// The app's folder, its data folders and its named volumes.
    async fn app(&self, id: &AppId) -> Result<SourcePaths, DomainError> {
        let files = absolute(&self.layout.files_root).await?;
        let mounts = self.mounts(id).await?;
        let selection = select_mounts(&mounts, &files.join("AppData"));
        let mut paths = vec![absolute(&self.layout.apps_dir).await?.join(id.as_str())];
        paths.extend(selection.include);
        let mut present = Vec::new();
        for path in paths {
            if tokio::fs::symlink_metadata(&path).await.is_ok() {
                present.push(path);
            }
        }
        Ok(SourcePaths {
            paths: present,
            excludes: Vec::new(),
            skipped: selection.skipped,
        })
    }

    async fn mounts(&self, id: &AppId) -> Result<Vec<AppMount>, DomainError> {
        let filters = HashMap::from([(
            "label",
            vec![format!("com.docker.compose.project={}", id.project())],
        )]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        let list = self
            .docker()?
            .list_containers(Some(options))
            .await
            .map_err(|e| DomainError::external("docker", e))?;
        Ok(list
            .into_iter()
            .flat_map(|c| c.mounts.unwrap_or_default())
            .filter_map(|m| {
                let source = PathBuf::from(m.source?);
                match m.typ.as_deref() {
                    Some("volume") => Some(AppMount::Volume {
                        name: m.name.unwrap_or_default(),
                        mountpoint: source,
                    }),
                    Some("bind") => Some(AppMount::Bind { source }),
                    _ => None,
                }
            })
            .collect())
    }

    /// A folder of Files, refusing one that leads outside the files root.
    async fn folder(&self, path: &RelativePath) -> Result<SourcePaths, DomainError> {
        let root = absolute(&self.layout.files_root).await?;
        let real = tokio::fs::canonicalize(root.join(path.as_str()))
            .await
            .map_err(|_| {
                DomainError::invalid("backup_folder_missing", format!("{path} does not exist"))
                    .with("folder", path)
            })?;
        if !real.starts_with(&root) {
            return Err(DomainError::Forbidden);
        }
        Ok(SourcePaths {
            paths: vec![real],
            ..Default::default()
        })
    }
}

async fn absolute(path: &Path) -> Result<PathBuf, DomainError> {
    tokio::fs::canonicalize(path)
        .await
        .map_err(|e| DomainError::external("backup source", format!("{}: {e}", path.display())))
}

#[async_trait]
impl BackupSources for LocalBackupSources {
    async fn paths(&self, subject: &Subject) -> Result<SourcePaths, DomainError> {
        match subject {
            Subject::System => self.system().await,
            Subject::App(id) => self.app(id).await,
            Subject::Folder(path) => self.folder(path).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn settings_copy_the_data_folder_with_a_database_copy() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let files = data.join("files");
        std::fs::create_dir_all(files.join("Docs")).unwrap();
        std::fs::create_dir_all(data.join("cache")).unwrap();
        let pool = crate::db::open(&data.join("lar.db")).await.unwrap();
        let sources = LocalBackupSources::new(
            SourceLayout {
                data_dir: data.clone(),
                files_root: files.clone(),
                apps_dir: data.join("apps"),
                cache: data.join("cache"),
            },
            pool,
        );
        let data = data.canonicalize().unwrap();
        let s = sources.paths(&Subject::System).await.unwrap();
        assert_eq!(s.paths, vec![data.clone()]);
        assert!(data.join("backup-staging/lar.db").exists());
        assert!(s.excludes.contains(&data.join("lar.db")));
        assert!(s.excludes.contains(&data.join("files")));
        assert!(s.excludes.contains(&data.join("cache")));

        let doc = Subject::Folder(RelativePath::parse("Docs").unwrap());
        assert_eq!(
            sources.paths(&doc).await.unwrap().paths,
            vec![data.join("files/Docs")]
        );
        let missing = Subject::Folder(RelativePath::parse("Nope").unwrap());
        assert_eq!(
            sources.paths(&missing).await.unwrap_err().code(),
            Some("backup_folder_missing")
        );
    }
}
