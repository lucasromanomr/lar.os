//! Choosing the H.264 encoder and the `ffmpeg` arguments for it. Pure, so it is tested without
//! a GPU.

use std::path::Path;

use lar_domain::media::VideoEncoder;

/// Hardware encoders in order of preference, with the `ffmpeg` encoder name and the device
/// that must exist for it to work.
const HARDWARE: &[(VideoEncoder, &str, &str)] = &[
    (VideoEncoder::Nvenc, "h264_nvenc", "/dev/nvidia0"),
    (VideoEncoder::Vaapi, "h264_vaapi", "/dev/dri/renderD128"),
    (VideoEncoder::V4l2m2m, "h264_v4l2m2m", "/dev/video11"),
];

/// First hardware encoder that `ffmpeg -encoders` lists and whose device exists, else the
/// CPU. A listed encoder alone means nothing: Debian's ffmpeg lists all of them everywhere.
pub(super) fn pick(encoders_listing: &str, has_device: impl Fn(&Path) -> bool) -> VideoEncoder {
    HARDWARE
        .iter()
        .find(|(_, name, device)| lists(encoders_listing, name) && has_device(Path::new(device)))
        .map_or(VideoEncoder::Software, |(encoder, _, _)| *encoder)
}

fn lists(listing: &str, name: &str) -> bool {
    listing
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(name))
}

/// The device file a hardware encoder opens.
pub(super) fn device(encoder: VideoEncoder) -> Option<&'static Path> {
    HARDWARE
        .iter()
        .find(|(e, _, _)| *e == encoder)
        .map(|(_, _, device)| Path::new(*device))
}

/// Arguments that go before the input.
pub(super) fn input_args(encoder: VideoEncoder) -> Vec<&'static str> {
    match encoder {
        VideoEncoder::Vaapi => vec!["-vaapi_device", "/dev/dri/renderD128"],
        _ => Vec::new(),
    }
}

/// Tallest output: the CPU of a Pi keeps up with 720p, a GPU with 1080p.
pub(super) fn max_height(encoder: VideoEncoder) -> u32 {
    if encoder.is_hardware() { 1080 } else { 720 }
}

/// Video filter and encoder arguments. Keyframes every 2 seconds (at 25 fps) so the
/// fragmented MP4 starts flowing right away.
pub(super) fn video_args(encoder: VideoEncoder) -> Vec<String> {
    let h = max_height(encoder);
    // `\,` keeps the comma inside min() from splitting the filter graph.
    let scale = format!("scale=-2:trunc(min({h}\\,ih)/2)*2");
    let (filter, codec): (String, &[&str]) = match encoder {
        VideoEncoder::Software => (
            format!("{scale},format=yuv420p"),
            &["-c:v", "libx264", "-preset", "veryfast", "-crf", "23"],
        ),
        VideoEncoder::Vaapi => (
            format!("{scale},format=nv12,hwupload"),
            &["-c:v", "h264_vaapi", "-qp", "24"],
        ),
        VideoEncoder::Nvenc => (
            format!("{scale},format=yuv420p"),
            &["-c:v", "h264_nvenc", "-preset", "p4", "-cq", "23"],
        ),
        VideoEncoder::V4l2m2m => (
            format!("{scale},format=yuv420p"),
            &["-c:v", "h264_v4l2m2m", "-b:v", "6M"],
        ),
    };
    let mut args = vec!["-vf".to_owned(), filter];
    args.extend(codec.iter().map(|s| (*s).to_owned()));
    args.extend(["-g", "50"].map(str::to_owned));
    args
}

/// Conversions at the same time: one keeps a Pi's CPU usable, a GPU takes two.
pub(super) fn parallel(encoder: VideoEncoder) -> usize {
    if encoder.is_hardware() { 2 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEBIAN: &str = " V....D libx264              libx264 H.264\n \
        V....D h264_nvenc           NVIDIA NVENC H.264 encoder\n \
        V....D h264_vaapi           H.264/AVC (VAAPI)\n \
        V..... h264_v4l2m2m         V4L2 mem2mem H.264 encoder wrapper\n";

    #[test]
    fn a_listed_encoder_needs_its_device() {
        assert_eq!(pick(DEBIAN, |_| false), VideoEncoder::Software);
        let only_dri = |p: &Path| p.starts_with("/dev/dri");
        assert_eq!(pick(DEBIAN, only_dri), VideoEncoder::Vaapi);
        assert_eq!(pick(DEBIAN, |_| true), VideoEncoder::Nvenc);
    }

    #[test]
    fn a_device_without_the_encoder_is_not_enough() {
        assert_eq!(pick(" V....D libx264  x\n", |_| true), VideoEncoder::Software);
        // A description mentioning the name is not the name column.
        assert_eq!(
            pick(" V..... other   uses h264_vaapi\n", |_| true),
            VideoEncoder::Software
        );
    }

    #[test]
    fn the_cpu_is_capped_at_720p_and_a_gpu_at_1080p() {
        let cpu = video_args(VideoEncoder::Software);
        assert!(cpu[1].contains("min(720\\,ih)"));
        assert!(cpu.contains(&"libx264".to_owned()));
        let gpu = video_args(VideoEncoder::Vaapi);
        assert!(gpu[1].ends_with("hwupload") && gpu[1].contains("1080"));
        assert_eq!(input_args(VideoEncoder::Vaapi).len(), 2);
        assert!(input_args(VideoEncoder::Nvenc).is_empty());
    }

    #[test]
    fn devices_and_parallelism_follow_the_encoder() {
        assert_eq!(device(VideoEncoder::Software), None);
        assert_eq!(device(VideoEncoder::V4l2m2m), Some(Path::new("/dev/video11")));
        assert_eq!(parallel(VideoEncoder::Software), 1);
        assert_eq!(parallel(VideoEncoder::Nvenc), 2);
    }
}
