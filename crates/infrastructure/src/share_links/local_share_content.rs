use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{ByteRange, Download, Entry, EntryKind, FileStore, RelativePath};
use lar_domain::share_links::ShareContent;

use crate::files::LocalFileStore;

/// What share links serve, read from the files root. Paths inside a shared
/// folder go through a store scoped to that folder, so they cannot leave it.
#[derive(Debug, Clone)]
pub struct LocalShareContent {
    files: LocalFileStore,
}

impl LocalShareContent {
    /// Serves from the same root as the files feature.
    pub fn new(files: LocalFileStore) -> Self {
        Self { files }
    }
}

#[async_trait]
impl ShareContent for LocalShareContent {
    async fn stat(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        let entry = self.files.stat(path).await?;
        if entry.kind == EntryKind::Dir {
            // A folder must be one a link can be scoped to: never the files root
            // reached through a symlink.
            self.files.scoped(path).await?;
        }
        Ok(entry)
    }

    async fn list(&self, folder: &RelativePath, inner: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        self.files.scoped(folder).await?.list(inner).await
    }

    async fn download(
        &self,
        shared: &RelativePath,
        inner: &RelativePath,
        range: Option<ByteRange>,
    ) -> Result<Download, DomainError> {
        if inner.is_root() {
            return self.files.download(shared, range).await;
        }
        self.files.scoped(shared).await?.download(inner, range).await
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    fn p(raw: &str) -> RelativePath {
        RelativePath::parse(raw).unwrap()
    }

    #[tokio::test]
    async fn folder_paths_stay_inside_the_shared_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("shared/sub")).unwrap();
        fs::create_dir_all(root.join("private")).unwrap();
        fs::write(root.join("shared/sub/a.txt"), "a").unwrap();
        fs::write(root.join("private/secret.txt"), "s").unwrap();
        symlink(root.join("private"), root.join("shared/escape")).unwrap();
        let content = LocalShareContent::new(LocalFileStore::open(root).unwrap());

        let listed = content.list(&p("shared"), &p("sub")).await.unwrap();
        assert_eq!(listed[0].path.as_str(), "sub/a.txt");
        assert!(matches!(
            content.download(&p("shared"), &p("sub/a.txt"), None).await,
            Ok(Download::Full { .. })
        ));
        assert!(matches!(
            content
                .download(&p("shared"), &p("escape/secret.txt"), None)
                .await,
            Err(DomainError::Forbidden)
        ));
        assert!(matches!(
            content.list(&p("shared"), &p("escape")).await,
            Err(DomainError::Forbidden)
        ));
        // A symlink to the files root is not a folder that may be shared.
        symlink(root, root.join("alias")).unwrap();
        assert!(matches!(
            content.stat(&p("alias")).await,
            Err(DomainError::Forbidden)
        ));
        assert!(matches!(
            content.list(&p("alias"), &p("private")).await,
            Err(DomainError::Forbidden)
        ));
        // A file share is read straight from the files root.
        assert!(matches!(
            content
                .download(&p("private/secret.txt"), &RelativePath::root(), None)
                .await,
            Ok(Download::Full { .. })
        ));
    }
}
