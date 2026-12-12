//! Match literal file paths in restic snapshots and stream a single verified
//! entry to a private staging directory. No archive is unpacked.

use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::backups::{BackupEngine, BackupRepo, FileArchive, FileVersion, Snapshot, SnapshotId};
use lar_domain::files::RelativePath;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use serde::Deserialize;
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

use super::ResticEngine;
use super::restic_command::Restic;
use super::restic_engine::literal_pattern;

fn error(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("file versions", e)
}

#[derive(Deserialize)]
struct Hits {
    snapshot: String,
    matches: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    path: String,
    r#type: String,
    // Older restic versions omit size for empty regular files.
    #[serde(default)]
    size: u64,
}

fn parse(bytes: &[u8], file: &Path, snapshots: &[Snapshot]) -> Result<Vec<FileVersion>, DomainError> {
    let hits: Vec<Hits> = serde_json::from_slice(bytes).map_err(error)?;
    let sizes: HashMap<_, _> = hits
        .into_iter()
        .filter_map(|hit| {
            let node = hit
                .matches
                .iter()
                .find(|n| n.r#type == "file" && Path::new(&n.path) == file)?;
            Some((hit.snapshot, node.size))
        })
        .collect();
    Ok(snapshots
        .iter()
        .filter_map(|s| {
            Some(FileVersion {
                snapshot: s.id.clone(),
                time: s.time,
                size_bytes: *sizes.get(s.id.as_str())?,
            })
        })
        .collect())
}

async fn find(
    restic: &Restic<'_>,
    file: &Path,
    snapshots: &[Snapshot],
) -> Result<Vec<FileVersion>, DomainError> {
    let pattern = literal_pattern(file);
    let mut args = vec!["find", "--json"];
    for snapshot in snapshots {
        args.extend(["--snapshot", snapshot.id.as_str()]);
    }
    args.extend(["--", &pattern]);
    let mut child = restic
        .command(&args)
        .stderr(Stdio::null())
        .spawn()
        .map_err(error)?;
    // A path that used to be a large directory can match its descendants.
    // Cap the metadata before parsing, even for malformed repositories.
    const LIMIT: u64 = 8 * 1024 * 1024;
    let mut bytes = Vec::new();
    let stdout = child.stdout.take().ok_or_else(|| error("missing stdout"))?;
    if stdout
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(error)? as u64
        > LIMIT
    {
        return Err(error("too many matches"));
    }
    if !child.wait().await.map_err(error)?.success() {
        return Err(error("cannot read backup entries"));
    }
    parse(&bytes, file, snapshots)
}

impl ResticEngine {
    async fn regular_file(&self, path: &RelativePath) -> Result<(PathBuf, PathBuf), DomainError> {
        let root = tokio::fs::canonicalize(&self.files_root).await.map_err(error)?;
        let file = root.join(path.as_str());
        let real = tokio::fs::canonicalize(&file)
            .await
            .map_err(|_| DomainError::Forbidden)?;
        if real != file || !tokio::fs::symlink_metadata(&file).await.map_err(error)?.is_file() {
            return Err(DomainError::Forbidden);
        }
        Ok((root, file))
    }

    async fn matches(
        &self,
        repo: &BackupRepo,
        path: &RelativePath,
        only: Option<&SnapshotId>,
    ) -> Result<(PathBuf, Vec<FileVersion>), DomainError> {
        let (root, file) = self.regular_file(path).await?;
        let mut snapshots = self.snapshots(repo).await?;
        snapshots.retain(|s| only.is_none_or(|id| s.id == *id) && s.covers_file(&root, path));
        let restic = self.restic(repo, self.repo_dir(repo).await?);
        let mut versions = Vec::new();
        for chunk in snapshots.chunks(128) {
            let hits = timeout(Duration::from_secs(300), find(&restic, &file, chunk))
                .await
                .map_err(error)??;
            versions.extend(hits);
        }
        Ok((root, versions))
    }
}

#[async_trait]
impl FileArchive for ResticEngine {
    async fn versions(
        &self,
        repo: &BackupRepo,
        path: &RelativePath,
    ) -> Result<Vec<FileVersion>, DomainError> {
        Ok(self.matches(repo, path, None).await?.1)
    }

    async fn restore_file(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        path: &RelativePath,
    ) -> Result<RelativePath, DomainError> {
        let (root, versions) = self.matches(repo, path, Some(snapshot)).await?;
        let version = versions
            .first()
            .ok_or_else(|| DomainError::NotFound("file version".into()))?;
        let restic = self.restic(repo, self.repo_dir(repo).await?);
        publish(&restic, root, path, version).await
    }
}

/// Restic writes directly to the staged file. Allow any number of five-minute
/// windows while its size keeps increasing toward the recorded byte count.
const DUMP_WINDOW: Duration = Duration::from_secs(300);

async fn wait_for_dump(
    status: impl Future<Output = std::io::Result<ExitStatus>>,
    file: &tokio::fs::File,
    expected: u64,
) -> Result<(), DomainError> {
    // Poll the same kill-on-drop process across windows. Dropping its future
    // on a stall releases the backup reservation without publishing the file.
    tokio::pin!(status);
    let mut previous = 0;
    loop {
        let done = timeout(DUMP_WINDOW, &mut status).await;
        let bytes = timeout(DUMP_WINDOW, file.metadata())
            .await
            .map_err(error)?
            .map_err(error)?
            .len();
        if let Ok(exit) = done {
            if !exit.map_err(error)?.success() || bytes != expected {
                return Err(error("incomplete file restore"));
            }
            return Ok(());
        }
        if bytes <= previous || bytes > expected {
            return Err(error("file restore stalled or exceeded its expected size"));
        }
        previous = bytes;
    }
}

/// Keep private temporary data on the Files filesystem for an atomic publish.
async fn publish(
    restic: &Restic<'_>,
    root: PathBuf,
    path: &RelativePath,
    version: &FileVersion,
) -> Result<RelativePath, DomainError> {
    let name = path.name().ok_or(DomainError::Forbidden)?.to_owned();
    let source = root.join(path.as_str());
    let stage_root = root.clone();
    let (stage, dest) = tokio::task::spawn_blocking(move || {
        let dir = tempfile::Builder::new()
            .prefix(".lar-version-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir_in(stage_root)?;
        let dest = std::fs::File::create_new(dir.path().join(name))?;
        Ok::<_, std::io::Error>((dir, dest))
    })
    .await
    .map_err(error)?
    .map_err(error)?;
    let id = version.snapshot.as_str();
    let mut dump = restic.command(&["dump", id]);
    dump.arg(&source)
        .stdout(Stdio::from(dest.try_clone().map_err(error)?))
        .stderr(Stdio::null());
    let file = tokio::fs::File::from_std(dest);
    wait_for_dump(dump.status(), &file, version.size_bytes).await?;
    timeout(DUMP_WINDOW, file.sync_all())
        .await
        .map_err(error)?
        .map_err(error)?;
    let suffix = stage
        .path()
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix(".lar-version-"))
        .ok_or(DomainError::Forbidden)?;
    let folder = format!("Restored {} {suffix}", &id[..8]);
    let copy = RelativePath::parse(&format!(
        "{folder}/{}",
        path.name().ok_or(DomainError::Forbidden)?
    ))?;
    tokio::task::spawn_blocking(move || {
        renameat_with(CWD, stage.path(), CWD, root.join(folder), RenameFlags::NOREPLACE).map_err(error)?;
        let _ = stage.keep();
        Ok(copy)
    })
    .await
    .map_err(error)?
}

#[cfg(test)]
#[path = "restic_file_versions_tests.rs"]
mod tests;
