//! Extracts a verified system backup's consistent database into a private local file.

use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use lar_domain::DomainError;
use lar_domain::backups::{Snapshot, Subject};

use super::STAGING;
use super::restic_command::Restic;

/// Prepares only the consistent database. It is applied separately by the offline command.
pub(super) async fn prepare(
    restic: &Restic<'_>,
    snapshot: &Snapshot,
    recovery: &Path,
    files: &Path,
) -> Result<PathBuf, DomainError> {
    let source = database_path(snapshot)?;
    tokio::fs::create_dir_all(recovery).await.map_err(io)?;
    let recovery = tokio::fs::canonicalize(recovery).await.map_err(io)?;
    if recovery.starts_with(files) {
        return Err(DomainError::forbidden_rule(
            "backup_recovery_private_folder",
            "settings recovery needs a cache outside the files root",
        ));
    }
    let temp = tokio::task::spawn_blocking(move || tempfile::tempdir_in(recovery))
        .await
        .map_err(|e| DomainError::external("settings recovery", e))?
        .map_err(io)?;
    let restored = temp.path().join("snapshot");
    let result = extract(restic, snapshot, &restored, &source, temp.path()).await;
    if let Err(e) = tokio::fs::remove_dir_all(&restored).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(io(e));
    }
    let prepared = result?;
    let _ = temp.keep();
    Ok(prepared)
}

async fn extract(
    restic: &Restic<'_>,
    snapshot: &Snapshot,
    restored: &Path,
    source: &Path,
    private: &Path,
) -> Result<PathBuf, DomainError> {
    let target = restored.to_str().ok_or_else(missing)?;
    restic
        .ok(
            &["restore", snapshot.id.as_str(), "--target", target, "--verify"],
            None,
        )
        .await?;
    let database = restored.join(source);
    let info = tokio::fs::symlink_metadata(&database)
        .await
        .map_err(|_| missing())?;
    let database = tokio::fs::canonicalize(&database).await.map_err(|_| missing())?;
    if !info.is_file() || !database.starts_with(restored) {
        return Err(missing());
    }
    tokio::fs::set_permissions(&database, std::fs::Permissions::from_mode(0o600))
        .await
        .map_err(io)?;
    let prepared = private.join("settings.db");
    tokio::fs::rename(database, &prepared).await.map_err(io)?;
    Ok(prepared)
}

fn database_path(snapshot: &Snapshot) -> Result<PathBuf, DomainError> {
    let [dir] = snapshot.paths.as_slice() else {
        return Err(missing());
    };
    if snapshot.subject != Subject::System {
        return Err(missing());
    }
    let path = Path::new(dir).strip_prefix("/").map_err(|_| missing())?;
    if path.as_os_str().is_empty() || !path.components().all(|part| matches!(part, Component::Normal(_))) {
        return Err(missing());
    }
    Ok(path.join(STAGING).join("lar.db"))
}

fn missing() -> DomainError {
    DomainError::invalid(
        "backup_recovery_settings_missing",
        "the copy holds no LarOS settings database",
    )
}

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("settings recovery", e)
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use lar_domain::backups::SnapshotId;

    #[test]
    fn only_accepts_a_system_snapshot_with_an_absolute_non_escaping_source() {
        let mut snapshot = Snapshot {
            id: SnapshotId::parse("aabbccdd").unwrap(),
            subject: Subject::System,
            time: SystemTime::UNIX_EPOCH,
            paths: vec!["/var/lib/lar".into()],
            size_bytes: None,
        };
        assert_eq!(
            database_path(&snapshot).unwrap(),
            Path::new("var/lib/lar/backup-staging/lar.db")
        );
        for path in ["/", "../../root", "/var/../outside"] {
            snapshot.paths[0] = path.into();
            assert_eq!(
                database_path(&snapshot).unwrap_err().code(),
                Some("backup_recovery_settings_missing")
            );
        }
    }
}
