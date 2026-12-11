//! The restore test's two restic steps: `check` with a partial read of the
//! data, and a full restore of one snapshot into a scratch folder with
//! `--verify`, removed afterwards.

use std::path::Path;

use lar_domain::DomainError;
use lar_domain::backups::SnapshotId;

use super::restic_command::Restic;

/// Checks the repository and reads back `read_percent` (1..=100) of its data.
pub(super) async fn check(restic: &Restic<'_>, read_percent: u8) -> Result<(), DomainError> {
    let subset = format!("--read-data-subset={}%", read_percent.clamp(1, 100));
    let out = restic.run(&["check", &subset], None).await?;
    if out.ok() {
        return Ok(());
    }
    if out.stderr.contains("contains errors") || out.stdout.contains("contains errors") {
        return Err(DomainError::conflict(
            "backup_repository_damaged",
            "restic check found damaged data in the repository",
        ));
    }
    Err(out.error())
}

/// Restores `snapshot` below `scratch` (emptied first), verifies the files
/// and removes `scratch` whatever happened.
pub(super) async fn test_restore(
    restic: &Restic<'_>,
    snapshot: &SnapshotId,
    scratch: &Path,
) -> Result<(), DomainError> {
    remove(scratch).await;
    tokio::fs::create_dir_all(scratch)
        .await
        .map_err(|e| DomainError::external("restore test folder", e))?;
    let target = scratch.display().to_string();
    let out = restic
        .run(
            &["restore", snapshot.as_str(), "--target", &target, "--verify"],
            None,
        )
        .await;
    remove(scratch).await;
    let out = out?;
    if out.ok() {
        return Ok(());
    }
    if out.wrong_password() {
        return Err(out.error());
    }
    tracing::warn!(stderr = %out.stderr.trim(), "backup: restore test failed");
    Err(DomainError::conflict(
        "backup_test_restore_failed",
        "a copy could not be restored and verified",
    ))
}

async fn remove(dir: &Path) {
    if let Err(e) = tokio::fs::remove_dir_all(dir).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %e, dir = %dir.display(), "backup: could not remove the restore test folder");
    }
}
