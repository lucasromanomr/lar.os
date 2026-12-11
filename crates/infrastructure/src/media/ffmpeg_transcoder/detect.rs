//! Picking what conversions run on, once, on first use. A hardware candidate counts only when
//! `ffmpeg` lists it, its device exists and a short test run as `nobody` succeeds; otherwise
//! the CPU is used and a warning is logged.

use std::path::Path;
use std::process::Stdio;

use lar_domain::media::{Acceleration, VideoDecoder, VideoEncoder};
use tokio::io::AsyncWriteExt;

use super::{FFMPEG, FfmpegTranscoder, SHORT_CALL, decoder, encoder};

/// Where Video4Linux devices describe themselves (the Pi's HEVC decoder is found by name).
pub(super) const V4L2_SYS: &str = "/sys/class/video4linux";

impl FfmpegTranscoder {
    pub(super) async fn detect(&self) -> Acceleration {
        let encoder = self.detect_encoder().await;
        let decoder = self.detect_decoder(encoder).await;
        Acceleration { decoder, encoder }
    }

    async fn listing(&self, flag: &str) -> Option<String> {
        let out = self
            .command(FFMPEG, Acceleration::SOFTWARE)
            .args(["-hide_banner", flag])
            .output()
            .await
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    async fn detect_encoder(&self) -> VideoEncoder {
        let Some(listing) = self.listing("-encoders").await else {
            return VideoEncoder::Software;
        };
        let candidate = encoder::pick(&listing, Path::exists);
        let acc = Acceleration {
            decoder: VideoDecoder::Software,
            encoder: candidate,
        };
        if candidate.is_hardware() && !self.test_run(acc).await {
            tracing::warn!(
                encoder = candidate.as_str(),
                "hardware encoder failed its test, using the CPU"
            );
            return VideoEncoder::Software;
        }
        candidate
    }

    async fn detect_decoder(&self, encoder: VideoEncoder) -> VideoDecoder {
        let Some(listing) = self.listing("-hwaccels").await else {
            return VideoDecoder::Software;
        };
        let sys = Path::new(V4L2_SYS);
        let candidate = decoder::pick(&listing, |d| decoder::device(d, sys).is_some_and(|p| p.exists()));
        if candidate.is_hardware()
            && !self
                .test_run(Acceleration {
                    decoder: candidate,
                    encoder,
                })
                .await
        {
            tracing::warn!(
                decoder = candidate.as_str(),
                "hardware decoder failed its test, using the CPU"
            );
            return VideoDecoder::Software;
        }
        candidate
    }

    /// Converts ten frames of a small H.264 sample with `acc`, as a real conversion would.
    /// Codecs the hardware cannot decode fall back to the CPU inside ffmpeg, so this checks
    /// that the devices open and the pipeline runs, which is what can break a stream.
    pub(super) async fn test_run(&self, acc: Acceleration) -> bool {
        let Some(sample) = self.sample().await else {
            return false;
        };
        let mut command = self.command(FFMPEG, acc);
        command
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .args(decoder::input_args(acc))
            .args(["-f", "matroska", "-i", "pipe:0", "-frames:v", "10"])
            .args(encoder::video_args(acc.encoder))
            .args(["-f", "null", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null());
        let Ok(mut child) = command.spawn() else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            // The sample is a few KB, smaller than a pipe's buffer, so this never blocks.
            let _ = stdin.write_all(&sample).await;
        }
        matches!(
            tokio::time::timeout(SHORT_CALL, child.wait()).await,
            Ok(Ok(status)) if status.success()
        )
    }

    /// Ten frames of a test pattern in H.264 (Matroska), made on the CPU.
    async fn sample(&self) -> Option<Vec<u8>> {
        let mut command = self.command(FFMPEG, Acceleration::SOFTWARE);
        command
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x240:rate=25",
                "-frames:v",
                "10",
            ])
            .args(["-c:v", "libx264", "-preset", "ultrafast", "-f", "matroska", "-"]);
        let out = tokio::time::timeout(SHORT_CALL, command.output())
            .await
            .ok()?
            .ok()?;
        (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
    }
}
