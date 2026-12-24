//! Hidden folders LarOS fills beside a destination before publishing the result under its final
//! name. They remove themselves; a power cut leaves them behind, so each one is written down in
//! the data folder while it exists and the next boot removes what is still listed.

use std::ffi::OsString;
use std::fs::Permissions;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use lar_domain::DomainError;

/// A note about a folder that is not there is kept this long: its disk may be unplugged.
const FORGET_AFTER: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Where the notes go. One per process, set at boot: adapters of several features stage files,
/// and none of them knows the data folder. Unset (in tests), nothing is written down.
static NOTES: OnceLock<PathBuf> = OnceLock::new();

/// Starts writing staging folders down in `dir` and removes, in the background, the ones an
/// earlier run left. Blocking: call once at start-up.
pub fn recover(dir: PathBuf) -> Result<(), DomainError> {
    let failed = |e| DomainError::external("staging notes", e);
    std::fs::create_dir_all(&dir).map_err(failed)?;
    let notes = std::fs::read_dir(&dir)
        .map_err(failed)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect();
    let _ = NOTES.set(dir);
    // Off the boot path: a half-copied folder can hold many files.
    std::thread::Builder::new()
        .name("staging".into())
        .spawn(move || remove_leftovers(notes))
        .map(drop)
        .map_err(failed)
}

fn remove_leftovers(notes: Vec<PathBuf>) {
    for note in notes {
        let Ok(text) = std::fs::read(&note) else { continue };
        let path = PathBuf::from(OsString::from_vec(text));
        let ours = path
            .file_name()
            .is_some_and(|name| name.as_bytes().starts_with(b".lar-"));
        let done = if ours { remove(&path) } else { Ok(()) };
        let old = std::fs::metadata(&note)
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > FORGET_AFTER));
        match done {
            Err(e) if !old => {
                tracing::debug!(path = %path.display(), error = %e, "staging folder not removed")
            }
            _ => {
                let _ = std::fs::remove_file(&note);
            }
        }
    }
}

fn remove(path: &Path) -> io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// The note about one staging folder or file, erased when dropped. Drop it after the folder.
#[derive(Debug)]
pub(crate) struct Note {
    _file: Option<tempfile::TempPath>,
}

impl Note {
    /// Writes `path` down. Best effort: without a note only the cleaning after a crash is lost.
    /// Blocking.
    pub(crate) fn about(path: &Path) -> Self {
        Self {
            _file: NOTES.get().and_then(|dir| Self::write(dir, path).ok()),
        }
    }

    fn write(dir: &Path, path: &Path) -> io::Result<tempfile::TempPath> {
        let note = tempfile::NamedTempFile::new_in(dir)?.into_temp_path();
        std::fs::write(&note, path.as_os_str().as_bytes())?;
        Ok(note)
    }
}

/// A private folder (mode 0700) beside a destination, removed with its content when dropped.
#[derive(Debug)]
pub(crate) struct StagingDir {
    // Dropped in this order: the folder first, then the note about it.
    dir: tempfile::TempDir,
    _note: Note,
}

impl StagingDir {
    /// Creates `<parent>/<prefix><random>`; `prefix` starts with `.lar-`. Blocking.
    pub(crate) fn create(prefix: &str, parent: &Path) -> io::Result<Self> {
        let dir = tempfile::Builder::new()
            .prefix(prefix)
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(parent)?;
        let _note = Note::about(dir.path());
        Ok(Self { dir, _note })
    }

    pub(crate) fn path(&self) -> &Path {
        self.dir.path()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_noted_staging_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let (notes, disk) = (tmp.path().join("notes"), tmp.path().join("disk"));
        std::fs::create_dir_all(&notes).unwrap();
        for name in [".lar-move-a/item", ".lar-move-other/item", "photos"] {
            std::fs::create_dir_all(disk.join(name)).unwrap();
        }
        let note = |path: PathBuf| Note::write(&notes, &path).unwrap().keep().unwrap();
        let noted = note(disk.join(".lar-move-a"));
        let not_ours = note(disk.join("photos"));
        let unplugged = note(tmp.path().join("usb/.lar-move-b"));

        remove_leftovers(vec![noted.clone(), not_ours.clone(), unplugged.clone()]);

        assert!(!disk.join(".lar-move-a").exists());
        assert!(disk.join(".lar-move-other").exists());
        assert!(disk.join("photos").exists());
        assert!(!noted.exists() && !not_ours.exists());
        assert!(unplugged.exists(), "kept until its disk is back");
    }

    #[test]
    fn a_note_lives_as_long_as_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let note = Note {
            _file: Some(Note::write(tmp.path(), Path::new("/x/.lar-y")).unwrap()),
        };
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        drop(note);
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }
}
