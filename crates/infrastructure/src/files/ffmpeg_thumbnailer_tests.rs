//! Tests with a stand-in `ffmpeg` script, plus one with the real program when it is installed.

use std::os::unix::fs::PermissionsExt;

use super::*;

/// A root with a video, a picture and a folder, and a stand-in `ffmpeg` that logs its
/// arguments; it prints a JPEG unless `-ss` is given and `short` is set (a sub-second video).
fn world(short: bool) -> (tempfile::TempDir, FfmpegThumbnailer) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("files");
    std::fs::create_dir_all(root.join("folder.mp4")).unwrap();
    std::fs::write(root.join("clip.mp4"), b"video").unwrap();
    std::fs::write(root.join("photo.jpg"), b"photo").unwrap();
    let script = dir.path().join("ffmpeg");
    let log = dir.path().join("runs");
    let skip = if short {
        r#"case "$*" in *-ss*) exit 0;; esac"#
    } else {
        ""
    };
    let body = format!(
        "#!/bin/sh\ncat >/dev/null\necho \"$*\" >> '{}'\n{skip}\nprintf '\\377\\330\\377fake'\n",
        log.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut thumbnailer = FfmpegThumbnailer::open(&root, dir.path().join("cache")).unwrap();
    thumbnailer.program = script;
    thumbnailer.as_nobody = false;
    (dir, thumbnailer)
}

fn runs(dir: &tempfile::TempDir) -> Vec<String> {
    std::fs::read_to_string(dir.path().join("runs"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn p(s: &str) -> RelativePath {
    RelativePath::parse(s).unwrap()
}

#[tokio::test]
async fn videos_seek_one_second_and_are_cached() {
    let (dir, thumbnailer) = world(false);
    let jpeg = thumbnailer
        .frame(&p("clip.mp4"), ThumbnailSource::Video)
        .await
        .unwrap();
    assert!(jpeg.starts_with(JPEG_SIGNATURE));
    thumbnailer
        .frame(&p("clip.mp4"), ThumbnailSource::Video)
        .await
        .unwrap();
    let runs = runs(&dir);
    assert_eq!(runs.len(), 1);
    assert!(runs[0].contains("-ss 1 -i fd:"), "{runs:?}");
}

#[tokio::test]
async fn short_videos_fall_back_to_the_first_frame_and_pictures_never_seek() {
    let (dir, thumbnailer) = world(true);
    thumbnailer
        .frame(&p("clip.mp4"), ThumbnailSource::Video)
        .await
        .unwrap();
    thumbnailer
        .frame(&p("photo.jpg"), ThumbnailSource::Image)
        .await
        .unwrap();
    let runs = runs(&dir);
    assert_eq!(runs.len(), 3);
    assert!(!runs[1].contains("-ss") && !runs[2].contains("-ss"), "{runs:?}");
}

#[tokio::test]
async fn refuses_folders_missing_files_and_pdfs() {
    let (_dir, thumbnailer) = world(false);
    assert!(matches!(
        thumbnailer.frame(&p("folder.mp4"), ThumbnailSource::Video).await,
        Err(DomainError::Invalid(_))
    ));
    assert!(matches!(
        thumbnailer.frame(&p("gone.mp4"), ThumbnailSource::Video).await,
        Err(DomainError::NotFound(_))
    ));
    assert!(matches!(
        thumbnailer.frame(&p("clip.mp4"), ThumbnailSource::Pdf).await,
        Err(DomainError::Invalid(_))
    ));
}

#[tokio::test]
async fn real_ffmpeg_draws_a_generated_video_when_installed() {
    let dir = tempfile::tempdir().unwrap();
    let video = dir.path().join("t.mp4");
    let made = std::process::Command::new(PROGRAM)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=2:size=320x180:rate=10",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&video)
        .status();
    if !made.is_ok_and(|s| s.success()) {
        return; // no ffmpeg here: the stand-in tests cover the logic
    }
    let mut thumbnailer = FfmpegThumbnailer::open(dir.path(), dir.path().join("cache")).unwrap();
    thumbnailer.as_nobody = false;
    let jpeg = thumbnailer
        .frame(&p("t.mp4"), ThumbnailSource::Video)
        .await
        .unwrap();
    assert!(jpeg.starts_with(JPEG_SIGNATURE));
}
