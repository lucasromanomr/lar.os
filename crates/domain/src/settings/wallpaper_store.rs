use async_trait::async_trait;

use crate::DomainError;
use crate::files::ByteStream;

/// Port: the single uploaded wallpaper image.
#[async_trait]
pub trait WallpaperStore: Send + Sync {
    /// Replaces the image with `body`, all or nothing: if the stream fails,
    /// the previous image (or its absence) stays as it was.
    async fn save(&self, body: ByteStream) -> Result<(), DomainError>;
    /// The stored image, streamed. `NotFound` if none was uploaded.
    async fn open(&self) -> Result<ByteStream, DomainError>;
    async fn exists(&self) -> Result<bool, DomainError>;
}
