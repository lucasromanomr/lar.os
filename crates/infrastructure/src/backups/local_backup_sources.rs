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
use lar_domain::backups::{
    AppMount, BackupProfile, BackupSources, Snapshot, SourcePaths, Subject, restorable_paths, select_mounts,
};
use lar_domain::files::RelativePath;
use sqlx::SqlitePool;

use super::db;
use crate::apps::data_location;

/// The database file inside the data folder; copied through `VACUUM INTO`.
const DATABASE: &str = "lar.db";
/// Folders of the data folder that are not settings: deleted files, unfinished uploads and
/// what LarOS makes or downloads again.
const NOT_SETTINGS: [&str; 5] = ["backups", "trash", "uploads", "thumbnails", "updates"];
mod app_settings;
mod protection;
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
        excludes.extend(NOT_SETTINGS.iter().map(|dir| data.join(dir)));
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

    /// Compute the same unfiltered set for scheduled copies and the two
    /// independent checks performed by a mandatory pre-update backup.
    async fn intended_app(&self, id: &AppId) -> Result<SourcePaths, DomainError> {
        let files = absolute(&self.layout.files_root).await?;
        let apps = absolute(&self.layout.apps_dir).await?;
        let data = data_location::active(&apps, &files, id).await?;
        app_sources(&apps, &files, id, &self.mounts(id).await?, data)
    }

    async fn app(&self, id: &AppId) -> Result<SourcePaths, DomainError> {
        let mut source = self.intended_app(id).await?;
        let mut present = Vec::new();
        for path in source.paths {
            if tokio::fs::symlink_metadata(&path).await.is_ok() {
                present.push(path);
            } else {
                source.skipped.push(path);
            }
        }
        source.paths = present;
        Ok(source)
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

fn app_sources(
    apps: &Path,
    files: &Path,
    id: &AppId,
    mounts: &[AppMount],
    data: Option<PathBuf>,
) -> Result<SourcePaths, DomainError> {
    let mut selection = select_mounts(mounts, &files.join("AppData"));
    let mut paths = vec![apps.join(id.as_str())];
    if let Some(data) = data {
        let original = files.join("AppData").join(id.as_str());
        // A stale project must not produce a verified copy of the wrong database.
        if selection.include.iter().any(|p| p.starts_with(&original)) {
            return Err(storage_changed());
        }
        selection.skipped.retain(|p| !p.starts_with(&data));
        paths.push(data);
        paths.push(data_location::record_dir(apps, id));
    }
    paths.extend(selection.include);
    Ok(SourcePaths {
        paths,
        skipped: selection.skipped,
        ..Default::default()
    })
}

fn storage_changed() -> DomainError {
    DomainError::conflict(
        "backup_storage_changed",
        "restore this copy into a separate folder",
    )
}

/// A location record describes the installed machine. A repository cannot
/// replace it or restore just the old Compose file after a move.
fn app_targets(snapshot: &Snapshot, current: &[PathBuf]) -> Result<Vec<PathBuf>, DomainError> {
    let mut targets = restorable_paths(snapshot, current);
    if let Subject::App(id) = &snapshot.subject {
        let marker = data_location::record_dir(Path::new(""), id);
        let moved = current.iter().any(|p| p.ends_with(&marker));
        let saved = snapshot.paths.iter().any(|p| Path::new(p).ends_with(&marker));
        if moved || saved {
            if !moved || !saved || targets != current || targets.len() != snapshot.paths.len() {
                return Err(storage_changed());
            }
            targets.retain(|p| !p.ends_with(&marker));
        }
    }
    Ok(targets)
}

async fn absolute(path: &Path) -> Result<PathBuf, DomainError> {
    tokio::fs::canonicalize(path)
        .await
        .map_err(|e| DomainError::external("backup source", format!("{}: {e}", path.display())))
}

/// Linux mountinfo escapes spaces, tabs, newlines and backslashes as octal.
fn mount_points(info: &str) -> Vec<PathBuf> {
    info.lines()
        .filter_map(|line| {
            let field = line.split_whitespace().nth(4)?;
            let decoded = field
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\012", "\n")
                .replace("\\134", "\\");
            Some(PathBuf::from(decoded))
        })
        .collect()
}

#[async_trait]
impl BackupSources for LocalBackupSources {
    async fn restore_targets(&self, snapshot: &Snapshot) -> Result<Vec<PathBuf>, DomainError> {
        let source = self.paths(&snapshot.subject).await?;
        app_targets(snapshot, &source.paths)
    }

    async fn check_storage(&self, id: &AppId) -> Result<(), DomainError> {
        let apps = absolute(&self.layout.apps_dir).await?;
        let files = absolute(&self.layout.files_root).await?;
        data_location::active(&apps, &files, id).await.map(drop)
    }

    async fn verify_app_paths(&self, id: &AppId, paths: &SourcePaths) -> Result<(), DomainError> {
        self.exclusive_paths(id, paths).await
    }

    async fn paths(&self, subject: &Subject) -> Result<SourcePaths, DomainError> {
        match subject {
            Subject::AppList => Err(DomainError::Invalid(
                "app inventory is not a backup source".into(),
            )),
            Subject::System => self.system().await,
            Subject::Files => Ok(SourcePaths {
                paths: vec![absolute(&self.layout.files_root).await?],
                ..Default::default()
            }),
            Subject::App(id) | Subject::AppUpdate(id) => self.app(id).await,
            Subject::AppSettings(id) => self.app_settings(id, true).await,
            Subject::Folder(path) => self.folder(path).await,
        }
    }

    async fn paths_for_backup(
        &self,
        subject: &Subject,
        profile: BackupProfile,
        destinations: &[RelativePath],
    ) -> Result<SourcePaths, DomainError> {
        let mut source = match subject {
            Subject::AppSettings(id) => self.app_settings(id, false).await?,
            _ => self.paths(subject).await?,
        };
        if matches!(subject, Subject::System) && profile != BackupProfile::Legacy {
            // The app definitions live below the data directory on standard installs.
            source.excludes.push(self.layout.apps_dir.clone());
            match tokio::fs::canonicalize(&self.layout.apps_dir).await {
                Ok(apps) => source.excludes.push(apps),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(DomainError::external("backup app settings", error)),
            }
        }
        if matches!(subject, Subject::Files) {
            let first = source
                .paths
                .first()
                .ok_or_else(|| DomainError::Invalid("missing backup source".into()))?;
            let root = absolute(first).await?;
            source
                .excludes
                .extend([root.join("AppData"), root.join("Volumes")]);
            // Bind mounts can share the root filesystem, so --one-file-system is not enough.
            let mounts = tokio::fs::read_to_string("/proc/self/mountinfo")
                .await
                .map_err(|e| DomainError::external("backup mounts", e))?;
            let mounts = mount_points(&mounts);
            source
                .excludes
                .extend(mounts.into_iter().filter(|p| p != &root && p.starts_with(&root)));
        }
        if matches!(profile, BackupProfile::Full | BackupProfile::Custom) {
            let root = absolute(&self.layout.files_root).await?;
            for destination in destinations {
                let path = root.join(destination.as_str());
                match tokio::fs::canonicalize(&path).await {
                    Ok(real) if real == root || !real.starts_with(&root) => {
                        return Err(DomainError::Forbidden);
                    }
                    Ok(real) => source.excludes.push(real),
                    // Another plan's disk is unplugged: there is nothing to copy by mistake.
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(DomainError::external("backup destination", e)),
                }
                source.excludes.push(path);
            }
        }
        Ok(source)
    }
}

#[cfg(test)]
#[path = "local_backup_sources_tests.rs"]
mod tests;
