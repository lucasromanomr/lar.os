//! Copies inside the files root on the local disk.

use std::path::Path;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{Entry, FileCopier, RelativePath};

use super::jail::{Jail, ensure_free, entry_at, io_error, remove_any};
use super::moving::copy_tree;

/// Copies files, folders and links (as links, never followed) below the files root.
#[derive(Debug, Clone)]
pub struct LocalCopier {
    jail: Jail,
}

impl LocalCopier {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

#[async_trait]
impl FileCopier for LocalCopier {
    async fn copy(&self, from: &RelativePath, to: &RelativePath) -> Result<Entry, DomainError> {
        let source = self.jail.location(from).await?;
        let meta = tokio::fs::symlink_metadata(&source)
            .await
            .map_err(|e| io_error(e, from))?;
        let target = self.jail.location(to).await?;
        // The target's folder is a real path, so this also catches a link that leads back inside.
        if meta.is_dir() && target.starts_with(&source) {
            return Err(DomainError::Invalid(
                "a folder cannot be copied into itself".into(),
            ));
        }
        ensure_free(&target, to).await?;
        let dest = target.clone();
        let copied = tokio::task::spawn_blocking(move || {
            let result = copy_tree(&source, &dest);
            if result.is_err() {
                let _ = remove_any(&dest); // leave no half copy behind
            }
            result
        })
        .await
        .map_err(|e| DomainError::external("files copy", e))?;
        copied.map_err(|e| io_error(e, to))?;
        entry_at(&target, to.clone()).await
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use lar_domain::files::EntryKind;

    use super::*;

    fn p(s: &str) -> RelativePath {
        RelativePath::parse(s).unwrap()
    }

    #[tokio::test]
    async fn copies_folders_and_refuses_taken_names() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("A/sub")).unwrap();
        fs::write(tmp.path().join("A/sub/x.txt"), "hi").unwrap();
        let copier = LocalCopier::open(tmp.path()).unwrap();

        let entry = copier.copy(&p("A"), &p("B")).await.unwrap();
        assert_eq!(entry.kind, EntryKind::Dir);
        assert_eq!(fs::read_to_string(tmp.path().join("B/sub/x.txt")).unwrap(), "hi");
        assert!(tmp.path().join("A/sub/x.txt").exists());

        let err = copier.copy(&p("A"), &p("B")).await;
        assert!(matches!(err, Err(DomainError::Conflict(_))));
        let err = copier.copy(&p("missing"), &p("C")).await;
        assert!(matches!(err, Err(DomainError::NotFound(_))));
    }

    #[tokio::test]
    async fn refuses_targets_through_links_that_leave_the_root() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("a.txt"), "x").unwrap();
        std::os::unix::fs::symlink(outside.path(), tmp.path().join("out")).unwrap();
        let copier = LocalCopier::open(tmp.path()).unwrap();

        let err = copier.copy(&p("a.txt"), &p("out/a.txt")).await;
        assert!(matches!(err, Err(DomainError::Forbidden)));
        assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
    }

    #[tokio::test]
    async fn refuses_copying_a_folder_into_itself_through_a_link() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("A/B")).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("A/B"), tmp.path().join("L")).unwrap();
        let copier = LocalCopier::open(tmp.path()).unwrap();

        let err = copier.copy(&p("A"), &p("L/A")).await;
        assert!(matches!(err, Err(DomainError::Invalid(_))));
        assert!(!tmp.path().join("A/B/A").exists());
    }
}
