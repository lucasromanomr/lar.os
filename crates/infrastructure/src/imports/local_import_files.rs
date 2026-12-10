use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::imports::{CancelSignal, CopyOp, ImportFiles, ImportMode, SourceFile, Transfer};
use sha2::{Digest, Sha256};

use super::scan::walk;
use super::transfer::{no_follow, transfer};
use crate::files::jail::{Jail, io_error};

/// Bytes hashed at each end of a file for the duplicate test.
const EDGE: u64 = 64 * 1024;

/// The disk side of imports, jailed to the files root.
#[derive(Debug, Clone)]
pub struct LocalImportFiles {
    jail: Jail,
}

impl LocalImportFiles {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

#[async_trait]
impl ImportFiles for LocalImportFiles {
    async fn check(&self, source: &RelativePath, destination: &RelativePath) -> Result<(), DomainError> {
        let source = self.jail.real_dir(source).await?;
        let destination = self.jail.real_dir(destination).await?;
        if destination.starts_with(&source) {
            return Err(DomainError::Invalid(
                "the destination cannot be inside the source".into(),
            ));
        }
        Ok(())
    }

    async fn scan(
        &self,
        source: &RelativePath,
        dates: bool,
        cancel: &CancelSignal,
    ) -> Result<Vec<SourceFile>, DomainError> {
        let real = self.jail.real_dir(source).await?;
        let (source, cancel) = (source.clone(), cancel.clone());
        tokio::task::spawn_blocking(move || walk(real, source, dates, &cancel))
            .await
            .map_err(|e| DomainError::external("import scan", e))?
    }

    async fn size_of(&self, path: &RelativePath) -> Result<Option<u64>, DomainError> {
        let location = match self.jail.location(path).await {
            Ok(location) => location,
            // The folder itself is not there yet (a new date folder).
            Err(DomainError::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        match tokio::fs::symlink_metadata(&location).await {
            Ok(meta) => Ok(Some(meta.len())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io_error(e, path)),
        }
    }

    async fn same_content(&self, a: &RelativePath, b: &RelativePath) -> Result<bool, DomainError> {
        let (pa, pb) = (self.jail.location(a).await?, self.jail.location(b).await?);
        tokio::task::spawn_blocking(move || Ok::<_, std::io::Error>(quick_hash(&pa)? == quick_hash(&pb)?))
            .await
            .map_err(|e| DomainError::external("import", e))?
            .map_err(|e| io_error(e, b))
    }

    async fn transfer(
        &self,
        op: &CopyOp,
        mode: ImportMode,
        cancel: &CancelSignal,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<Transfer, DomainError> {
        transfer(&self.jail, op, mode, cancel, progress).await
    }
}

/// SHA-256 of the size, the first and the last [`EDGE`] bytes. Blocking.
fn quick_hash(path: &PathBuf) -> std::io::Result<Vec<u8>> {
    let mut file = File::options().read(true).custom_flags(no_follow()).open(path)?;
    let size = file.metadata()?.len();
    let mut hasher = Sha256::new();
    hasher.update(size.to_le_bytes());
    let mut buf = Vec::new();
    file.by_ref().take(EDGE).read_to_end(&mut buf)?;
    if size > EDGE {
        file.seek(SeekFrom::Start(size.saturating_sub(EDGE).max(EDGE)))?;
        file.take(EDGE).read_to_end(&mut buf)?;
    }
    hasher.update(&buf);
    Ok(hasher.finalize().to_vec())
}

#[cfg(test)]
mod tests;
