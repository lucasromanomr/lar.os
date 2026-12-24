//! Reads the small text files a store needs out of a `.zip` or `.tar.gz`
//! (a GitHub branch download or a store's own release archive), within
//! budgets against compression bombs. Blocking: call it from `spawn_blocking`.

use std::io::{Read, Seek, SeekFrom};
use std::time::SystemTime;

use flate2::read::GzDecoder;
use lar_domain::DomainError;
use lar_domain::store::{Catalog, StoreApp};

/// Largest single file read; anything bigger is skipped.
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Largest uncompressed `.tar.gz` stream. The whole Compose repository,
/// images included, is about 300 MB.
const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Most files kept from one archive, and their total size. Stores have a few
/// hundred apps of a few KB each; the budgets stop a small but highly
/// compressed archive from filling the Pi's memory.
const MAX_FILES: usize = 10_000;
const MAX_RETAINED_BYTES: u64 = 64 * 1024 * 1024;
const WHAT: &str = "app catalog";

/// The catalog of a store that has apps and nothing else (no categories or picks). No app is an
/// error, so a wrong archive never replaces a good cache.
pub(super) fn apps_only(
    apps: Vec<StoreApp>,
    etag: Option<String>,
    fetched_at: SystemTime,
) -> Result<Catalog, DomainError> {
    if apps.is_empty() {
        return Err(DomainError::external(
            WHAT,
            "this catalog has no app LarOS can run",
        ));
    }
    Ok(Catalog::new(
        apps,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        fetched_at,
        etag,
    ))
}

/// The wanted files of an archive, as `(path inside the archive, text)`.
pub(crate) struct ArchiveFiles {
    pub files: Vec<(String, String)>,
    retained: u64,
    max_files: usize,
    max_bytes: u64,
}

impl Default for ArchiveFiles {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            retained: 0,
            max_files: MAX_FILES,
            max_bytes: MAX_RETAINED_BYTES,
        }
    }
}

impl ArchiveFiles {
    /// Keeps one wanted file. Past the archive-wide budgets the whole read
    /// fails, so a partial catalog never replaces the saved one.
    fn add(&mut self, path: &str, size: u64, content: impl Read) -> Result<(), DomainError> {
        if size > MAX_FILE_BYTES {
            tracing::warn!(path, size, "catalog file too big, skipped");
            return Ok(());
        }
        if self.files.len() >= self.max_files {
            return Err(DomainError::external(WHAT, "archive has too many catalog files"));
        }
        let mut text = String::new();
        if let Err(e) = content.take(MAX_FILE_BYTES).read_to_string(&mut text) {
            tracing::warn!(path, error = %e, "catalog file unreadable, skipped");
            return Ok(());
        }
        self.retained += text.len() as u64;
        if self.retained > self.max_bytes {
            return Err(DomainError::external(
                WHAT,
                "archive's catalog files are too big in total",
            ));
        }
        self.files.push((path.to_owned(), text));
        Ok(())
    }
}

/// Every file of `archive` (read from its start) whose path `wants` accepts.
pub(crate) fn collect<R: Read + Seek>(
    mut archive: R,
    wants: impl Fn(&str) -> bool,
) -> Result<ArchiveFiles, DomainError> {
    let mut magic = [0u8; 4];
    let rewind = |a: &mut R| {
        a.seek(SeekFrom::Start(0))
            .map_err(|e| DomainError::external(WHAT, e))
    };
    rewind(&mut archive)?;
    archive
        .read_exact(&mut magic)
        .map_err(|e| DomainError::external(WHAT, format!("archive too short: {e}")))?;
    rewind(&mut archive)?;
    let mut files = ArchiveFiles::default();
    match magic {
        [0x1f, 0x8b, ..] => read_tar_gz(archive, &wants, &mut files)?,
        [b'P', b'K', 3, 4] => read_zip(archive, &wants, &mut files)?,
        _ => return Err(DomainError::external(WHAT, "not a .zip or .tar.gz archive")),
    }
    Ok(files)
}

/// The path split into its non-empty parts.
pub(crate) fn parts(path: &str) -> Vec<&str> {
    path.split('/').filter(|p| !p.is_empty()).collect()
}

