//! Only regular static files in a bounded archive. Never apply archive permissions.

use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Component, Path};

use flate2::read::GzDecoder;
use lar_domain::DomainError;
use lar_domain::updates::UpdateError;
use tar::EntryType;

use super::io;

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_FILES: usize = 4096;
const EXTENSIONS: &[&str] = &[
    "html",
    "js",
    "mjs",
    "css",
    "png",
    "svg",
    "woff2",
    "webp",
    "webmanifest",
    "txt",
];

fn invalid(e: impl std::fmt::Display) -> DomainError {
    UpdateError::package_invalid(e)
}

pub(super) fn unpack(archive: &Path, top: &str, stage: &Path) -> Result<(), DomainError> {
    let file = File::open(archive).map_err(io)?;
    let gz = GzDecoder::new(BufReader::new(file));
    // Bound tar headers too, including long-name and extended records.
    let mut tar = tar::Archive::new(gz.take(MAX_BYTES + 8 * 1024 * 1024));
    let mut left = MAX_BYTES;
    for (i, item) in tar.entries().map_err(invalid)?.enumerate() {
        let mut entry = item.map_err(invalid)?;
        let path = entry.path().map_err(invalid)?.into_owned();
        let relative = path.strip_prefix(top).map_err(invalid)?;
        if i >= MAX_FILES || !relative.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(invalid("invalid web archive path or too many entries"));
        }
        if entry.header().entry_type() == EntryType::Directory {
            continue;
        }
        if entry.header().entry_type() != EntryType::Regular
            || !relative
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| EXTENSIONS.contains(&ext))
        {
            return Err(invalid("expected a static web file"));
        }
        if relative == Path::new(super::MARKER) && entry.size() > 256 {
            return Err(invalid("oversize web version marker"));
        }
        left = left
            .checked_sub(entry.size())
            .ok_or_else(|| invalid("web archive too large"))?;
        let dest = stage.join(relative);
        fs::create_dir_all(dest.parent().ok_or_else(|| invalid("missing parent"))?).map_err(io)?;
        let mut target = File::create_new(dest).map_err(invalid)?;
        if std::io::copy(&mut entry, &mut target).map_err(invalid)? != entry.size() {
            return Err(invalid("truncated web file"));
        }
    }
    validate(stage)
}

pub(super) fn validate(root: &Path) -> Result<(), DomainError> {
    let index = root.join("index.html");
    let worker = root.join("sw.js").metadata().map_err(invalid)?;
    if index.metadata().map_err(invalid)?.len() > 256 * 1024 || !worker.is_file() || worker.len() == 0 {
        return Err(invalid("invalid web entry point"));
    }
    let html = fs::read_to_string(index).map_err(invalid)?;
    if !html.contains("src=\"/assets/") {
        return Err(invalid("missing web entry script"));
    }
    for part in html.split("\"/assets/").skip(1) {
        let (asset, _) = part
            .split_once('"')
            .ok_or_else(|| invalid("invalid asset reference"))?;
        let path = Path::new(asset);
        if !path.components().all(|c| matches!(c, Component::Normal(_))) || path.as_os_str().is_empty() {
            return Err(invalid("invalid asset path"));
        }
        let info = root.join("assets").join(path).metadata().map_err(invalid)?;
        if !info.is_file() || info.len() == 0 {
            return Err(invalid("empty web asset"));
        }
    }
    Ok(())
}
