//! Reading `.zip`, `.tar` and `.tar.gz` into a folder (blocking; run in `spawn_blocking`).
//! Every entry name is treated as hostile: only plain relative names are written,
//! links and devices are skipped, and the bytes written are capped.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use lar_domain::files::ArchiveKind;

/// More entries than this is not a real-life archive; refuse instead of filling inodes.
const MAX_ENTRIES: u32 = 200_000;

/// Writes entries below `root`, stopping when `left` bytes run out.
struct Sink<'a> {
    root: &'a Path,
    left: u64,
    entries: u32,
}

impl Sink<'_> {
    /// Where `name` goes, or `None` when it is empty or tries to leave `root`.
    fn place(&mut self, name: &Path) -> io::Result<Option<PathBuf>> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "too many entries"));
        }
        Ok(safe_relative(name).map(|rel| self.root.join(rel)))
    }

    fn dir(&mut self, name: &Path) -> io::Result<()> {
        match self.place(name)? {
            Some(path) => std::fs::create_dir_all(path),
            None => Ok(()),
        }
    }

    fn file(&mut self, name: &Path, body: impl Read) -> io::Result<()> {
        let Some(path) = self.place(name)? else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create_new(&path)?;
        let written = io::copy(&mut body.take(self.left.saturating_add(1)), &mut out)?;
        if written > self.left {
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                "the archive does not fit",
            ));
        }
        self.left -= written;
        Ok(())
    }
}

/// Only plain names: `a/./b` is `a/b`; `..`, `/abs` and Windows prefixes are refused.
fn safe_relative(name: &Path) -> Option<PathBuf> {
    let mut rel = PathBuf::new();
    for part in name.components() {
        match part {
            Component::Normal(p) => rel.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!rel.as_os_str().is_empty()).then_some(rel)
}

/// Unpacks `archive` into the existing empty folder `root`, writing at most `budget` bytes.
pub(super) fn unpack(archive: &Path, kind: ArchiveKind, root: &Path, budget: u64) -> io::Result<()> {
    let mut sink = Sink {
        root,
        left: budget,
        entries: 0,
    };
    let file = File::open(archive)?;
    match kind {
        ArchiveKind::Zip => unzip(file, &mut sink),
        ArchiveKind::Tar => untar(file, &mut sink),
        ArchiveKind::TarGz => untar(GzDecoder::new(file), &mut sink),
    }
}

fn damaged(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("damaged archive: {e}"))
}

fn unzip(file: File, sink: &mut Sink<'_>) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(io::BufReader::new(file)).map_err(damaged)?;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(damaged)?;
        let name = PathBuf::from(entry.name().map_err(damaged)?.into_owned());
        if entry.is_symlink() {
            continue;
        } else if entry.is_dir() {
            sink.dir(&name)?;
        } else {
            sink.file(&name, entry)?;
        }
    }
    Ok(())
}

fn untar(reader: impl Read, sink: &mut Sink<'_>) -> io::Result<()> {
    let mut tar = tar::Archive::new(reader);
    for entry in tar.entries().map_err(damaged)? {
        let entry = entry.map_err(damaged)?;
        let kind = entry.header().entry_type();
        let name = entry.path().map_err(damaged)?.into_owned();
        if kind.is_dir() {
            sink.dir(&name)?;
        } else if kind.is_file() {
            sink.file(&name, entry)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_are_safe() {
        assert_eq!(
            safe_relative(Path::new("a/./b.txt")),
            Some(PathBuf::from("a/b.txt"))
        );
        assert_eq!(safe_relative(Path::new("../x")), None);
        assert_eq!(safe_relative(Path::new("a/../../x")), None);
        assert_eq!(safe_relative(Path::new("/etc/passwd")), None);
        assert_eq!(safe_relative(Path::new("./")), None);
    }
}
