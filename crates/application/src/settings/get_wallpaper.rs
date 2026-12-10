use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::ByteStream;
use lar_domain::settings::{ImageKind, SettingsStore, Wallpaper, WallpaperStore};

use super::image_head::read_head;

/// Use case: the uploaded wallpaper, streamed, with its image type.
/// `NotFound` while a built-in wallpaper is selected.
#[derive(Clone)]
pub struct GetWallpaper {
    settings: Arc<dyn SettingsStore>,
    wallpapers: Arc<dyn WallpaperStore>,
}

impl std::fmt::Debug for GetWallpaper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetWallpaper").finish_non_exhaustive()
    }
}

impl GetWallpaper {
    pub fn new(settings: Arc<dyn SettingsStore>, wallpapers: Arc<dyn WallpaperStore>) -> Self {
        Self { settings, wallpapers }
    }

    pub async fn execute(&self) -> Result<(ImageKind, ByteStream), DomainError> {
        if self.settings.load().await?.wallpaper != Wallpaper::Custom {
            return Err(DomainError::NotFound("custom wallpaper".into()));
        }
        let body = self.wallpapers.open().await?;
        let (head, body) = read_head(body, ImageKind::HEAD_LEN)
            .await
            .map_err(|e| DomainError::external("wallpaper", e))?;
        // Only checked images are ever stored; anything else means the file was changed behind our back.
        let kind = ImageKind::sniff(&head)
            .ok_or_else(|| DomainError::external("wallpaper", "stored file is not a known image"))?;
        Ok((kind, body))
    }
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;
    use lar_domain::settings::SettingsPatch;

    use super::super::fakes::{MemorySettings, MemoryWallpaper};
    use super::*;

    const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0\0\x10JFIF\0\x01\x01";

    async fn with(
        wallpaper: Wallpaper,
        stored: Option<&[u8]>,
    ) -> Result<(ImageKind, ByteStream), DomainError> {
        let settings = Arc::new(MemorySettings::default());
        settings.save_now(SettingsPatch {
            wallpaper: Some(wallpaper),
            ..SettingsPatch::default()
        });
        let wallpapers = Arc::new(MemoryWallpaper::default());
        if let Some(bytes) = stored {
            wallpapers.put(bytes);
        }
        GetWallpaper::new(settings, wallpapers).execute().await
    }

    #[tokio::test]
    async fn streams_the_custom_image_with_its_type() {
        let (kind, body) = with(Wallpaper::Custom, Some(JPEG)).await.unwrap();
        assert_eq!(kind, ImageKind::Jpeg);
        let bytes: Vec<u8> = body.map(|c| c.unwrap().to_vec()).concat().await;
        assert_eq!(bytes, JPEG);
    }

    #[tokio::test]
    async fn builtin_selected_is_not_found() {
        let err = with(Wallpaper::default(), Some(JPEG)).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
    }

    #[tokio::test]
    async fn custom_selected_but_file_gone_is_not_found() {
        let err = with(Wallpaper::Custom, None).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
    }

    #[tokio::test]
    async fn a_tampered_file_is_an_error() {
        let err = with(Wallpaper::Custom, Some(b"<html>")).await.unwrap_err();
        assert!(matches!(err, DomainError::External { .. }), "{err:?}");
    }
}
