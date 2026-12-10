//! Mount folders held by descriptor from the moment they are checked until the
//! mount is made, so that Files (which can rename and replace anything under
//! the files root, `Volumes` included) cannot swap one for a symlink in between
//! and make a mount as root land outside the files root.
//!
//! The files root is configuration and is trusted; below it, every step is an
//! `openat`/`mkdirat` with `O_NOFOLLOW` from the descriptor of the step above.
//! `mount(8)` gets the folder as an inherited descriptor ([`CHILD_TARGET`]) and
//! `--no-canonicalize`, so the kernel mounts on the very folder that was
//! checked. Detaching goes through the held `Volumes` descriptor with
//! `UMOUNT_NOFOLLOW` (see [`super::detach`]).

use std::ffi::{OsStr, OsString};
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};

use lar_domain::DomainError;
use rustix::fs::{AtFlags, Dir, Mode, OFlags};
use rustix::io::Errno;

/// Descriptor number the folder gets in a `mount` child process.
pub(crate) const CHILD_FD: RawFd = 3;
/// Mount target that names the inherited folder inside the child.
pub(crate) const CHILD_TARGET: &str = "/proc/self/fd/3";
/// `Photos`, `Photos 2` ... `Photos 99`.
const MAX_SUFFIX: u32 = 99;

/// A folder directly under the volumes folder, open by descriptor.
#[derive(Debug)]
pub(crate) struct PinnedDir {
    volumes: OwnedFd,
    name: OsString,
    fd: OwnedFd,
    path: PathBuf,
}

impl PinnedDir {
    /// Creates a fresh folder for `name` under `volumes`, adding a number when
    /// the name is taken, and opens it. `mkdirat` fails on anything already
    /// there (a symlink included), so the folder is always a new one of ours.
    /// Shared by USB disks, network shares and cloud drives, so no two mounts
    /// ever share a folder. `name` must be one safe path component.
    pub(crate) async fn claim(volumes: &Path, name: &str) -> Result<Self, DomainError> {
        let root = volumes.parent().ok_or_else(|| bad("no parent"))?;
        tokio::fs::create_dir_all(root).await.map_err(io_error)?;
        let (volumes, name) = (volumes.to_path_buf(), name.to_owned());
        blocking(move || claim_blocking(&volumes, &name)).await
    }

    /// Opens `dir`, an earlier folder of ours, when it is still a plain folder
    /// directly under `volumes` (itself a plain folder). `None` otherwise. A
    /// folder that has something mounted on it opens the mount instead: check
    /// the mount table before using it as a target.
    pub(crate) async fn reopen(volumes: &Path, dir: &Path) -> Option<Self> {
        let (volumes, dir) = (volumes.to_path_buf(), dir.to_path_buf());
        blocking(move || {
            let name = child_name(&volumes, &dir)?;
            let parent = open_volumes(&volumes, false)?;
            let fd = open_dir_at(&parent, &name).map_err(io_error)?;
            Ok(Self {
                volumes: parent,
                name,
                fd,
                path: dir,
            })
        })
        .await
        .ok()
    }

    /// Where the folder was when it was opened.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The folder itself, for [`CHILD_FD`] in a child process.
    pub(crate) fn fd(&self) -> &OwnedFd {
        &self.fd
    }

    /// The folder for a program that cannot inherit it (`rclone` hands the
    /// target to the setuid `fusermount3`): our own descriptor through
    /// `/proc`. The trailing `.` makes `fusermount3` see a directory, not the
    /// magic link. That helper resolves the path to a name once more, so this
    /// only shrinks the window to its own check-then-mount; see
    /// `docs/features/disks.md`.
    pub(crate) fn proc_path(&self) -> PathBuf {
        PathBuf::from(format!(
            "/proc/{}/fd/{}/.",
            std::process::id(),
            self.fd.as_raw_fd()
        ))
    }

