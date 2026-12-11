//! Adapter: a factory reset is a marker file in the data folder. The next
//! start, before the database opens, moves everything in the data folder into
//! `backups/<name>` and so starts empty.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::factory_reset::{BackupName, ResetStager};

/// Folder of the data folder that keeps the backups; never moved or erased.
pub const BACKUPS_DIR: &str = "backups";
/// Marker of a staged reset; holds the backup folder's name.
const MARKER: &str = "factory-reset.pending";

/// Stages a reset of the data folder at `data_dir`.
#[derive(Debug, Clone)]
pub struct DataDirReset {
    data_dir: PathBuf,
}

impl DataDirReset {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }
}

#[async_trait]
impl ResetStager for DataDirReset {
    async fn stage(&self) -> Result<BackupName, DomainError> {
        let now = time::OffsetDateTime::now_utc();
        let name = BackupName::parse(&format!(
            "factory-reset-{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            now.year(),
            u8::from(now.month()),
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        ))?;
        // Written aside and renamed, so a crash never leaves half a name behind.
        let tmp = self.data_dir.join(format!("{MARKER}.tmp"));
        let write = async {
            tokio::fs::write(&tmp, name.as_str()).await?;
            tokio::fs::rename(&tmp, self.data_dir.join(MARKER)).await
        };
        write
            .await
            .map_err(|e| DomainError::external("factory reset marker", e))?;
        Ok(name)
    }
}

/// Runs a staged reset, at start and before anything opens the data folder:
/// moves every entry of `data_dir` (except the backups and any entry that is
/// or holds a path in `keep`, such as a files root inside it) into
/// `backups/<name>`, then removes the marker. Returns the backup folder, or
/// `None` when no reset was staged. Safe to run again after a crash midway:
/// what was moved stays moved, the rest follows.
pub fn apply_pending(data_dir: &Path, keep: &[&Path]) -> Result<Option<PathBuf>, DomainError> {
    let io = |e: std::io::Error| DomainError::external("factory reset", e);
    let marker = data_dir.join(MARKER);
    let raw = match fs::read_to_string(&marker) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(e)),
    };
    let name = BackupName::parse(raw.trim())?;
    let dest = data_dir.join(BACKUPS_DIR).join(name.as_str());
    fs::create_dir_all(&dest).map_err(io)?;
    let keep: Vec<PathBuf> = keep.iter().filter_map(|p| fs::canonicalize(p).ok()).collect();
    for entry in fs::read_dir(data_dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let file_name = entry.file_name();
        if file_name == BACKUPS_DIR || file_name == MARKER {
            continue;
        }
        let path = entry.path();
        // A symlink is moved as the link itself; only real folders can hold a kept path.
        let holds_kept = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir())
            && fs::canonicalize(&path).is_ok_and(|real| keep.iter().any(|k| k.starts_with(&real)));
        if holds_kept {
            tracing::warn!(path = %path.display(), "factory reset: left in place, it holds user files");
            continue;
        }
        fs::rename(&path, dest.join(&file_name)).map_err(io)?;
    }
    fs::remove_file(&marker).map_err(io)?;
    Ok(Some(dest))
}

#[cfg(test)]
#[path = "data_dir_reset_tests.rs"]
mod tests;
