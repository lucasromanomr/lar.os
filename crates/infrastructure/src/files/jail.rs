//! Path resolution and moves shared by the files adapters. Every disk path
//! they touch comes from here, so this is where "stay inside the root" lives.

use std::fs::{FileType, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::files::{Entry, EntryKind, RelativePath};

use super::disk_folder::is_private;

/// The files root, canonicalized once so prefix checks compare real paths.
#[derive(Debug, Clone)]
pub(crate) struct Jail {
    root: PathBuf,
}

impl Jail {
    /// Creates the root if missing. Blocking: called once at start-up.
    pub(crate) fn open(root: &Path) -> Result<Self, DomainError> {
        std::fs::create_dir_all(root).map_err(|e| DomainError::external("files root", e))?;
        let root = std::fs::canonicalize(root).map_err(|e| DomainError::external("files root", e))?;
        Ok(Self { root })
    }

    /// The real files root.
    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// Whether this resolved location has no symlink aliases in its supplied path.
    pub(super) fn is_literal(&self, dir: &RelativePath, real: &Path) -> bool {
        self.root.join(dir.as_str()) == real
    }

    // shortcut: checks then acts, so a symlink swapped in between could slip through;
    // only someone already writing inside the root could race it. Use openat2(RESOLVE_BENEATH) if that changes.
    /// The real location of `path`, every symlink followed. Outside the root is `Forbidden`.
    pub(crate) async fn real(&self, path: &RelativePath) -> Result<PathBuf, DomainError> {
        match tokio::fs::canonicalize(self.root.join(path.as_str())).await {
            // LarOS's own folders on a disk are not part of the files.
            Ok(real) if is_private(&real) => Err(DomainError::NotFound(path.to_string())),
            Ok(real) if real.starts_with(&self.root) => Ok(real),
            Ok(_) => Err(DomainError::Forbidden),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(self.missing(path).await),
            Err(e) => Err(io_error(e, path)),
        }
    }

    /// `NotFound`, unless the nearest existing ancestor is already outside the
    /// root: then `Forbidden`, so links cannot probe what exists out there.
    async fn missing(&self, path: &RelativePath) -> DomainError {
        let mut ancestor = path.parent();
        while let Some(dir) = ancestor {
            if let Ok(real) = tokio::fs::canonicalize(self.root.join(dir.as_str())).await {
                if !real.starts_with(&self.root) {
                    return DomainError::Forbidden;
                }
                break;
            }
            ancestor = dir.parent();
        }
        DomainError::NotFound(path.to_string())
    }

    /// A jail rooted at the folder `dir` inside this one: paths resolved by it
    /// can never leave `dir`, even through symlinks that stay inside this root.
    /// A `dir` that is this root itself (say, a symlink to it) is `Forbidden`:
    /// the scope would be no scope at all.
    pub(super) async fn scoped(&self, dir: &RelativePath) -> Result<Self, DomainError> {
        let root = self.real_dir(dir).await?;
        if root == self.root {
            return Err(DomainError::Forbidden);
        }
        Ok(Self { root })
    }

    /// Like [`Jail::real`], and it must be a folder.
    pub(crate) async fn real_dir(&self, path: &RelativePath) -> Result<PathBuf, DomainError> {
        let real = self.real(path).await?;
        let meta = tokio::fs::metadata(&real).await.map_err(|e| io_error(e, path))?;
        if !meta.is_dir() {
            return Err(DomainError::Invalid(format!("{path} is not a folder")));
        }
        Ok(real)
    }

    /// Where the item itself sits: its folder is resolved, its own name is not
    /// followed, so a symlink is handled as the link and never as its target.
    /// The item does not need to exist.
    pub(crate) async fn location(&self, path: &RelativePath) -> Result<PathBuf, DomainError> {
        match (path.parent(), path.name()) {
            (Some(_), Some(name)) if is_private(Path::new(name)) => {
                Err(DomainError::NotFound(path.to_string()))
            }
            (Some(parent), Some(name)) => Ok(self.real_dir(&parent).await?.join(name)),
            _ => Ok(self.root.clone()),
        }
    }
}

pub(super) fn kind_of(file_type: FileType) -> EntryKind {
    if file_type.is_symlink() {
        EntryKind::Symlink
    } else if file_type.is_dir() {
        EntryKind::Dir
    } else {
        EntryKind::File
    }
}

pub(super) fn entry_from(path: RelativePath, meta: &Metadata) -> Entry {
    Entry {
        name: path.name().unwrap_or_default().to_owned(),
        kind: kind_of(meta.file_type()),
        size_bytes: meta.len(),
        modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        path,
    }
}

/// The entry for the item at `location`, without following it.
pub(super) async fn entry_at(location: &Path, path: RelativePath) -> Result<Entry, DomainError> {
    let meta = tokio::fs::symlink_metadata(location)
        .await
        .map_err(|e| io_error(e, &path))?;
    Ok(entry_from(path, &meta))
}

/// `Conflict` when something already sits at `location` (even a dangling link).
pub(super) async fn ensure_free(location: &Path, path: &RelativePath) -> Result<(), DomainError> {
    match tokio::fs::symlink_metadata(location).await {
        Ok(_) => Err(DomainError::Conflict(format!("{path} already exists"))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_error(e, path)),
    }
}

pub(crate) fn io_error(e: io::Error, path: &RelativePath) -> DomainError {
    let shown = if path.is_root() {
        "files root"
    } else {
        path.as_str()
    };
    match e.kind() {
        io::ErrorKind::NotFound => DomainError::NotFound(shown.to_owned()),
        io::ErrorKind::AlreadyExists => DomainError::Conflict(format!("{shown} already exists")),
        io::ErrorKind::NotADirectory => DomainError::Invalid(format!("{shown} is not a folder")),
        io::ErrorKind::IsADirectory | io::ErrorKind::DirectoryNotEmpty => {
            DomainError::Conflict(format!("{shown} is a folder"))
        }
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => disk_full(),
        _ => DomainError::external("files", e),
    }
}

/// The disk an operation writes to has no room for it.
pub(super) fn disk_full() -> DomainError {
    DomainError::conflict("files_disk_full", "not enough free space on the disk")
}

/// Deletes a file, link or whole folder; links are removed, not followed.
pub(super) fn remove_any(path: &Path) -> io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Total bytes of the files under `path`; links count as themselves.
pub(super) fn tree_size(path: &Path) -> io::Result<u64> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_dir() {
        return Ok(meta.len());
    }
    std::fs::read_dir(path)?.try_fold(0, |sum, child| Ok(sum + tree_size(&child?.path())?))
}
