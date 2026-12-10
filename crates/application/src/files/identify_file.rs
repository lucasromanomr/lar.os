use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{FileIdentifier, FileIdentity, RelativePath};

/// Use case: what a file holds, by its content, for the "Open With" sheet of files the app
/// cannot open by name.
#[derive(Clone)]
pub struct IdentifyFile {
    identifier: Arc<dyn FileIdentifier>,
}

impl std::fmt::Debug for IdentifyFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IdentifyFile").finish_non_exhaustive()
    }
}

impl IdentifyFile {
    pub fn new(identifier: Arc<dyn FileIdentifier>) -> Self {
        Self { identifier }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<FileIdentity, DomainError> {
        if path.is_root() {
            return Err(DomainError::Invalid("the root is a folder".into()));
        }
        self.identifier.identify(path).await
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use lar_domain::files::ContentKind;

    use super::*;

    struct Png;

    #[async_trait]
    impl FileIdentifier for Png {
        async fn identify(&self, _: &RelativePath) -> Result<FileIdentity, DomainError> {
            Ok(FileIdentity {
                kind: ContentKind::Image,
                mime: "image/png".into(),
                extension: Some("png".into()),
            })
        }
    }

    #[tokio::test]
    async fn identifies_files_but_not_the_root() {
        let use_case = IdentifyFile::new(Arc::new(Png));
        let found = use_case
            .execute(&RelativePath::parse("scan").unwrap())
            .await
            .unwrap();
        assert_eq!(found.kind, ContentKind::Image);
        let root = use_case.execute(&RelativePath::parse("").unwrap()).await;
        assert!(matches!(root, Err(DomainError::Invalid(_))));
    }
}
