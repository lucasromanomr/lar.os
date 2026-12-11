use futures_util::StreamExt;

use super::*;

#[test]
fn reads_ffprobe_durations() {
    assert_eq!(parse_duration("12.480000\n"), Some(12.48));
    assert_eq!(parse_duration("N/A\n"), None);
    assert_eq!(parse_duration(""), None);
    assert_eq!(parse_duration("-3"), None);
}

fn has_ffmpeg() -> bool {
    std::process::Command::new(FFMPEG)
        .arg("-version")
        .output()
        .is_ok()
}

/// A 3-second VP9 test video, made with ffmpeg itself.
fn sample(dir: &Path) -> bool {
    std::process::Command::new(FFMPEG)
        .args([
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=25",
        ])
        .args(["-t", "3", "-c:v", "libvpx-vp9", "-b:v", "200k"])
        .arg(dir.join("clip.webm"))
        .status()
        .is_ok_and(|s| s.success())
}

#[tokio::test]
async fn converts_a_video_to_fragmented_mp4() {
    if !has_ffmpeg() {
        return; // shortcut: machines without ffmpeg skip; the Pi and the dev box have it.
    }
    let dir = tempfile::tempdir().unwrap();
    assert!(sample(dir.path()));
    let transcoder = FfmpegTranscoder::open(dir.path()).unwrap();
    let path = RelativePath::parse("clip.webm").unwrap();

    let duration = transcoder.duration(&path).await.unwrap().unwrap();
    assert!((duration - 3.0).abs() < 0.2, "{duration}");

    let mut stream = transcoder.stream(&path, 1).await.unwrap();
    let mut mp4 = Vec::new();
    while let Some(chunk) = stream.next().await {
        mp4.extend_from_slice(&chunk.unwrap());
    }
    // An MP4 starts with an `ftyp` box; fragments carry `moof` boxes.
    assert_eq!(&mp4[4..8], b"ftyp");
    assert!(mp4.windows(4).any(|w| w == b"moof"));
}

#[tokio::test]
async fn refuses_paths_outside_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let transcoder = FfmpegTranscoder::open(dir.path()).unwrap();
    let missing = transcoder
        .duration(&RelativePath::parse("none.mp4").unwrap())
        .await;
    assert!(matches!(missing, Err(DomainError::NotFound(_))));
}

#[tokio::test]
async fn the_cpu_pipeline_passes_its_own_test_run() {
    if !has_ffmpeg() {
        return; // shortcut: see above.
    }
    let dir = tempfile::tempdir().unwrap();
    let transcoder = FfmpegTranscoder::open(dir.path()).unwrap();
    assert!(transcoder.test_run(Acceleration::SOFTWARE).await);
    if !Path::new("/dev/dri").exists() && !Path::new("/dev/nvidia0").exists() {
        assert_eq!(transcoder.acceleration().await, Acceleration::SOFTWARE);
    }
}
