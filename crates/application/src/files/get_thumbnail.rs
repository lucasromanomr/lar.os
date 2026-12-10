use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{MediaThumbnailer, RelativePath, ThumbnailSource, Thumbnailer};

/// A drawn thumbnail and its media type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

/// Use case: a small picture of a PDF, photo or video for the Files grid.
#[derive(Clone)]
pub struct GetThumbnail {
    pdf: Arc<dyn Thumbnailer>,
    media: Arc<dyn MediaThumbnailer>,
}

impl std::fmt::Debug for GetThumbnail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetThumbnail").finish_non_exhaustive()
    }
}

impl GetThumbnail {
    pub fn new(pdf: Arc<dyn Thumbnailer>, media: Arc<dyn MediaThumbnailer>) -> Self {
        Self { pdf, media }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<Thumbnail, DomainError> {
        let source = path
            .name()
            .and_then(ThumbnailSource::from_name)
            .ok_or_else(|| DomainError::Invalid("this file has no thumbnail".into()))?;
        let bytes = match source {
            ThumbnailSource::Pdf => self.pdf.pdf_first_page(path).await?,
            ThumbnailSource::Image | ThumbnailSource::Video => self.media.frame(path, source).await?,
        };
        Ok(Thumbnail {
            bytes,
            mime: source.mime(),
        })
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
            Ok(format!("pdf {path}").into_bytes())
        }
    }

    #[async_trait]
    impl MediaThumbnailer for Fixed {
        async fn frame(&self, path: &RelativePath, source: ThumbnailSource) -> Result<Vec<u8>, DomainError> {
            Ok(format!("{source:?} {path}").into_bytes())
        }
    }

    async fn run(path: &str) -> Result<Thumbnail, DomainError> {
        let fixed = Arc::new(Fixed);
        GetThumbnail::new(fixed.clone(), fixed)
            .execute(&RelativePath::parse(path).unwrap())
            .await
    }

    #[tokio::test]
    async fn sends_each_kind_to_its_drawer() {
        assert_eq!(
            run("Documents/Invoice.PDF").await.unwrap(),
            Thumbnail {
                bytes: b"pdf Documents/Invoice.PDF".to_vec(),
                mime: "image/png"
            }
        );
        assert_eq!(run("a/b.JPG").await.unwrap().bytes, b"Image a/b.JPG");
        assert_eq!(run("a/c.mkv").await.unwrap().mime, "image/jpeg");
    }

    #[tokio::test]
    async fn refuses_other_files_before_touching_the_ports() {
        assert!(matches!(
            run("Media/song.mp3").await,
            Err(DomainError::Invalid(_))
        ));
    }
}
