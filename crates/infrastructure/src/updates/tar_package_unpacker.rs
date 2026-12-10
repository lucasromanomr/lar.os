//! Adapter: unpacks a verified `.tar.gz` package, refusing any entry that
//! would land outside its top folder.

use std::fs::File;
use std::io::BufReader;
use std::path::{Component, Path, PathBuf};

use async_trait::async_trait;
use flate2::read::GzDecoder;
use lar_domain::DomainError;
use lar_domain::updates::{PackageUnpacker, UpdateError};
use tar::EntryType;

/// Unpacks next to the archive: `<dir>/<top_dir>/`, replacing an older unpack.
#[derive(Debug, Clone, Default)]
pub struct TarPackageUnpacker;

#[async_trait]
impl PackageUnpacker for TarPackageUnpacker {
    async fn unpack(&self, archive: &Path, top_dir: &str) -> Result<PathBuf, DomainError> {
        let archive = archive.to_owned();
        let top_dir = top_dir.to_owned();
        tokio::task::spawn_blocking(move || unpack(&archive, &top_dir))
            .await
            .map_err(|e| DomainError::external("update unpack", e))?
    }
}

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("update unpack", e)
}

fn unpack(archive: &Path, top_dir: &str) -> Result<PathBuf, DomainError> {
    let dir = archive
        .parent()
        .ok_or_else(|| DomainError::external("update unpack", "the archive has no folder"))?;
    let dest = dir.join(top_dir);
    // Unpacked aside first, so a refused archive never leaves half a folder.
    let staging = dir.join(format!(".{top_dir}.partial"));
    remove_dir_if_any(&staging)?;
    std::fs::create_dir_all(&staging).map_err(io)?;
    let result = extract(archive, top_dir, &staging);
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    if !staging.join(top_dir).join("install.sh").is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(UpdateError::package_invalid("the package has no install.sh"));
    }
    remove_dir_if_any(&dest)?;
    std::fs::rename(staging.join(top_dir), &dest).map_err(io)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(dest)
}

fn remove_dir_if_any(path: &Path) -> Result<(), DomainError> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => Ok(()),
    }
}

fn invalid(e: impl std::fmt::Display) -> DomainError {
    UpdateError::package_invalid(e)
}

fn extract(archive: &Path, top_dir: &str, into: &Path) -> Result<(), DomainError> {
    let file = File::open(archive).map_err(io)?;
    let mut tar = tar::Archive::new(GzDecoder::new(BufReader::new(file)));
    for entry in tar.entries().map_err(invalid)? {
        let mut entry = entry.map_err(invalid)?;
        let path = entry.path().map_err(invalid)?.into_owned();
        let kind = entry.header().entry_type();
        if matches!(kind, EntryType::XGlobalHeader | EntryType::XHeader) {
            continue;
        }
        let inside = below_top(&path, top_dir)
            .ok_or_else(|| invalid(format!("{} is outside {top_dir}", path.display())))?;
        match kind {
            EntryType::Regular | EntryType::Directory => {}
            EntryType::Symlink => {
                let target = entry
                    .link_name()
                    .map_err(invalid)?
                    .unwrap_or_default()
                    .into_owned();
                if !link_stays_inside(&inside, &target) {
                    return Err(invalid(format!("{} points outside the package", path.display())));
                }
            }
            other => {
                return Err(invalid(format!(
                    "{} has an unsupported type {other:?}",
                    path.display()
                )));
            }
        }
        if !entry.unpack_in(into).map_err(invalid)? {
            return Err(invalid(format!("{} is outside the package", path.display())));
        }
    }
    Ok(())
}

/// The plain components of `path` after `top_dir` (a leading `./` allowed),
/// or `None` when it is absolute, has `..`, or starts elsewhere.
fn below_top(path: &Path, top_dir: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::Normal(p) => parts.push(p.to_str()?.to_owned()),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (parts.first().map(String::as_str) == Some(top_dir)).then(|| parts.split_off(1))
}