    /// Whether the folder holds nothing.
    pub(crate) async fn is_empty(&self) -> bool {
        let Ok(fd) = self.fd.try_clone() else {
            return false;
        };
        blocking(move || {
            let dir = Dir::read_from(&fd).map_err(io_error)?;
            for entry in dir {
                let entry = entry.map_err(io_error)?;
                if !matches!(entry.file_name().to_bytes(), b"." | b"..") {
                    return Ok(false);
                }
            }
            Ok(true)
        })
        .await
        .unwrap_or(false)
    }

    /// Removes the folder if it is empty. Best effort: a folder that cannot go
    /// stays for a person to look at.
    pub(crate) async fn remove(self) {
        let Self { volumes, name, .. } = self;
        let _ = blocking(move || rustix::fs::unlinkat(&volumes, &name, AtFlags::REMOVEDIR).map_err(io_error))
            .await;
    }
}

/// Removes the empty folder `dir` directly under `volumes`, through the
/// `Volumes` descriptor. Best effort, like [`PinnedDir::remove`].
pub(crate) async fn remove_dir(volumes: &Path, dir: &Path) {
    let (volumes, dir) = (volumes.to_path_buf(), dir.to_path_buf());
    let _ = blocking(move || {
        let name = child_name(&volumes, &dir)?;
        let parent = open_volumes(&volumes, false)?;
        rustix::fs::unlinkat(&parent, &name, AtFlags::REMOVEDIR).map_err(io_error)
    })
    .await;
}

fn claim_blocking(volumes: &Path, name: &str) -> Result<PinnedDir, DomainError> {
    let parent = open_volumes(volumes, true)?;
    for n in 1..=MAX_SUFFIX {
        let candidate = match n {
            1 => name.to_owned(),
            n => format!("{name} {n}"),
        };
        match rustix::fs::mkdirat(&parent, candidate.as_str(), Mode::from_raw_mode(0o755)) {
            Ok(()) => {}
            Err(Errno::EXIST) => continue,
            Err(e) => return Err(io_error(e)),
        }
        let fd = open_dir_at(&parent, OsStr::new(&candidate)).map_err(io_error)?;
        return Ok(PinnedDir {
            volumes: parent,
            path: volumes.join(&candidate),
            name: candidate.into(),
            fd,
        });
    }
    Err(DomainError::Conflict(format!("too many volumes named {name}")))
}

/// The last component of `dir` when `dir` sits directly inside `volumes`.
pub(super) fn child_name(volumes: &Path, dir: &Path) -> Result<OsString, DomainError> {
    match (dir.parent(), dir.file_name()) {
        (Some(parent), Some(name)) if parent == volumes => Ok(name.to_owned()),
        _ => Err(DomainError::Forbidden),
    }
}

/// Opens the volumes folder from its parent (the trusted files root) without
/// following a symlink, creating it first when `create` is set.
pub(super) fn open_volumes(volumes: &Path, create: bool) -> Result<OwnedFd, DomainError> {
    let (Some(root), Some(name)) = (volumes.parent(), volumes.file_name()) else {
        return Err(bad("no parent"));
    };
    let root =
        rustix::fs::open(root, OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty()).map_err(io_error)?;
    if create {
        match rustix::fs::mkdirat(&root, name, Mode::from_raw_mode(0o755)) {
            Ok(()) | Err(Errno::EXIST) => {}
            Err(e) => return Err(io_error(e)),
        }
    }
    open_dir_at(&root, name).map_err(|e| match e {
        Errno::LOOP | Errno::NOTDIR => bad("not a plain directory"),
        e => io_error(e),
    })
}

/// `name` in `parent`: a directory, never through a symlink.
fn open_dir_at(parent: &OwnedFd, name: &OsStr) -> rustix::io::Result<OwnedFd> {
    rustix::fs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
}

/// Runs short descriptor work off the async threads.
pub(super) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, DomainError> + Send + 'static,
) -> Result<T, DomainError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| DomainError::external("volumes directory", e))?
}

fn io_error(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("volumes directory", e.to_string())
}

fn bad(why: &str) -> DomainError {
    DomainError::external("volumes directory", why)
}

#[cfg(test)]
#[path = "pinned_dir_tests.rs"]
mod tests;
