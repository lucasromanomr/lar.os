//! Walks an import source without following symlinks. Blocking: run it in
//! `spawn_blocking`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::files::{FileName, RelativePath};
use lar_domain::imports::{CancelSignal, SourceFile};

use super::exif_month::taken_month;
use super::transfer::TEMP_PREFIX;

// shortcut: one import takes at most 200k files; split bigger sources into several imports.
const MAX_FILES: usize = 200_000;

/// Every regular file below `real` (the real path of `source`). Symlinks,
/// sockets, devices, names that are not UTF-8 and our own temp files are
/// skipped; sub-folders that cannot be opened are skipped with a warning, but
/// an error while reading a folder's entries fails the scan, so no file goes
/// missing from the plan unnoticed. Cancelling is checked before every entry.
pub(super) fn walk(
    real: PathBuf,
    source: RelativePath,
    dates: bool,
    cancel: &CancelSignal,
) -> Result<Vec<SourceFile>, DomainError> {
    let mut files = Vec::new();
    let mut pending = vec![(real, source)];
    let mut first = true;
    while let Some((dir, rel)) = pending.pop() {
        if cancel.is_cancelled() {
            return Ok(Vec::new());
        }
        let read = match std::fs::read_dir(&dir) {
            Ok(read) => read,
            Err(e) if first => return Err(DomainError::external("import scan", e)),
            Err(e) => {
                tracing::warn!(dir = %rel, error = %e, "import skips an unreadable folder");
                continue;
            }
        };
        first = false;
        for item in read {
            if cancel.is_cancelled() {
                return Ok(Vec::new());
            }
            let item = item.map_err(|e| DomainError::external("import scan", e))?;
            let Some(name) = item.file_name().to_str().and_then(|n| FileName::parse(n).ok()) else {
                continue;
            };
            // DirEntry::file_type never follows symlinks.
            let Ok(kind) = item.file_type() else { continue };
            let path = rel.child(&name);
            if kind.is_dir() {
                pending.push((item.path(), path));
            } else if kind.is_file() && !name.as_str().starts_with(TEMP_PREFIX) {
                if files.len() == MAX_FILES {
                    return Err(DomainError::Invalid(format!(
                        "an import can take at most {MAX_FILES} files"
                    )));
                }
                if let Some(file) = source_file(&item.path(), path, dates) {
                    files.push(file);
                }
            }
        }
    }
    Ok(files)
}

fn source_file(real: &Path, path: RelativePath, dates: bool) -> Option<SourceFile> {
    let meta = std::fs::symlink_metadata(real).ok()?;
    Some(SourceFile {
        path,
        size: meta.len(),
        modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        taken: if dates { taken_month(real) } else { None },
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn lists_regular_files_only_and_never_follows_links() {
        let tmp = tempfile::tempdir().unwrap();
        let card = tmp.path().join("card");
        fs::create_dir_all(card.join("DCIM/100")).unwrap();
        fs::create_dir_all(tmp.path().join("elsewhere")).unwrap();
        fs::write(card.join("DCIM/100/a.jpg"), "aa").unwrap();
        fs::write(card.join("top.txt"), "t").unwrap();
        fs::write(card.join(".lar-import-x"), "half").unwrap();
        fs::write(tmp.path().join("elsewhere/secret.jpg"), "s").unwrap();
        symlink(tmp.path().join("elsewhere"), card.join("linkdir")).unwrap();
        symlink(tmp.path().join("elsewhere/secret.jpg"), card.join("link.jpg")).unwrap();

        let source = RelativePath::parse("Volumes/card").unwrap();
        let mut found = walk(card, source, false, &CancelSignal::default()).unwrap();
        found.sort_by(|a, b| a.path.as_str().cmp(b.path.as_str()));
        let paths: Vec<_> = found.iter().map(|f| (f.path.as_str(), f.size)).collect();
        assert_eq!(
            paths,
            [("Volumes/card/DCIM/100/a.jpg", 2), ("Volumes/card/top.txt", 1)]
        );
    }

    #[test]
    fn a_missing_source_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let source = RelativePath::parse("x").unwrap();
        assert!(walk(tmp.path().join("nope"), source, false, &CancelSignal::default()).is_err());
    }
}
