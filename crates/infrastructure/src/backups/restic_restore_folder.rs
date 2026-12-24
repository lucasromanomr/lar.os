//! Publishes a restored snapshot only after restic has written and verified it.

use std::io;
use std::path::PathBuf;

use lar_domain::DomainError;
use lar_domain::backups::SnapshotId;

use super::restic_command::Restic;
use crate::files::moving::rename_noreplace;
use crate::staging::StagingDir;

pub(super) async fn restore(
    restic: &Restic<'_>,
    snapshot: &SnapshotId,
    parent: PathBuf,
    name: &str,
) -> Result<(), DomainError> {
    let target = parent.join(name);
    match tokio::fs::symlink_metadata(&target).await {
        Ok(_) => return Err(exists(name)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(io(e)),
    }

    // A private sibling keeps the last rename on the same filesystem.
    let temp = tokio::task::spawn_blocking(move || StagingDir::create(".lar-restore-", &parent))
        .await
        .map_err(io)?
        .map_err(io)?;
    let staging = temp.path().join("copy");
    let restored = restic
        .ok(
            &[
                "restore",
                snapshot.as_str(),
                "--target",
                &staging.to_string_lossy(),
                "--verify",
            ],
            None,
        )
        .await;
    let name = name.to_owned();
    tokio::task::spawn_blocking(move || {
        let _staging_directory = temp;
        restored?;
        // An entry created after the initial check is kept intact.
        rename_noreplace(&staging, &target).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                exists(&name)
            } else {
                io(error)
            }
        })
    })
    .await
    .map_err(io)?
}

fn exists(name: &str) -> DomainError {
    DomainError::conflict("backup_restore_exists", format!("{name} already exists"))
}

fn io(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("restore folder", e)
}
