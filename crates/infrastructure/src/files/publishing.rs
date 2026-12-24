//! Gives a fully received file its final permissions, tags and name, all or nothing.

use std::fs::{File, Metadata, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use lar_domain::DomainError;
use lar_domain::files::{FileName, RelativePath, UploadTagScope};

use super::jail::io_error;
use super::local_file_store::LocalFileStore;
use super::moving::rename_noreplace;

/// Where a received file goes, checked before its bytes are read.
#[derive(Debug, Clone)]
pub(super) struct Destination {
    pub(super) path: RelativePath,
    pub(super) dir: PathBuf,
    pub(super) target: PathBuf,
    overwrite: bool,
    replaced: Option<Metadata>,
    rule: Option<(UploadTagScope, FileName)>,
}

impl LocalFileStore {
    /// `Conflict` when the name is a folder, or taken without `overwrite`.
    pub(super) async fn destination(
        &self,
        dir: &RelativePath,
        name: &FileName,
        overwrite: bool,
    ) -> Result<Destination, DomainError> {
        let real_dir = self.jail.real_dir(dir).await?;
        let path = dir.child(name);
        let target = real_dir.join(name.as_str());
        let replaced = match tokio::fs::symlink_metadata(&target).await {
            Ok(meta) if meta.is_dir() => return Err(DomainError::Conflict(format!("{path} is a folder"))),
            Ok(_) if !overwrite => return Err(DomainError::Conflict(format!("{path} already exists"))),
            Ok(meta) if meta.is_file() => Some(meta),
            _ => None,
        };
        let rule = self
            .allowed_scope(dir, &real_dir)
            .map(|scope| (scope, name.clone()));
        Ok(Destination {
            path,
            dir: real_dir,
            target,
            overwrite,
            replaced,
            rule,
        })
    }
}

impl Destination {
    /// Finishes `staged`, which sits on the destination's file system, and renames it into place.
    /// On an error it stays where it was. Blocking.
    pub(super) fn publish(&self, staged: &Path) -> io::Result<()> {
        let file = File::open(staged)?;
        if let Some(old) = &self.replaced {
            keep_owner_and_mode(&file, old);
        } else {
            // Setting the final mode explicitly keeps uploads readable
            // when the service uses a private umask for its own data.
            file.set_permissions(Permissions::from_mode(0o644))?;
        }
        if let Some((scope, name)) = &self.rule {
            super::upload_tags::tag_staged(&self.target, &file, name, *scope, self.replaced.is_some());
        }
        file.sync_all()?;
        if self.overwrite {
            std::fs::rename(staged, &self.target)
        } else {
            rename_noreplace(staged, &self.target)
        }
    }

    /// `error` as the domain's, about this destination.
    pub(super) fn error(&self, error: io::Error) -> DomainError {
        io_error(error, &self.path)
    }
}

/// A replaced file keeps its owner and permissions (an edited script stays executable, a
/// file of a Samba user stays theirs). Best effort: without the rights to change the owner,
/// the new file keeps LarOS's.
fn keep_owner_and_mode(new: &File, old: &Metadata) {
    use std::os::unix::fs::MetadataExt;
    let _ = std::os::unix::fs::fchown(new, Some(old.uid()), Some(old.gid()));
    let _ = new.set_permissions(Permissions::from_mode(old.mode() & 0o777));
}
