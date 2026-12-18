//! Colour tags kept in an extended attribute of each file (`user.lar.tags`), like Finder keeps
//! its tags with the file: moving, renaming, copying with Files and the Trash keep them.

use std::io;
use std::path::Path;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, SearchResult, TagColor, TagStore, Tags};

use super::jail::{Jail, io_error};
use super::tree_walk::walk_tree;

pub(super) const ATTRIBUTE: &str = "user.lar.tags";

/// Reads and writes tags on the disk under the files root.
#[derive(Debug, Clone)]
pub struct XattrTagStore {
    jail: Jail,
}

impl XattrTagStore {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

/// The tags stored on `path`, without following a link; none when unset or unsupported.
pub(super) fn read(path: &Path) -> Tags {
    match xattr::get(path, ATTRIBUTE) {
        Ok(Some(bytes)) => Tags::from_stored(&String::from_utf8_lossy(&bytes)),
        _ => Tags::default(),
    }
}

fn write(path: &Path, tags: &Tags) -> io::Result<()> {
    if tags.is_empty() {
        return match xattr::remove(path, ATTRIBUTE) {
            // Already untagged.
            Err(e) if e.raw_os_error() == Some(ENODATA) => Ok(()),
            other => other,
        };
    }
    xattr::set(path, ATTRIBUTE, tags.to_stored().as_bytes())
}

/// `ENODATA` on Linux: the item has no such attribute.
const ENODATA: i32 = 61;

#[async_trait]
impl TagStore for XattrTagStore {
    async fn tags_in(&self, dir: &RelativePath) -> Result<Vec<(String, Tags)>, DomainError> {
        let real = self.jail.real_dir(dir).await?;
        let listed = tokio::task::spawn_blocking(move || -> io::Result<Vec<(String, Tags)>> {
            let mut tagged = Vec::new();
            for child in std::fs::read_dir(&real)?.flatten() {
                let Some(name) = child.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                let tags = read(&child.path());
                if !tags.is_empty() {
                    tagged.push((name, tags));
                }
            }
            Ok(tagged)
        })
        .await
        .map_err(|e| DomainError::external("files tags", e))?;
        listed.map_err(|e| io_error(e, dir))
    }

    async fn set(&self, path: &RelativePath, tags: &Tags) -> Result<(), DomainError> {
        let location = self.jail.location(path).await?;
        let tags = tags.clone();
        let written = tokio::task::spawn_blocking(move || write(&location, &tags))
            .await
            .map_err(|e| DomainError::external("files tags", e))?;
        written.map_err(|e| match e.kind() {
            // FAT/exFAT/NTFS disks and links cannot hold user attributes.
            io::ErrorKind::Unsupported | io::ErrorKind::PermissionDenied => {
                DomainError::conflict("tags_unsupported", format!("{path} cannot hold tags: {e}"))
            }
            _ => io_error(e, path),
        })
    }

    async fn tagged(&self, dir: &RelativePath, color: TagColor) -> Result<SearchResult, DomainError> {
        let start = self.jail.real_dir(dir).await?;
        let logical = dir.clone();
        tokio::task::spawn_blocking(move || {
            walk_tree(start, logical, |real, _, _, _| read(real).contains(color))
        })
        .await
        .map_err(|e| DomainError::external("files tags", e))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn p(raw: &str) -> RelativePath {
        RelativePath::parse(raw).unwrap()
    }

    #[tokio::test]
    async fn tags_stay_with_the_file_when_it_moves() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("Docs/Old")).unwrap();
        fs::write(tmp.path().join("Docs/a.txt"), "x").unwrap();
        fs::write(tmp.path().join("Docs/b.txt"), "x").unwrap();
        let store = XattrTagStore::open(tmp.path()).unwrap();
        let red_blue = Tags::new([TagColor::Blue, TagColor::Red]);

        store.set(&p("Docs/a.txt"), &red_blue).await.unwrap();
        store
            .set(&p("Docs/Old"), &Tags::new([TagColor::Red]))
            .await
            .unwrap();
        let mut listed = store.tags_in(&p("Docs")).await.unwrap();
        listed.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            listed,
            [
                ("Old".to_owned(), Tags::new([TagColor::Red])),
                ("a.txt".to_owned(), red_blue.clone())
            ]
        );

        fs::rename(
            tmp.path().join("Docs/a.txt"),
            tmp.path().join("Docs/Old/moved.txt"),
        )
        .unwrap();
        let red = store.tagged(&p(""), TagColor::Red).await.unwrap();
        let paths: Vec<&str> = red.entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["Docs/Old", "Docs/Old/moved.txt"]);

        store
            .set(&p("Docs/Old/moved.txt"), &Tags::default())
            .await
            .unwrap();
        store.set(&p("Docs/b.txt"), &Tags::default()).await.unwrap(); // never tagged: fine
        assert!(store.tags_in(&p("Docs/Old")).await.unwrap().is_empty());
    }
}
