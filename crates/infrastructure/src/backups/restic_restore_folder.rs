//! Publishes a restored snapshot only after restic has written and verified it.

use std::io;
use std::path::PathBuf;

use lar_domain::DomainError;
use lar_domain::backups::SnapshotId;
use rustix::fs::{CWD, RenameFlags, renameat_with};

use super::restic_command::Restic;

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
    let temp = tokio::task::spawn_blocking(move || {
        tempfile::Builder::new()
            .prefix(".lar-restore-")
            .tempdir_in(parent)
    })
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
        renameat_with(CWD, staging, CWD, target, RenameFlags::NOREPLACE).map_err(|error| {
            if error == rustix::io::Errno::EXIST {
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
