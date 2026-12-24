//! The backups engine on restic (`docs/features/backups.md`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::backups::{
    BackupEngine, BackupRepo, CopyStats, RepoOpening, Retention, Snapshot, SnapshotId, Subject,
};
use lar_domain::files::RelativePath;

use super::restic_command::{Restic, wrong_password};
use super::{restic_json, restic_recovery, restic_restore_folder, restic_verify, swap};
use crate::files::disk_folder;
use crate::staging::Note;

/// Short commands (version, key check, listing); copies, restores and
/// pruning have no limit.
const QUICK: Duration = Duration::from_secs(300);
/// Host name written in every snapshot, so a renamed machine keeps one history.
const HOST: &str = "laros";

/// Runs restic on repositories in folders of the files root.
#[derive(Debug, Clone)]
pub struct ResticEngine {
    program: PathBuf,
    pub(super) files_root: PathBuf,
    pub(super) cache: PathBuf,
    scratch: PathBuf,
}

impl ResticEngine {
    /// `cache` is restic's local index cache and `scratch` the folder restore
    /// tests write to; both inside the data folder and left out of the
    /// settings' copies.
    pub fn new(program: PathBuf, files_root: PathBuf, cache: PathBuf, scratch: PathBuf) -> Self {
        Self {
            program,
            files_root,
            cache,
            scratch,
        }
    }

    pub(super) fn restic<'a>(&'a self, repo: &'a BackupRepo, dir: PathBuf) -> Restic<'a> {
        Restic {
            program: &self.program,
            cache: &self.cache,
            repo: dir,
            password: repo.password.expose(),
        }
    }

    /// The real path of `folder`, refusing one that leads outside the files root.
    async fn real(&self, folder: &RelativePath, create: bool) -> Result<PathBuf, DomainError> {
        let root = tokio::fs::canonicalize(&self.files_root)
            .await
            .map_err(|e| DomainError::external("files root", e))?;
        let path = root.join(folder.as_str());
        if create {
            tokio::fs::create_dir_all(&path)
                .await
                .map_err(|e| DomainError::external("backup folder", e))?;
        }
        let real = tokio::fs::canonicalize(&path).await.map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::NotFound(folder.to_string()),
            _ => DomainError::external("backup folder", e),
        })?;
        if !real.starts_with(&root) {
            return Err(DomainError::Forbidden);
        }
        Ok(real)
    }

    pub(super) async fn repo_dir(&self, repo: &BackupRepo) -> Result<PathBuf, DomainError> {
        self.real(&repo.folder, false).await
    }
}

/// LarOS's hidden folders in the files: deleted items, unfinished uploads and copies.
const OWN_FOLDERS: [&str; 5] = [
    disk_folder::TRASH,
    disk_folder::UPLOADS,
    ".lar-move-*",
    ".lar-upload-*",
    ".lar-import-*",
];