/// Whether a link at `inside` (path below the top folder) pointing at
/// `target` resolves, by its words alone, to somewhere below the top folder.
fn link_stays_inside(inside: &[String], target: &Path) -> bool {
    // The folder holding the link.
    let mut at: Vec<&std::ffi::OsStr> = inside.iter().map(|p| p.as_ref()).collect();
    at.pop();
    for c in target.components() {
        match c {
            Component::CurDir => {}
            Component::Normal(p) => at.push(p),
            Component::ParentDir => {
                if at.pop().is_none() {
                    return false;
                }
            }
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    !target.as_os_str().is_empty()
}

#[cfg(test)]
mod tests {
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tar::Header;

    use super::*;

    const TOP: &str = "lar-0.2.0-aarch64";

    enum Item<'a> {
        File(&'a str, &'a [u8], u32),
        Link(&'a str, &'a str),
        Raw(&'a str),
    }

    fn archive(dir: &Path, items: &[Item<'_>]) -> PathBuf {
        let path = dir.join(format!("{TOP}.tar.gz"));
        let mut tar = tar::Builder::new(GzEncoder::new(File::create(&path).unwrap(), Compression::fast()));
        for item in items {
            let mut h = Header::new_gnu();
            match item {
                Item::File(name, body, mode) => {
                    h.set_size(body.len() as u64);
                    h.set_mode(*mode);
                    h.set_cksum();
                    tar.append_data(&mut h, name, *body).unwrap();
                }
                Item::Link(name, target) => {
                    h.set_entry_type(EntryType::Symlink);
                    h.set_size(0);
                    tar.append_link(&mut h, name, target).unwrap();
                }
                Item::Raw(name) => {
                    // Written by hand: `append_data` refuses `..` itself.
                    h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
                    h.set_size(0);
                    h.set_mode(0o644);
                    h.set_cksum();
                    tar.append(&h, &[][..]).unwrap();
                }
            }
        }
        tar.into_inner().unwrap().finish().unwrap();
        path
    }

    async fn run(items: &[Item<'_>]) -> (tempfile::TempDir, Result<PathBuf, DomainError>) {
        let dir = tempfile::tempdir().unwrap();
        let path = archive(dir.path(), items);
        let result = TarPackageUnpacker.unpack(&path, TOP).await;
        (dir, result)
    }

    #[tokio::test]
    async fn unpacks_the_top_folder_with_modes() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, result) = run(&[
            Item::File("lar-0.2.0-aarch64/install.sh", b"#!/bin/sh\n", 0o755),
            Item::File("./lar-0.2.0-aarch64/web/index.html", b"<html>", 0o644),
            Item::Link("lar-0.2.0-aarch64/web/current", "index.html"),
        ])
        .await;
        let out = result.unwrap();
        assert_eq!(out, dir.path().join(TOP));
        let mode = std::fs::metadata(out.join("install.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111);
        assert_eq!(std::fs::read(out.join("web/current")).unwrap(), b"<html>");
        assert!(!dir.path().join(format!(".{TOP}.partial")).exists());
    }

    #[tokio::test]
    async fn refuses_entries_outside_the_top_folder() {
        let install = Item::File("lar-0.2.0-aarch64/install.sh", b"x", 0o755);
        for bad in [
            Item::File("other/evil", b"x", 0o644),
            Item::Raw("lar-0.2.0-aarch64/../../evil"),
            Item::Raw("/etc/evil"),
            Item::Link("lar-0.2.0-aarch64/bin", "/usr/bin"),
            Item::Link("lar-0.2.0-aarch64/up", "../../etc"),
        ] {
            let (dir, result) = run(&[install_clone(&install), bad]).await;
            assert_eq!(result.unwrap_err().code(), Some("update_package_invalid"));
            assert!(!dir.path().join(TOP).exists());
            assert!(!dir.path().join("evil").exists());
        }
    }

    fn install_clone<'a>(item: &Item<'a>) -> Item<'a> {
        match item {
            Item::File(n, b, m) => Item::File(n, b, *m),
            Item::Link(n, t) => Item::Link(n, t),
            Item::Raw(n) => Item::Raw(n),
        }
    }

    #[tokio::test]
    async fn needs_an_installer() {
        let (_dir, result) = run(&[Item::File("lar-0.2.0-aarch64/VERSION", b"0.2.0", 0o644)]).await;
        assert_eq!(result.unwrap_err().code(), Some("update_package_invalid"));
    }

    #[test]
    fn links_are_judged_by_where_they_land() {
        let at = |p: &[&str]| p.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(link_stays_inside(&at(&["web", "a"]), Path::new("../bin/lar")));
        assert!(!link_stays_inside(&at(&["web", "a"]), Path::new("../../x")));
        assert!(!link_stays_inside(&at(&["a"]), Path::new("/x")));
        assert!(!link_stays_inside(&at(&["a"]), Path::new("")));
    }
}
