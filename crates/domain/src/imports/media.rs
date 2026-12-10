/// Extensions of photos and videos from cameras and phones, lower case.
const MEDIA: &[&str] = &[
    // photos
    "jpg", "jpeg", "heic", "heif", "png", "gif", "webp", "tif", "tiff", "avif", // raw photos
    "dng", "raw", "cr2", "cr3", "nef", "nrw", "arw", "srf", "sr2", "orf", "rw2", "raf", "pef", "srw", "x3f",
    // videos
    "mp4", "mov", "m4v", "avi", "mts", "m2ts", "3gp", "mkv", "insv", "lrv",
];

/// Whether `name` looks like a photo or a video, by its extension (any case).
pub fn is_media(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && MEDIA.iter().any(|m| m.eq_ignore_ascii_case(ext)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_and_videos_in_any_case() {
        for name in [
            "IMG_0001.JPG",
            "a.heic",
            "DSC.ARW",
            "clip.MOV",
            "x.tar.mp4",
            "R.dng",
        ] {
            assert!(is_media(name), "{name}");
        }
        for name in ["notes.txt", "jpg", ".jpg", "a.jpg.bak", "Makefile", "a."] {
            assert!(!is_media(name), "{name}");
        }
    }
}
