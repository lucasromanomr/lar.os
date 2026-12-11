//! Video conversion with `ffmpeg` for videos the browser cannot play as they are.
//!
//! Like thumbnails, the file is opened here and handed to `ffmpeg` as its standard input
//! (`-i fd:`, seekable, FFmpeg 6 or newer), so decoding untrusted media runs as `nobody`.
//! With a GPU the process also gets the device's group, which is all it needs to reach it.
//! The decoder and the encoder are picked once, on first use (see `detect`).

mod decoder;
mod detect;
mod encoder;
mod stream;

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{ByteStream, RelativePath};
use lar_domain::media::{Acceleration, VideoTranscoder};
use tokio::process::Command;
use tokio::sync::{OnceCell, Semaphore};

use self::stream::ConversionStream;
use crate::files::jail::{Jail, io_error};

const FFMPEG: &str = "ffmpeg";
const FFPROBE: &str = "ffprobe";
/// `nobody`: decoding runs without rights to the disk when LarOS runs as root.
const NOBODY: u32 = 65_534;
/// Short calls (probe, encoder test) never take longer than this.
const SHORT_CALL: Duration = Duration::from_secs(20);
/// How long a new stream waits for a slot; a seek frees the old one when the browser drops it.
const SLOT_WAIT: Duration = Duration::from_secs(5);

/// Converts videos under the root with `ffmpeg`, on the GPU when there is a working one.
#[derive(Debug, Clone)]
pub struct FfmpegTranscoder {
    jail: Jail,
    as_nobody: bool,
    picked: Arc<OnceCell<(Acceleration, Arc<Semaphore>)>>,
}

impl FfmpegTranscoder {
    /// Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
            as_nobody: std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0),
            picked: Arc::new(OnceCell::new()),
        })
    }

    async fn picked(&self) -> &(Acceleration, Arc<Semaphore>) {
        self.picked
            .get_or_init(|| async {
                let acc = self.detect().await;
                tracing::info!(
                    decoder = acc.decoder.as_str(),
                    encoder = acc.encoder.as_str(),
                    "video conversion hardware"
                );
                (acc, Arc::new(Semaphore::new(encoder::parallel(acc.encoder))))
            })
            .await
    }

    /// `program` as `nobody` (when running as root), in the group of `acc`'s devices.
    fn command(&self, program: &str, acc: Acceleration) -> Command {
        let mut command = Command::new(program);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if self.as_nobody {
            command.uid(NOBODY).gid(device_group(acc).unwrap_or(NOBODY));
        }
        command
    }

    async fn open_video(&self, path: &RelativePath) -> Result<std::fs::File, DomainError> {
        let real: PathBuf = self.jail.real(path).await?;
        let file = tokio::fs::File::open(&real)
            .await
            .map_err(|e| io_error(e, path))?;
        let meta = file.metadata().await.map_err(|e| io_error(e, path))?;
        if !meta.is_file() {
            return Err(DomainError::Invalid(format!("{path} is not a file")));
        }
        Ok(file.into_std().await)
    }
}

/// The group that may open `acc`'s devices, when they are not open to everyone already. A
/// process gets one group, so the encoder's wins; a decoder needing another group then fails
/// its test run and the CPU decodes.
fn device_group(acc: Acceleration) -> Option<u32> {
    let encoding = encoder::device(acc.encoder).map(Path::to_path_buf);
    let decoding = decoder::device(acc.decoder, Path::new(detect::V4L2_SYS));
    [encoding, decoding].into_iter().flatten().find_map(|device| {
        let meta = std::fs::metadata(device).ok()?;
        (meta.mode() & 0o006 != 0o006).then(|| meta.gid())
    })
}

/// The first line of `ffprobe`'s answer as seconds, when it is a positive number.
fn parse_duration(output: &str) -> Option<f64> {
    output
        .lines()
        .next()
        .and_then(|line| line.trim().parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.0)
}

#[async_trait]
impl VideoTranscoder for FfmpegTranscoder {
    async fn acceleration(&self) -> Acceleration {
        self.picked().await.0
    }

    async fn duration(&self, path: &RelativePath) -> Result<Option<f64>, DomainError> {
        let file = self.open_video(path).await?;
        let mut command = self.command(FFPROBE, Acceleration::SOFTWARE);
        command
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "default=nw=1:nk=1",
                "-i",
                "fd:",
            ])
            .stdin(Stdio::from(file));
        let output = tokio::time::timeout(SHORT_CALL, command.output())
            .await
            .map_err(|_| DomainError::external(FFPROBE, "no answer in time"))?
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => DomainError::Unavailable(FFPROBE),
                _ => DomainError::external(FFPROBE, e),
            })?;
        Ok(parse_duration(&String::from_utf8_lossy(&output.stdout)))
    }

    async fn stream(&self, path: &RelativePath, start_seconds: u32) -> Result<ByteStream, DomainError> {
        let (acc, slots) = self.picked().await;
        let permit = tokio::time::timeout(SLOT_WAIT, slots.clone().acquire_owned())
            .await
            .map_err(|_| DomainError::RateLimited)?
            .map_err(|e| DomainError::external(FFMPEG, e))?;
        let file = self.open_video(path).await?;
        let mut command = self.command(FFMPEG, *acc);
        command
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .args(decoder::input_args(*acc))
            .args(["-ss", &start_seconds.to_string(), "-i", "fd:"])
            .args(["-map", "0:v:0", "-map", "0:a:0?", "-sn", "-dn"])
            .args(encoder::video_args(acc.encoder))
            .args(["-c:a", "aac", "-ac", "2", "-b:a", "160k"])
            .args([
                "-movflags",
                "frag_keyframe+empty_moov+default_base_moof",
                "-f",
                "mp4",
                "-",
            ])
            .stdin(Stdio::from(file));
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(FFMPEG),
            _ => DomainError::external(FFMPEG, e),
        })?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| DomainError::external(FFMPEG, "no output pipe"))?;
        Ok(ByteStream::new(ConversionStream::new(output, child, permit)))
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
