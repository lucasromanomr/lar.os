//! Thumbnails of photos and videos, drawn by `ffmpeg` and cached on disk.
//!
//! The file is opened here and handed to `ffmpeg` as its standard input (`-i fd:`, seekable,
//! FFmpeg 6 or newer), so the drawing can run as `nobody` without rights to the disk while
//! decoding untrusted media. A frame one second in avoids black intros; very short videos
//! fall back to the first frame.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{MediaThumbnailer, RelativePath, THUMBNAIL_SIZE, ThumbnailSource};

use super::thumbnail_drawer::{Drawer, Limits};

const PROGRAM: &str = "ffmpeg";
/// Pictures bigger than this keep their icon (panoramas and scans can be huge).
const MAX_IMAGE_BYTES: u64 = 200 * 1024 * 1024;
const LIMITS: Limits = Limits {
    time: Duration::from_secs(30),
    bytes: 2 * 1024 * 1024,
};
const JPEG_SIGNATURE: &[u8] = b"\xff\xd8\xff";

/// Photo and video thumbnails of the files under the root, cached in `cache_dir`.
#[derive(Debug, Clone)]
pub struct FfmpegThumbnailer {
    drawer: Drawer,
}

impl FfmpegThumbnailer {
    /// Creates `cache_dir` if missing. Blocking: call at start-up.
    pub fn open(root: &Path, cache_dir: PathBuf) -> Result<Self, DomainError> {
        Ok(Self {
            drawer: Drawer::open(PROGRAM, root, cache_dir)?,
        })
    }

    /// One JPEG frame, `seek` seconds in; empty output means there was no frame there.
    async fn draw(&self, real: &Path, seek: Option<&str>) -> Result<Vec<u8>, DomainError> {
        let scale = format!("scale={THUMBNAIL_SIZE}:{THUMBNAIL_SIZE}:force_original_aspect_ratio=decrease");
        let mut args = vec!["-hide_banner", "-loglevel", "error", "-nostdin"];
        if let Some(seek) = seek {
            args.extend(["-ss", seek]);
        }
        args.extend(["-i", "fd:", "-frames:v", "1", "-an", "-vf", &scale]);
        args.extend(["-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "5", "-"]);
        // Its exit code says little about damaged media; what it drew decides.
        let (_, jpeg) = self.drawer.draw(real, &args, LIMITS).await?;
        Ok(jpeg)
    }

    async fn render(&self, real: &Path, source: ThumbnailSource) -> Result<Vec<u8>, DomainError> {
        let mut jpeg = self
            .draw(real, (source == ThumbnailSource::Video).then_some("1"))
            .await?;
        if jpeg.is_empty() && source == ThumbnailSource::Video {
            jpeg = self.draw(real, None).await?;
        }
        if !jpeg.starts_with(JPEG_SIGNATURE) {
            return Err(DomainError::Invalid("the file could not be drawn".into()));
        }
        Ok(jpeg)
    }
}

#[async_trait]
impl MediaThumbnailer for FfmpegThumbnailer {
    async fn frame(&self, path: &RelativePath, source: ThumbnailSource) -> Result<Vec<u8>, DomainError> {
        if source == ThumbnailSource::Pdf {
            return Err(DomainError::Invalid(
                "PDFs are drawn by the PDF thumbnailer".into(),
            ));
        }
        let (real, meta) = self.drawer.source(path).await?;
        if source == ThumbnailSource::Image && meta.len() > MAX_IMAGE_BYTES {
            return Err(DomainError::Invalid(
                "the picture is too large for a thumbnail".into(),
            ));
        }
        self.drawer
            .cached(&real, &meta, "jpg", self.render(&real, source))
            .await
    }
}

#[cfg(test)]
#[path = "ffmpeg_thumbnailer_tests.rs"]
mod tests;
