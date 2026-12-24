//! One streamed copy into the files root: hidden temp file next to the target,
//! fsync, modification time, then an atomic rename that never overwrites.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;

use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::imports::{CancelSignal, CopyOp, ImportMode, Transfer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::files::jail::{Jail, io_error};
use crate::files::moving::rename_noreplace;
use crate::staging::Note;

/// Prefix of in-progress copies; scans skip such names.
pub(super) const TEMP_PREFIX: &str = ".lar-import-";
/// Read size: large enough for SD cards and USB 3, small for the Pi's memory.
const CHUNK: usize = 256 * 1024;

/// Opens without following a symlink at the last component.
pub(super) fn no_follow() -> i32 {
    // The flag value fits in i32 on every Linux target.
    i32::try_from(rustix::fs::OFlags::NOFOLLOW.bits()).unwrap_or(0)
}

/// Copies `op.source` to `op.target`. See [`lar_domain::imports::ImportFiles::transfer`].
pub(super) async fn transfer(
    jail: &Jail,
    op: &CopyOp,
    mode: ImportMode,
    cancel: &CancelSignal,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<Transfer, DomainError> {
    let source = jail.location(&op.source).await?;
    let dir_path = op.target.parent().unwrap_or_default();
    let dir = ensure_dir(jail, &dir_path).await?;
    let mut input = tokio::fs::OpenOptions::new()
        .read(true)
        .custom_flags(no_follow())
        .open(&source)
        .await
        .map_err(|e| io_error(e, &op.source))?;
    let opened = input.metadata().await.map_err(|e| io_error(e, &op.source))?;
    if !opened.is_file() {
        return Err(DomainError::Invalid(format!(
            "{} is not a regular file",
            op.source
        )));
    }

    // Deletes itself when dropped, so cancel and every error below leave nothing behind.
    let temp_dir = dir.clone();
    let (temp, note) = tokio::task::spawn_blocking(move || {
        let temp = tempfile::Builder::new()
            .prefix(TEMP_PREFIX)
            .permissions(std::fs::Permissions::from_mode(0o644))
            .tempfile_in(temp_dir)?;
        let note = Note::about(temp.path());
        Ok::<_, std::io::Error>((temp, note))
    })
    .await
    .map_err(|e| DomainError::external("import", e))?
    .map_err(|e| io_error(e, &dir_path))?;
    let mut out = tokio::fs::File::from_std(temp.as_file().try_clone().map_err(|e| io_error(e, &op.target))?);
    let mut buf = vec![0u8; CHUNK];
    loop {
        if cancel.is_cancelled() {
            return Ok(Transfer::Cancelled);
        }
        let n = input.read(&mut buf).await.map_err(|e| io_error(e, &op.source))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])
            .await
            .map_err(|e| io_error(e, &op.target))?;
        progress(n as u64);
    }
    out.flush().await.map_err(|e| io_error(e, &op.target))?;
    out.sync_all().await.map_err(|e| io_error(e, &op.target))?;
    drop(out);

    let target = dir.join(op.target.name().unwrap_or_default());
    let modified = op.modified;
    tokio::task::spawn_blocking(move || {
        temp.as_file().set_modified(modified)?;
        rename_noreplace(temp.path(), &target)?;
        drop(note);
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|e| DomainError::external("import", e))?
    .map_err(|e| io_error(e, &op.target))?;

    if mode == ImportMode::Move {
        // Only the file that was read is removed: if something replaced the
        // name meanwhile (an upload that finished), that new file is kept.
        // shortcut: the check and the unlink are two steps; Linux has no unlink
        // by file handle, and a replacement in that instant is not caught.
        let now = tokio::fs::symlink_metadata(&source)
            .await
            .map_err(|e| DomainError::external("import (copied, but the source was not removed)", e))?;
        if (now.dev(), now.ino()) != (opened.dev(), opened.ino()) {
            return Err(DomainError::Conflict(format!(
                "{} was copied, but it was replaced meanwhile, so it was kept",
                op.source
            )));
        }
        tokio::fs::remove_file(&source)
            .await
            .map_err(|e| DomainError::external("import (copied, but the source was not removed)", e))?;
    }
    Ok(Transfer::Done)
}

/// Creates `dir` and its missing parents one level at a time, each resolved
/// inside the files root, and returns its real path.
async fn ensure_dir(jail: &Jail, dir: &RelativePath) -> Result<PathBuf, DomainError> {
    for level in dir.ancestors_and_self() {
        let location = jail.location(&level).await?;
        match tokio::fs::create_dir(&location).await {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(io_error(e, &level)),
        }
    }
    jail.real_dir(dir).await
}
