use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, Thumbnailer, has_thumbnail};

/// Use case: a small PNG of a document's first page, for the Files grid.
#[derive(Clone)]
pub struct GetThumbnail {
    thumbnailer: Arc<dyn Thumbnailer>,
}

impl std::fmt::Debug for GetThumbnail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetThumbnail").finish_non_exhaustive()
    }
}

impl GetThumbnail {
    pub fn new(thumbnailer: Arc<dyn Thumbnailer>) -> Self {
        Self { thumbnailer }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<Vec<u8>, DomainError> {
        if !path.name().is_some_and(has_thumbnail) {
            return Err(DomainError::Invalid("thumbnails exist only for PDF files".into()));
        }
        self.thumbnailer.pdf_first_page(path).await
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use super::*;

    struct Fixed;

    #[async_trait]
    impl Thumbnailer for Fixed {
        async fn pdf_first_page(&self, path: &RelativePath) -> Result<Vec<u8>, DomainError> {
            Ok(path.as_str().as_bytes().to_vec())
        }
    }

    fn use_case() -> GetThumbnail {
        GetThumbnail::new(Arc::new(Fixed))
    }

    #[tokio::test]
    async fn draws_pdfs() {
        let path = RelativePath::parse("Documents/Invoice.PDF").unwrap();
        assert_eq!(use_case().execute(&path).await.unwrap(), b"Documents/Invoice.PDF");
    }

    #[tokio::test]
    async fn refuses_other_files_before_touching_the_port() {
        let path = RelativePath::parse("Media/song.mp3").unwrap();
        let err = use_case().execute(&path).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
    }
}