/// Restic treats exclude arguments as glob patterns; quote metacharacters in paths.
pub(super) fn literal_pattern(path: &Path) -> String {
    let mut pattern = String::new();
    for ch in path.to_string_lossy().chars() {
        if matches!(ch, '\\' | '*' | '?' | '[' | ']') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern
}

/// Whether a folder holds nothing (a missing folder counts as empty).
async fn is_empty(dir: &Path) -> Result<bool, DomainError> {
    let mut entries = tokio::fs::read_dir(dir)
        .await
        .map_err(|e| DomainError::external("backup folder", e))?;
    Ok(entries
        .next_entry()
        .await
        .map_err(|e| DomainError::external("backup folder", e))?
        .is_none())
}

#[async_trait]
impl BackupEngine for ResticEngine {
    async fn available(&self) -> bool {
        let mut probe = super::restic_command::system_command(&self.program);
        let status = probe
            .arg("version")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        matches!(tokio::time::timeout(Duration::from_secs(10), status).await, Ok(Ok(exit)) if exit.success())
    }

    async fn open_or_init(&self, repo: &BackupRepo) -> Result<RepoOpening, DomainError> {
        let dir = self.real(&repo.folder, true).await?;
        let restic = self.restic(repo, dir.clone());
        if tokio::fs::metadata(dir.join("config")).await.is_ok() {
            let out = restic.run(&["cat", "config"], Some(QUICK)).await?;
            if out.wrong_password() {
                return Err(wrong_password());
            }
            return if out.ok() {
                Ok(RepoOpening::Opened)
            } else {
                Err(out.error())
            };
        }
        if !is_empty(&dir).await? {
            return Err(DomainError::conflict(
                "backup_folder_not_empty",
                format!("{} holds other files", repo.folder),
            ));
        }
        restic.ok(&["init"], Some(QUICK)).await?;
        Ok(RepoOpening::Created)
    }

    async fn copy(
        &self,
        repo: &BackupRepo,
        subject: &Subject,
        paths: &[PathBuf],
        excludes: &[PathBuf],
    ) -> Result<CopyStats, DomainError> {
        let dir = self.repo_dir(repo).await?;
        let tag = subject.tag();
        let mut args: Vec<String> = ["backup", "--json", "--host", HOST, "--tag", &tag]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        if matches!(subject, Subject::Files | Subject::AppSettings(_)) {
            args.push("--one-file-system".into());
        }
        for own in OWN_FOLDERS {
            args.push("--exclude".into());
            args.push(own.into());
        }
        for exclude in excludes {
            args.push("--exclude".into());
            args.push(literal_pattern(exclude));
        }
        args.push("--".into());
        args.extend(paths.iter().map(|p| p.display().to_string()));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.restic(repo, dir).run(&args, None).await?;
        // Exit 3: a snapshot was made, but some files could not be read.
        // An app snapshot may gate an update. A partial snapshot can never authorize it.
        if out.code == Some(3) && !matches!(subject, Subject::App(_) | Subject::AppUpdate(_)) {
            tracing::warn!(item = %tag, "backup: some files could not be read");
        } else if !out.ok() {
            return Err(out.error());
        }
        restic_json::copy_stats(&out.stdout)
    }

    async fn snapshots(&self, repo: &BackupRepo) -> Result<Vec<Snapshot>, DomainError> {
        let dir = self.repo_dir(repo).await?;
        let out = self
            .restic(repo, dir)
            .ok(&["snapshots", "--json"], Some(QUICK))
            .await?;
        restic_json::snapshots(&out.stdout)
    }

    async fn thin(&self, repo: &BackupRepo, retention: &Retention) -> Result<(), DomainError> {
        let dir = self.repo_dir(repo).await?;
        let mut args = vec![
            "forget".to_owned(),
            "--prune".into(),
            "--group-by".into(),
            "tags".into(),
        ];
        let keeps = [
            ("--keep-last", retention.last),
            ("--keep-daily", retention.daily),
            ("--keep-weekly", retention.weekly),
            ("--keep-monthly", retention.monthly),
        ];
        for (flag, n) in keeps.into_iter().filter(|(_, n)| *n > 0) {
            args.push(flag.into());
            args.push(n.to_string());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.restic(repo, dir).ok(&args, None).await?;
        Ok(())
    }

    async fn restore_to(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        target: &RelativePath,
    ) -> Result<(), DomainError> {
        let dir = self.repo_dir(repo).await?;
        let parent = target.parent().unwrap_or_default();
        let parent = self.real(&parent, true).await?;
        let name = target.name().ok_or(DomainError::Forbidden)?;
        restic_restore_folder::restore(&self.restic(repo, dir), snapshot, parent, name).await
    }

    async fn restore_in_place(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        paths: &[PathBuf],
        stamp: &str,
    ) -> Result<(), DomainError> {
        let dir = self.repo_dir(repo).await?;
        let restic = self.restic(repo, dir);
        for path in paths {
            let staging = swap::staging_for(path, stamp).ok_or(DomainError::Forbidden)?;
            let (target, include) = (staging.display().to_string(), path.display().to_string());
            let noted = staging.clone();
            let note = tokio::task::spawn_blocking(move || Note::about(&noted))
                .await
                .map_err(|e| DomainError::external("restore", e))?;
            let restored = restic
                .ok(
                    &[
                        "restore",
                        snapshot.as_str(),
                        "--target",
                        &target,
                        "--include",
                        &include,
                    ],
                    None,
                )
                .await;
            if let Err(e) = restored {
                let _ = tokio::fs::remove_dir_all(&staging).await;
                return Err(e);
            }
            // From here on a leftover may be the only complete copy in reach: it is kept.
            drop(note);
            swap::swap_in(path, &swap::restored_in(&staging, path), &staging, stamp)
                .await
                .map_err(|e| DomainError::external("restore", format!("{}: {e}", path.display())))?;
        }
        Ok(())
    }

    async fn prepare_settings_recovery(
        &self,
        repo: &BackupRepo,
        snapshot: &Snapshot,
    ) -> Result<PathBuf, DomainError> {
        let dir = self.repo_dir(repo).await?;
        let cache = self.scratch.parent().ok_or(DomainError::Forbidden)?;
        let files = tokio::fs::canonicalize(&self.files_root)
            .await
            .map_err(|e| DomainError::external("files root", e))?;
        restic_recovery::prepare(&self.restic(repo, dir), snapshot, &cache.join("recovery"), &files).await
    }

    async fn check(&self, repo: &BackupRepo, read_percent: u8) -> Result<(), DomainError> {
        let dir = self.repo_dir(repo).await?;
        restic_verify::check(&self.restic(repo, dir), read_percent).await
    }

    async fn test_memos(
        &self,
        repo: &BackupRepo,
        copy: &lar_domain::backups::MemosCopy<'_>,
    ) -> Result<(), lar_domain::backups::TrialFailure> {
        let dir = self
            .repo_dir(repo)
            .await
            .map_err(|_| lar_domain::backups::TrialFailure::Data)?;
        super::app_trial::run(&self.restic(repo, dir), copy).await
    }

    async fn test_restore(&self, repo: &BackupRepo, snapshot: &SnapshotId) -> Result<(), DomainError> {
        let dir = self.repo_dir(repo).await?;
        restic_verify::test_restore(&self.restic(repo, dir), snapshot, &self.scratch).await
    }
}

#[cfg(test)]
#[path = "restic_engine_tests.rs"]
mod tests;
