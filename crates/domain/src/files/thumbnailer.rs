use async_trait::async_trait;

use super::RelativePath;
use crate::DomainError;

/// Longest side of a thumbnail, in pixels.
pub const THUMBNAIL_SIZE: u32 = 256;

/// What a thumbnail is drawn from, chosen by the file's extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbnailSource {
    /// First page of a PDF, drawn as PNG.
    Pdf,
    /// A photo or picture, scaled down to JPEG.
    Image,
    /// A frame about one second into a video, as JPEG.
    Video,
}

const IMAGES: &[&str] = &[
    "avif", "bmp", "gif", "heic", "heif", "jpeg", "jpg", "png", "tif", "tiff", "webp",
];
const VIDEOS: &[&str] = &[
    "3gp", "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "ts", "webm", "wmv",
];

impl ThumbnailSource {
    /// The source for this file name, or `None` when only an icon can be shown.
    pub fn from_name(name: &str) -> Option<Self> {
        let (stem, ext) = name.rsplit_once('.')?;
        if stem.is_empty() {
            return None;
        }
        let ext = ext.to_ascii_lowercase();
        match ext.as_str() {
            "pdf" => Some(Self::Pdf),
            e if IMAGES.contains(&e) => Some(Self::Image),
            e if VIDEOS.contains(&e) => Some(Self::Video),
            _ => None,
        }
    }

    /// The thumbnail's media type.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Pdf => "image/png",
            Self::Image | Self::Video => "image/jpeg",
        }
    }
}

/// Port: draws a small picture of a PDF's first page.
#[async_trait]
pub trait Thumbnailer: Send + Sync {
    /// PNG bytes of the first page of the PDF at `path`.
    async fn pdf_first_page(&self, path: &RelativePath) -> Result<Vec<u8>, DomainError>;
}

/// Port: draws a small JPEG of a picture or of a frame of a video.
#[async_trait]
pub trait MediaThumbnailer: Send + Sync {
    /// `source` is `Image` or `Video`; anything else is `Invalid`.
    async fn frame(&self, path: &RelativePath, source: ThumbnailSource) -> Result<Vec<u8>, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::ThumbnailSource;

    #[test]
    fn picks_the_source_by_extension() {
        assert_eq!(
            ThumbnailSource::from_name("Invoice.PDF"),
            Some(ThumbnailSource::Pdf)
        );
        assert_eq!(
            ThumbnailSource::from_name("IMG_0001.HEIC"),
            Some(ThumbnailSource::Image)
        );
        assert_eq!(
            ThumbnailSource::from_name("trip.mov"),
            Some(ThumbnailSource::Video)
        );
        assert_eq!(ThumbnailSource::from_name(".pdf"), None);
        assert_eq!(ThumbnailSource::from_name("pdf"), None);
        assert_eq!(ThumbnailSource::from_name("notes.txt"), None);
        assert_eq!(ThumbnailSource::Video.mime(), "image/jpeg");
    }
}
