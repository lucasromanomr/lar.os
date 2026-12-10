//! Writing a `.zip` from items on disk (blocking; run in `spawn_blocking`).

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Formats that are already compressed: deflating them again only burns the Pi's CPU.
const STORED: &[&str] = &[
    "7z", "aac", "avi", "avif", "bz2", "flac", "gif", "gz", "heic", "heif", "jpeg", "jpg", "m4a", "m4v",
    "mkv", "mov", "mp3", "mp4", "ogg", "opus", "png", "rar", "tgz", "webm", "webp", "xz", "zip", "zst",
];

/// Packs each `(location, name)` into a new zip at `zip_path`; folders recursively, links as links.
pub(super) fn pack(items: &[(std::path::PathBuf, String)], zip_path: &Path) -> io::Result<()> {
    let file = File::create_new(zip_path)?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    for (location, name) in items {
        add(&mut zip, location, name)?;
    }
    zip.finish().map_err(io::Error::other)?;
    Ok(())
}

fn add(zip: &mut ZipWriter<BufWriter<File>>, location: &Path, name: &str) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(location)?;
    let options = SimpleFileOptions::default();
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(location)?;
        zip.add_symlink(name, target.to_string_lossy(), options)
            .map_err(io::Error::other)
    } else if meta.is_dir() {
        zip.add_directory(format!("{name}/"), options)
            .map_err(io::Error::other)?;
        for child in std::fs::read_dir(location)? {
            let child = child?;
            let child_name = format!("{name}/{}", child.file_name().to_string_lossy());
            add(zip, &child.path(), &child_name)?;
        }
        Ok(())
    } else {
        let options = options
            .compression_method(method_for(name))
            .large_file(meta.len() >= u64::from(u32::MAX));
        zip.start_file(name, options).map_err(io::Error::other)?;
        io::copy(&mut File::open(location)?, zip)?;
        Ok(())
    }
}

/// Stored for formats that are already compressed, deflated otherwise.
fn method_for(name: &str) -> CompressionMethod {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match ext {
        Some(ext) if STORED.contains(&ext.as_str()) => CompressionMethod::Stored,
        _ => CompressionMethod::Deflated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_media_and_deflates_the_rest() {
        assert_eq!(method_for("a/Trip.MP4"), CompressionMethod::Stored);
        assert_eq!(method_for("notes.txt"), CompressionMethod::Deflated);
        assert_eq!(method_for("README"), CompressionMethod::Deflated);
    }
}
