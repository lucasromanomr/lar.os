//! Compress and extract inside the files root on the local disk.

mod pack;
mod unpack;

#[cfg(test)]
mod tests;

use std::io;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{ArchiveKind, Archiver, Entry, RelativePath};

use super::jail::{Jail, ensure_free, entry_at, io_error, remove_any};

/// Free space left untouched by an extraction, so the server keeps room for its database and logs.
const RESERVE_BYTES: u64 = 256 * 1024 * 1024;

/// Packs `.zip` files and unpacks `.zip`, `.tar` and `.tar.gz` below the files root.
#[derive(Debug, Clone)]
pub struct LocalArchiver {
    jail: Jail,
}

impl LocalArchiver {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

#[async_trait]
impl Archiver for LocalArchiver {
    async fn compress(&self, items: &[RelativePath], to: &RelativePath) -> Result<Entry, DomainError> {
        let mut sources = Vec::with_capacity(items.len());
        for item in items {
            let location = self.jail.location(item).await?;
            tokio::fs::symlink_metadata(&location)
                .await
                .map_err(|e| io_error(e, item))?;
            sources.push((location, item.name().unwrap_or_default().to_owned()));
        }
        let target = self.jail.location(to).await?;
        ensure_free(&target, to).await?;
        let dest = target.clone();
        blocking_or_clean(&target, to, move || pack::pack(&sources, &dest)).await?;
        entry_at(&target, to.clone()).await
    }

    async fn extract(
        &self,
        archive: &RelativePath,
        kind: ArchiveKind,
        to: &RelativePath,
    ) -> Result<Entry, DomainError> {
        let source = self.jail.real(archive).await?;
        let meta = tokio::fs::metadata(&source)
            .await
            .map_err(|e| io_error(e, archive))?;
        if !meta.is_file() {
            return Err(DomainError::Invalid(format!("{archive} is not a file")));
        }
        let target = self.jail.location(to).await?;
        ensure_free(&target, to).await?;
        tokio::fs::create_dir(&target)
            .await
            .map_err(|e| io_error(e, to))?;
        let budget = free_space(&target).await.saturating_sub(RESERVE_BYTES);
        let dest = target.clone();
        blocking_or_clean(&target, to, move || unpack::unpack(&source, kind, &dest, budget)).await?;
        entry_at(&target, to.clone()).await
    }
}

/// Runs `work` off the async threads; on failure removes `target` so no half result stays.
async fn blocking_or_clean(
    target: &Path,
    to: &RelativePath,
    work: impl FnOnce() -> io::Result<()> + Send + 'static,
) -> Result<(), DomainError> {
    let done = tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| DomainError::external("files archive", e))?;
    let Err(e) = done else { return Ok(()) };
    let cleanup: PathBuf = target.to_owned();
    let _ = tokio::task::spawn_blocking(move || remove_any(&cleanup)).await;
    Err(match e.kind() {
        io::ErrorKind::InvalidData => DomainError::Invalid(e.to_string()),
        io::ErrorKind::StorageFull => {
            DomainError::Invalid("the archive does not fit in the free space".into())
        }
        _ => io_error(e, to),
    })
}

/// Bytes available to unprivileged writers on the disk holding `path`; 0 when unknown.
async fn free_space(path: &Path) -> u64 {
    let path = path.to_owned();
    let stat = tokio::task::spawn_blocking(move || rustix::fs::statvfs(&path)).await;
    match stat {
        Ok(Ok(s)) => s.f_bavail.saturating_mul(s.f_frsize),
        _ => 0,
    }
}
