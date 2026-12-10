use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::files::ByteStream;
use lar_domain::settings::{
    ImageKind, MAX_WALLPAPER_BYTES, Settings, SettingsPatch, SettingsStore, Wallpaper, WallpaperStore,
};

use super::image_head::read_head;

/// Use case: store an image sent by the client as the wallpaper and select it.
///
/// The body is streamed straight to the store: only its first chunk is held,
/// to check that it is a JPEG, PNG or WebP image.
#[derive(Clone)]
pub struct UploadWallpaper {
    wallpapers: Arc<dyn WallpaperStore>,
    settings: Arc<dyn SettingsStore>,
}

impl std::fmt::Debug for UploadWallpaper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UploadWallpaper").finish_non_exhaustive()
    }
}

impl UploadWallpaper {
    pub fn new(wallpapers: Arc<dyn WallpaperStore>, settings: Arc<dyn SettingsStore>) -> Self {
        Self { wallpapers, settings }
    }

    pub async fn execute(&self, body: ByteStream) -> Result<Settings, DomainError> {
        let too_large = Arc::new(AtomicBool::new(false));
        let body = limit(body, MAX_WALLPAPER_BYTES, too_large.clone());
        let failed = |e: DomainError| {
            if too_large.load(Ordering::Relaxed) {
                DomainError::Invalid(format!(
                    "the wallpaper can have at most {} MB",
                    MAX_WALLPAPER_BYTES / (1024 * 1024)
                ))
            } else {
                e
            }
        };

        let (head, body) = read_head(body, ImageKind::HEAD_LEN)
            .await
            .map_err(|e| failed(DomainError::external("wallpaper upload", e)))?;
        if ImageKind::sniff(&head).is_none() {
            return Err(DomainError::Invalid(
                "the wallpaper must be a JPEG, PNG or WebP image".into(),
            ));
        }
        self.wallpapers.save(body).await.map_err(failed)?;
        self.settings
            .save(&SettingsPatch {
                wallpaper: Some(Wallpaper::Custom),
                ..SettingsPatch::default()
            })
            .await
    }
}

/// Passes `body` through, failing once more than `max` bytes went by, or when
/// the source itself reports it was cut for size. Either way `too_large` is set.
fn limit(body: ByteStream, max: u64, too_large: Arc<AtomicBool>) -> ByteStream {
    let mut seen: u64 = 0;
    ByteStream::new(body.map(move |chunk| {
        let chunk = chunk.inspect_err(|e| {
            if e.kind() == io::ErrorKind::FileTooLarge {
                too_large.store(true, Ordering::Relaxed);
            }
        })?;
        seen = seen.saturating_add(chunk.len() as u64);
        if seen > max {
            too_large.store(true, Ordering::Relaxed);
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "wallpaper too large"));
        }
        Ok(chunk)
    }))
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use futures_util::stream;

    use super::super::fakes::{MemorySettings, MemoryWallpaper};
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn body(parts: Vec<io::Result<Bytes>>) -> ByteStream {
        ByteStream::new(stream::iter(parts))
    }

    fn setup() -> (UploadWallpaper, Arc<MemoryWallpaper>, Arc<MemorySettings>) {
        let wallpapers = Arc::new(MemoryWallpaper::default());
        let settings = Arc::new(MemorySettings::default());
        (
            UploadWallpaper::new(wallpapers.clone(), settings.clone()),
            wallpapers,
            settings,
        )
    }

    #[tokio::test]
    async fn stores_the_image_and_selects_it() {
        let (upload, wallpapers, settings) = setup();
        let parts = vec![
            Ok(Bytes::from_static(&PNG[..4])),
            Ok(Bytes::from_static(&PNG[4..])),
            Ok(Bytes::from_static(b"rest")),
        ];
        let saved = upload.execute(body(parts)).await.unwrap();
        assert_eq!(saved.wallpaper, Wallpaper::Custom);
        assert_eq!(settings.current().wallpaper, Wallpaper::Custom);
        assert_eq!(wallpapers.stored().unwrap(), [PNG, b"rest"].concat());
    }

    #[tokio::test]
    async fn refuses_what_is_not_an_image() {
        let (upload, wallpapers, settings) = setup();
        for bad in [&b"<svg onload=alert(1)>"[..], b"", b"GIF89a\0\0\0\0\0\0"] {
            let err = upload
                .execute(body(vec![Ok(Bytes::copy_from_slice(bad))]))
                .await
                .unwrap_err();
            assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        }
        assert!(wallpapers.stored().is_none());
        assert_eq!(settings.saves(), 0);
    }

    #[tokio::test]
    async fn refuses_images_over_the_limit_without_storing_them() {
        let (upload, wallpapers, settings) = setup();
        let chunk = Bytes::from(vec![0u8; 1024 * 1024]);
        let mut parts = vec![Ok(Bytes::from_static(PNG))];
        // 21 MiB in 1 MiB chunks: never all in memory at once in the real store.
        parts.extend((0..21).map(|_| Ok(chunk.clone())));
        let err = upload.execute(body(parts)).await.unwrap_err();
        let DomainError::Invalid(msg) = err else {
            panic!("expected Invalid, got {err:?}");
        };
        assert!(msg.contains("20 MB"), "{msg}");
        assert!(wallpapers.stored().is_none());
        assert_eq!(settings.saves(), 0);
    }

    #[tokio::test]
    async fn exactly_the_limit_is_fine() {
        let (upload, wallpapers, _) = setup();
        let rest = MAX_WALLPAPER_BYTES as usize - PNG.len();
        let parts = vec![Ok(Bytes::from_static(PNG)), Ok(Bytes::from(vec![0u8; rest]))];
        upload.execute(body(parts)).await.unwrap();
        assert_eq!(wallpapers.stored().unwrap().len() as u64, MAX_WALLPAPER_BYTES);
    }

    #[tokio::test]
    async fn a_source_cut_for_size_reads_as_too_large() {
        let (upload, _, _) = setup();
        let parts = vec![
            Ok(Bytes::from_static(PNG)),
            Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "length limit exceeded",
            )),
        ];
        let err = upload.execute(body(parts)).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
    }

    #[tokio::test]
    async fn a_broken_connection_is_not_a_validation_error() {
        let (upload, wallpapers, settings) = setup();
        let parts = vec![
            Ok(Bytes::from_static(PNG)),
            Err(io::Error::other("connection reset")),
        ];
        let err = upload.execute(body(parts)).await.unwrap_err();
        assert!(matches!(err, DomainError::External { .. }), "{err:?}");
        assert!(wallpapers.stored().is_none());
        assert_eq!(settings.saves(), 0);
    }
}
