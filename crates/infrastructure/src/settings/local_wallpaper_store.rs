use std::path::PathBuf;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::ByteStream;
use lar_domain::settings::WallpaperStore;
use tokio::io::AsyncWriteExt;
use tokio_util::io::{ReaderStream, StreamReader};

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

        let target = self.path();
        tokio::task::spawn_blocking(move || temp.persist(target))
            .await
            .map_err(|e| DomainError::external("wallpaper", e))?
            .map_err(|e| io(e.error))?;
        Ok(())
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

    #[tokio::test]
    async fn saves_replaces_and_streams_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalWallpaperStore::new(dir.path().join("wallpaper"));
        assert!(!store.exists().await.unwrap());
        assert!(matches!(store.open().await, Err(DomainError::NotFound(_))));

        store
            .save(body(vec![Ok(Bytes::from("first ")), Ok(Bytes::from("image"))]))
            .await
            .unwrap();
        assert!(store.exists().await.unwrap());
        assert_eq!(read(&store).await, b"first image");

        store.save(body(vec![Ok(Bytes::from("second"))])).await.unwrap();
        assert_eq!(read(&store).await, b"second");
        assert_eq!(names(&dir.path().join("wallpaper")), ["custom"]);
    }

    #[tokio::test]
    async fn a_failed_upload_keeps_the_old_image_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalWallpaperStore::new(dir.path());
        store.save(body(vec![Ok(Bytes::from("old"))])).await.unwrap();
        let broken = body(vec![
            Ok(Bytes::from("half")),
            Err(std::io::Error::other("connection reset")),
        ]);
        assert!(store.save(broken).await.is_err());
        assert_eq!(read(&store).await, b"old");
        assert_eq!(names(dir.path()), ["custom"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_uploads_never_mix_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(LocalWallpaperStore::new(dir.path()));
        let tasks: Vec<_> = (0u8..8)
            .map(|n| {
                let store = store.clone();
                // 64 chunks of 16 KiB, all bytes equal to `n`, yielding between chunks.
                let chunks = stream::iter(0..64).then(move |_| async move {
                    tokio::task::yield_now().await;
                    Ok(Bytes::from(vec![n; 16 * 1024]))
                });
                tokio::spawn(async move { store.save(ByteStream::new(chunks)).await })
            })
            .collect();
        for t in tasks {
            t.await.unwrap().unwrap();
        }
        let image = read(&store).await;
        assert_eq!(image.len(), 64 * 16 * 1024);
        assert!(
            image.iter().all(|b| *b == image[0]),
            "bytes from several uploads mixed"
        );
        assert_eq!(names(dir.path()), ["custom"]);
    }
}
