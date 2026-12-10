use std::path::PathBuf;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::ByteStream;
use lar_domain::settings::WallpaperStore;
use tokio::io::AsyncWriteExt;
use tokio_util::io::{ReaderStream, StreamReader};

use super::image_check::check_image;

const CHUNK: usize = 64 * 1024;

/// The uploaded wallpaper as `<dir>/custom` (production: `/var/lib/lar/wallpaper/custom`).
#[derive(Debug, Clone)]
pub struct LocalWallpaperStore {
    dir: PathBuf,
}

impl LocalWallpaperStore {
    /// The folder is created on the first upload.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self) -> PathBuf {
        self.dir.join("custom")
    }
}

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("wallpaper", e)
}

#[async_trait]
impl WallpaperStore for LocalWallpaperStore {
    async fn save(&self, body: ByteStream) -> Result<(), DomainError> {
        tokio::fs::create_dir_all(&self.dir).await.map_err(io)?;
        // Each upload writes its own uniquely named temp file in the same folder,
        // then renames it over `custom` in one step: concurrent uploads never mix
        // bytes, readers see the old or the new image whole, and a failed upload
        // leaves nothing behind (the temp file deletes itself when dropped).
        let dir = self.dir.clone();
        let temp =
            tokio::task::spawn_blocking(move || tempfile::Builder::new().prefix(".upload-").tempfile_in(dir))
                .await
                .map_err(|e| DomainError::external("wallpaper", e))?
                .map_err(io)?;
        let mut file = tokio::fs::File::from_std(temp.as_file().try_clone().map_err(io)?);
        let mut reader = StreamReader::new(body);
        tokio::io::copy(&mut reader, &mut file)
            .await
            .map_err(|e| DomainError::external("wallpaper upload", e))?;
        file.flush().await.map_err(io)?;
        file.sync_all().await.map_err(io)?;
        drop(file);

        // Only a whole image that decodes replaces the current one.
        let target = self.path();
        tokio::task::spawn_blocking(move || {
            check_image(temp.path())?;
            temp.persist(target).map(drop).map_err(|e| io(e.error))
        })
        .await
        .map_err(|e| DomainError::external("wallpaper", e))?
    }

    async fn open(&self) -> Result<ByteStream, DomainError> {
        match tokio::fs::File::open(self.path()).await {
            Ok(file) => Ok(ByteStream::new(ReaderStream::with_capacity(file, CHUNK))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(DomainError::NotFound("custom wallpaper".into()))
            }
            Err(e) => Err(io(e)),
        }
    }

    async fn exists(&self) -> Result<bool, DomainError> {
        tokio::fs::try_exists(self.path()).await.map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bytes::Bytes;
    use futures_util::{StreamExt, stream};
    use image::ImageFormat;

    use super::super::image_check::tests::encoded;
    use super::*;

    fn body(parts: Vec<std::io::Result<Bytes>>) -> ByteStream {
        ByteStream::new(stream::iter(parts))
    }

    async fn read(store: &LocalWallpaperStore) -> Vec<u8> {
        store
            .open()
            .await
            .unwrap()
            .map(|c| c.unwrap().to_vec())
            .concat()
            .await
    }

    fn names(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// A distinct, whole PNG for each `n`.
    fn image(n: u32) -> Vec<u8> {
        encoded(ImageFormat::Png, 64 + n, 48)
    }

    /// `bytes` in chunks of `size`, as a client upload arrives.
    fn chunked(bytes: &[u8], size: usize) -> ByteStream {
        body(
            bytes
                .chunks(size)
                .map(|c| Ok(Bytes::copy_from_slice(c)))
                .collect(),
        )
    }

    #[tokio::test]
    async fn saves_replaces_and_streams_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalWallpaperStore::new(dir.path().join("wallpaper"));
        assert!(!store.exists().await.unwrap());
        assert!(matches!(store.open().await, Err(DomainError::NotFound(_))));

        let first = encoded(ImageFormat::Jpeg, 64, 48);
        store.save(chunked(&first, 100)).await.unwrap();
        assert!(store.exists().await.unwrap());
        assert_eq!(read(&store).await, first);

        let second = encoded(ImageFormat::WebP, 64, 48);
        store.save(chunked(&second, 1 << 20)).await.unwrap();
        assert_eq!(read(&store).await, second);
        assert_eq!(names(&dir.path().join("wallpaper")), ["custom"]);
    }

    #[tokio::test]
    async fn a_failed_upload_keeps_the_old_image_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalWallpaperStore::new(dir.path());
        store.save(chunked(&image(0), 1 << 20)).await.unwrap();
        let broken = body(vec![
            Ok(Bytes::from("half")),
            Err(std::io::Error::other("connection reset")),
        ]);
        assert!(store.save(broken).await.is_err());
        assert_eq!(read(&store).await, image(0));
        assert_eq!(names(dir.path()), ["custom"]);
    }

    #[tokio::test]
    async fn a_truncated_image_keeps_the_old_one_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalWallpaperStore::new(dir.path());
        store.save(chunked(&image(0), 1 << 20)).await.unwrap();
        let whole = image(1);
        let err = store
            .save(chunked(&whole[..whole.len() / 2], 100))
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                DomainError::Rule {
                    code: "wallpaper_unreadable",
                    ..
                }
            ),
            "{err:?}"
        );
        assert_eq!(read(&store).await, image(0));
        assert_eq!(names(dir.path()), ["custom"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_uploads_never_mix_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(LocalWallpaperStore::new(dir.path()));
        let images: Vec<Vec<u8>> = (0..8).map(image).collect();
        let tasks: Vec<_> = images
            .iter()
            .map(|img| {
                let store = store.clone();
                // Small chunks, yielding between them, so the uploads interleave.
                let chunks: Vec<Bytes> = img.chunks(512).map(Bytes::copy_from_slice).collect();
                let chunks = stream::iter(chunks).then(|c| async move {
                    tokio::task::yield_now().await;
                    Ok(c)
                });
                tokio::spawn(async move { store.save(ByteStream::new(chunks)).await })
            })
            .collect();
        for t in tasks {
            t.await.unwrap().unwrap();
        }
        let stored = read(&store).await;
        assert!(images.contains(&stored), "bytes from several uploads mixed");
        assert_eq!(names(dir.path()), ["custom"]);
    }
}
