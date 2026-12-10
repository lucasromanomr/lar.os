//! Thumbnails of photos and videos, drawn by `ffmpeg` and cached on disk.
//!
//! The file is opened here and handed to `ffmpeg` as its standard input (`-i fd:`, seekable,
//! FFmpeg 6 or newer), so the drawing can run as `nobody` without rights to the disk while
//! decoding untrusted media. A frame one second in avoids black intros; very short videos
//! fall back to the first frame.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{MediaThumbnailer, RelativePath, THUMBNAIL_SIZE, ThumbnailSource};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::Semaphore;

use super::jail::{Jail, io_error};
use super::thumbnail_cache::{cache_key, write_atomic};

const PROGRAM: &str = "ffmpeg";
/// Pictures bigger than this keep their icon (panoramas and scans can be huge).
const MAX_IMAGE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_JPEG_BYTES: u64 = 2 * 1024 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(30);
/// Drawings at the same time; more would starve a Raspberry Pi.
const PARALLEL: usize = 2;
/// `nobody`: the decoding runs without rights to the disk when LarOS runs as root.
const NOBODY: u32 = 65_534;
const JPEG_SIGNATURE: &[u8] = b"\xff\xd8\xff";

/// Photo and video thumbnails of the files under the root, cached in `cache_dir`.
#[derive(Debug, Clone)]
pub struct FfmpegThumbnailer {
    jail: Jail,
    cache_dir: PathBuf,
    permits: Arc<Semaphore>,
    program: PathBuf,
    as_nobody: bool,
}

impl FfmpegThumbnailer {
    /// Creates `cache_dir` if missing. Blocking: call at start-up.
    pub fn open(root: &Path, cache_dir: PathBuf) -> Result<Self, DomainError> {
        std::fs::create_dir_all(&cache_dir).map_err(|e| DomainError::external("thumbnail cache", e))?;
        let as_nobody = std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0);
        Ok(Self {
            jail: Jail::open(root)?,
            cache_dir,
            permits: Arc::new(Semaphore::new(PARALLEL)),
            program: PathBuf::from(PROGRAM),
            as_nobody,
        })
    }

    /// One JPEG frame, `seek` seconds in; empty output means there was no frame there.
    async fn draw(&self, real: &Path, seek: Option<&str>) -> Result<Vec<u8>, DomainError> {
        let file = tokio::fs::File::open(real)
            .await
            .map_err(|e| DomainError::external("thumbnail source", e))?
            .into_std()
            .await;
        let scale = format!("scale={THUMBNAIL_SIZE}:{THUMBNAIL_SIZE}:force_original_aspect_ratio=decrease");
        let mut command = Command::new(&self.program);
        command.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
        if let Some(seek) = seek {
            command.args(["-ss", seek]);
        }
        command
            .args(["-i", "fd:", "-frames:v", "1", "-an", "-vf", &scale])
            .args(["-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "5", "-"])
            .stdin(Stdio::from(file))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if self.as_nobody {
            command.uid(NOBODY).gid(NOBODY);
        }
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(PROGRAM),
            _ => DomainError::external(PROGRAM, e),
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| DomainError::external(PROGRAM, "no output pipe"))?;
        let run = async {
            let mut jpeg = Vec::new();
            stdout
                .take(MAX_JPEG_BYTES + 1)
                .read_to_end(&mut jpeg)
                .await
                .map_err(|e| DomainError::external(PROGRAM, e))?;
            child
                .wait()
                .await
                .map_err(|e| DomainError::external(PROGRAM, e))?;
            Ok::<_, DomainError>(jpeg)
        };
        let jpeg = tokio::time::timeout(TIME_LIMIT, run)
            .await
            .map_err(|_| DomainError::external(PROGRAM, "no answer in time"))??;
        if jpeg.len() as u64 > MAX_JPEG_BYTES {
            return Err(DomainError::external(PROGRAM, "picture too large"));
        }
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
        let real = self.jail.real(path).await?;
        let meta = tokio::fs::metadata(&real).await.map_err(|e| io_error(e, path))?;
        if !meta.is_file() {
            return Err(DomainError::Invalid(format!("{path} is not a file")));
        }
        if source == ThumbnailSource::Image && meta.len() > MAX_IMAGE_BYTES {
            return Err(DomainError::Invalid(
                "the picture is too large for a thumbnail".into(),
            ));
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let cached = self
            .cache_dir
            .join(format!("{}.jpg", cache_key(&real, meta.len(), modified)));
        if let Ok(jpeg) = tokio::fs::read(&cached).await {
            return Ok(jpeg);
        }
        let _permit = self
            .permits
            .acquire()
            .await
            .map_err(|e| DomainError::external(PROGRAM, e))?;
        // Another request may have drawn it while this one waited.
        if let Ok(jpeg) = tokio::fs::read(&cached).await {
            return Ok(jpeg);
        }
        let jpeg = self.render(&real, source).await?;
        if let Err(e) = write_atomic(&cached, &jpeg).await {
            tracing::warn!(error = %e, "could not cache a thumbnail");
        }
        Ok(jpeg)
    }
}

#[cfg(test)]
#[path = "ffmpeg_thumbnailer_tests.rs"]
mod tests;