fn read_tar_gz(
    archive: impl Read,
    wants: &dyn Fn(&str) -> bool,
    files: &mut ArchiveFiles,
) -> Result<(), DomainError> {
    let unpacked = GzDecoder::new(archive).take(MAX_UNPACKED_BYTES);
    let mut tar = tar::Archive::new(unpacked);
    let entries = tar.entries().map_err(|e| DomainError::external(WHAT, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| DomainError::external(WHAT, format!("broken .tar.gz: {e}")))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let Ok(path) = entry.path() else { continue };
        let Some(path) = path.to_str().map(str::to_owned) else {
            continue;
        };
        if wants(&path) {
            let size = entry.size();
            files.add(&path, size, entry)?;
        }
    }
    Ok(())
}

fn read_zip(
    archive: impl Read + Seek,
    wants: &dyn Fn(&str) -> bool,
    files: &mut ArchiveFiles,
) -> Result<(), DomainError> {
    let mut zip = zip::ZipArchive::new(archive)
        .map_err(|e| DomainError::external(WHAT, format!("broken .zip: {e}")))?;
    for i in 0..zip.len() {
        let entry = match zip.by_index(i) {
            Ok(entry) => entry,
            Err(e) => {
                tracing::warn!(index = i, error = %e, "zip entry unreadable, skipped");
                continue;
            }
        };
        let Some(path) = entry.name().ok().map(|n| n.into_owned()) else {
            continue;
        };
        if !entry.is_file() || !wants(&path) {
            continue;
        }
        let size = entry.size();
        files.add(&path, size, entry)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Cursor, Write};

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    pub(crate) fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (path, bytes) in files {
            zip.start_file(path.as_str(), opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    pub(crate) fn tar_gz_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (path, bytes) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, path, bytes.as_slice()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn sample() -> Vec<(String, Vec<u8>)> {
        vec![
            ("root/a.yml".into(), b"a".to_vec()),
            ("root/b.png".into(), vec![0; 64]),
            ("root/dir/c.yml".into(), b"c".to_vec()),
        ]
    }

    fn names(files: &ArchiveFiles) -> Vec<&str> {
        files.files.iter().map(|(p, _)| p.as_str()).collect()
    }

    #[test]
    fn keeps_only_wanted_files_from_zip_and_tar_gz() {
        let wants = |p: &str| p.ends_with(".yml");
        for bytes in [zip_of(&sample()), tar_gz_of(&sample())] {
            let files = collect(Cursor::new(bytes), wants).unwrap();
            assert_eq!(names(&files), ["root/a.yml", "root/dir/c.yml"]);
        }
    }

    #[test]
    fn skips_oversized_files() {
        let mut files = sample();
        files[0].1 = vec![b'x'; usize::try_from(MAX_FILE_BYTES).unwrap() + 1];
        let got = collect(Cursor::new(zip_of(&files)), |p| p.ends_with(".yml")).unwrap();
        assert_eq!(names(&got), ["root/dir/c.yml"]);
    }

    #[test]
    fn archive_wide_budgets_fail_the_whole_read() {
        let mut few = ArchiveFiles {
            max_files: 2,
            ..ArchiveFiles::default()
        };
        few.add("a", 3, b"abc".as_slice()).unwrap();
        few.add("b", 3, b"abc".as_slice()).unwrap();
        assert!(few.add("c", 3, b"abc".as_slice()).is_err());
        let mut small = ArchiveFiles {
            max_bytes: 5,
            ..ArchiveFiles::default()
        };
        small.add("a", 3, b"abc".as_slice()).unwrap();
        assert!(small.add("b", 3, b"abc".as_slice()).is_err());
    }

    #[test]
    fn rejects_what_is_not_an_archive() {
        let any = |_: &str| true;
        assert!(collect(Cursor::new(b"<html>not an archive</html>".to_vec()), any).is_err());
        assert!(collect(Cursor::new(b"PK".to_vec()), any).is_err());
        let mut truncated = zip_of(&sample());
        truncated.truncate(60);
        assert!(collect(Cursor::new(truncated), any).is_err());
    }
}
