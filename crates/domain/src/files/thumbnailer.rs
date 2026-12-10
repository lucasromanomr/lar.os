use async_trait::async_trait;

use super::RelativePath;
use crate::DomainError;

/// Longest side of a thumbnail, in pixels.
pub const THUMBNAIL_SIZE: u32 = 256;

/// Port: draws a small picture of a file's first page.
#[async_trait]
pub trait Thumbnailer: Send + Sync {
    /// PNG bytes of the first page of the PDF at `path`.
    async fn pdf_first_page(&self, path: &RelativePath) -> Result<Vec<u8>, DomainError>;
}

/// Whether a thumbnail can be made from this file name (today only PDFs).
pub fn has_thumbnail(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && ext.eq_ignore_ascii_case("pdf"))
}

#[cfg(test)]
mod tests {
    use super::has_thumbnail;

    #[test]
    fn only_pdf_names_have_thumbnails() {
        assert!(has_thumbnail("Invoice.PDF"));
        assert!(has_thumbnail("a.b.pdf"));
        assert!(!has_thumbnail(".pdf"));
        assert!(!has_thumbnail("pdf"));
        assert!(!has_thumbnail("notes.txt"));
    }
}
