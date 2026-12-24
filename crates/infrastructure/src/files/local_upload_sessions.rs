//! Unfinished resumable uploads on disk. `<data dir>/uploads/<scope>-<id>.json` says where the file
//! goes and how big it is; `<scope>-<id>.part` holds the bytes so far (its length is the offset), in a
//! private folder of the destination's disk, or beside the `.json` when that is the system disk.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::disk_folder::{SYSTEM_RESERVE, UPLOADS, ensure_room, is_fuse, on_disk_of};
use super::jail::{Jail, disk_full};
use async_trait::async_trait;
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::files::{
    ByteStream, FileName, RelativePath, UploadId, UploadSession, UploadSessions, UploadTarget,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;

/// Uploads left alone this long are deleted the next time one starts.
const EXPIRES_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Serialize, Deserialize)]
struct Meta {
    dir: String,
    name: String,
    size: u64,
    overwrite: bool,
    /// Where the bytes are; missing in uploads started by older versions, which kept them here.
    #[serde(default)]
    part: Option<PathBuf>,
}

/// Stores unfinished uploads in private folders of LarOS.
#[derive(Debug, Clone)]
pub struct LocalUploadSessions {
    dir: PathBuf,
    scope: String,
    /// The files root and the folder in it that targets are relative to. Without it every
    /// upload waits in `dir`.
    files: Option<(Jail, RelativePath)>,
    /// Uploads receiving a part right now: a second part at the same time would interleave bytes.
    busy: Arc<Mutex<HashSet<String>>>,
}

/// Marks an upload busy for as long as it lives.
struct BusyGuard(Arc<Mutex<HashSet<String>>>, String);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
    }
}

fn io(context: &str, error: std::io::Error) -> DomainError {
    match error.kind() {
        ErrorKind::NotFound => DomainError::NotFound(format!("upload {context}")),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => disk_full(),
        _ => DomainError::external("uploads", error),
    }
}

impl LocalUploadSessions {
    /// Creates the folder (owner-only). Blocking: call at start-up.
    pub fn open(dir: &Path) -> Result<Self, DomainError> {
        std::fs::create_dir_all(dir).map_err(|e| DomainError::external("uploads", e))?;
        Ok(Self {
            dir: dir.to_path_buf(),
            scope: "owner".to_owned(),
            files: None,
            busy: Arc::default(),
        })
    }

    /// Keeps the bytes of an upload on the disk it goes to, below `files_root`. Blocking: call at
    /// start-up.
    pub fn on_disks_of(self, files_root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            files: Some((Jail::open(files_root)?, RelativePath::root())),
            ..self
        })
    }

    /// A member's resumable data stays with its original root and grant. The flat
    /// storage directory lets the same expiry pass clean up revoked views too.
    pub fn for_member(&self, user: i64, grant: Option<i64>, root: &RelativePath) -> Self {
        let view = format!("{user}:{grant:?}:{}", root.as_str());
        Self {
            scope: Sha256::digest(view.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            files: self.files.as_ref().map(|(jail, _)| (jail.clone(), root.clone())),
            ..self.clone()
        }
    }

    fn key(&self, id: &UploadId) -> String {
        format!("{}-{}", self.scope, id.as_str())
    }

    fn meta_path(&self, id: &UploadId) -> PathBuf {
        self.dir.join(format!("{}.json", self.key(id)))
    }

    async fn meta(&self, id: &UploadId) -> Result<Meta, DomainError> {
        let json = tokio::fs::read(self.meta_path(id))
            .await
            .map_err(|e| io(id.as_str(), e))?;
        serde_json::from_slice(&json).map_err(|e| DomainError::external("uploads", e))
    }

    fn part_path(&self, id: &UploadId, meta: &Meta) -> PathBuf {
        meta.part
            .clone()
            .unwrap_or_else(|| self.dir.join(format!("{}.part", self.key(id))))
    }

    /// The folder for the bytes of an upload to `target`, once it has room for them.
    async fn folder_for(&self, target: &UploadTarget) -> Result<PathBuf, DomainError> {
        let own = self.dir.clone();
        let size = target.size;
        let to = match &self.files {
            Some((jail, view)) => Some((
                jail.root().to_owned(),
                jail.real_dir(&view.join(&target.dir)).await?,
            )),
            None => None,
        };
        tokio::task::spawn_blocking(move || {
            // Parts are appended, which cloud drives cannot do.
            let beside = to
                .filter(|(_, dir)| !is_fuse(dir))
                .and_then(|(root, dir)| on_disk_of(&root, &dir, &own, UPLOADS).ok().flatten());
            match beside {
                Some(folder) => ensure_room(&folder, size, 0).map(|()| folder),
                None => ensure_room(&own, size, SYSTEM_RESERVE).map(|()| own),
            }
        })
        .await
        .map_err(|e| DomainError::external("uploads", e))?
        .map_err(|e| io("folder", e))
    }

    fn claim(&self, id: &UploadId) -> Result<BusyGuard, DomainError> {
        let mut busy = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        let key = self.key(id);
        if !busy.insert(key.clone()) {
            return Err(DomainError::conflict(
                "upload_busy",
                "a part of this upload is still arriving",
            ));
        }
        Ok(BusyGuard(self.busy.clone(), key))
    }

    /// Deletes from `folder` the bytes nobody added to for a day, and the descriptions left
    /// without bytes. The `.json` never changes, so its own age says nothing about an upload.
    async fn expire(&self, folder: &Path) {
        let Ok(mut entries) = tokio::fs::read_dir(folder).await else {
            return;
        };
        let cutoff = SystemTime::now() - EXPIRES_AFTER;
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let old = entry
                .metadata()
                .await
                .and_then(|m| m.modified())
                .is_ok_and(|t| t < cutoff);
            if old && !has_bytes(&path).await {
                let _ = tokio::fs::remove_file(path).await;
            }
        }
    }
}

/// Whether `path` describes an upload whose bytes are still there.
async fn has_bytes(path: &Path) -> bool {
    if path.extension().is_none_or(|ext| ext != "json") {
        return false;
    }
    let part = match tokio::fs::read(path)
        .await
        .map(|json| serde_json::from_slice::<Meta>(&json))
    {
        Ok(Ok(meta)) => meta.part.unwrap_or_else(|| path.with_extension("part")),
        _ => return false,
    };
    tokio::fs::try_exists(part).await.unwrap_or(true)
}

#[async_trait]
impl UploadSessions for LocalUploadSessions {
    async fn create(&self, target: UploadTarget) -> Result<UploadSession, DomainError> {
        let folder = self.folder_for(&target).await?;
        self.expire(&folder).await;
        self.expire(&self.dir).await;
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|e| DomainError::external("random source", e))?;
        let id = UploadId::parse(&bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())?;
        let part = folder.join(format!("{}.part", self.key(&id)));
        let meta = Meta {
            dir: target.dir.to_string(),
            name: target.name.as_str().to_owned(),
            size: target.size,
            overwrite: target.overwrite,
            part: Some(part.clone()),
        };
        let json = serde_json::to_vec(&meta).map_err(|e| DomainError::external("uploads", e))?;
        tokio::fs::File::create(part).await.map_err(|e| io("part", e))?;
        tokio::fs::write(self.meta_path(&id), json)
            .await
            .map_err(|e| io("meta", e))?;
        Ok(UploadSession {
            id,
            target,
            received: 0,
        })
    }

    async fn get(&self, id: &UploadId) -> Result<UploadSession, DomainError> {
        let meta = self.meta(id).await?;
        let received = tokio::fs::metadata(self.part_path(id, &meta))
            .await
            .map_err(|e| io(id.as_str(), e))?
            .len();
        let target = UploadTarget {
            dir: RelativePath::parse(&meta.dir)?,
            name: FileName::parse(&meta.name)?,
            size: meta.size,
            overwrite: meta.overwrite,
        };
        Ok(UploadSession {
            id: id.clone(),
            target,
            received,
        })
    }

    async fn append(
        &self,
        id: &UploadId,
        offset: u64,
        mut body: ByteStream,
    ) -> Result<UploadSession, DomainError> {
        let _guard = self.claim(id)?;
        let mut session = self.get(id).await?;
        if offset != session.received {
            return Err(DomainError::conflict(
                "upload_offset",
                format!("expected offset {}", session.received),
            ));
        }
        let path = self.part_path(id, &self.meta(id).await?);
        let mut file = tokio::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .await
            .map_err(|e| io("part", e))?;
        // Bytes that made it before a dropped connection are kept: that is what makes it resumable.
        let mut failure = None;
        while let Some(chunk) = body.next().await {
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(e) => {
                    failure = Some(DomainError::external("upload", e));
                    break;
                }
            };
            if session.received + chunk.len() as u64 > session.target.size {
                file.set_len(offset).await.map_err(|e| io("part", e))?;
                return Err(DomainError::invalid(
                    "upload_too_large",
                    "the part goes past the announced size",
                ));
            }
            file.write_all(&chunk).await.map_err(|e| io("part", e))?;
            session.received += chunk.len() as u64;
        }
        file.sync_data().await.map_err(|e| io("part", e))?;
        failure.map_or(Ok(session), Err)
    }

    async fn read(&self, id: &UploadId) -> Result<ByteStream, DomainError> {
        let file = tokio::fs::File::open(self.part_path(id, &self.meta(id).await?))
            .await
            .map_err(|e| io(id.as_str(), e))?;
        Ok(ByteStream::new(ReaderStream::new(file)))
    }

    async fn staged(&self, id: &UploadId) -> Option<PathBuf> {
        Some(self.part_path(id, &self.meta(id).await.ok()?))
    }

    async fn remove(&self, id: &UploadId) -> Result<(), DomainError> {
        let meta = match self.meta(id).await {
            Err(DomainError::NotFound(_)) => return Ok(()),
            other => other?,
        };
        for path in [self.part_path(id, &meta), self.meta_path(id)] {
            match tokio::fs::remove_file(path).await {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(io(id.as_str(), e)),
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "upload_scope_tests.rs"]
mod scope_tests;

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use futures_util::stream;

    use super::*;

    fn part(chunks: Vec<std::io::Result<Bytes>>) -> ByteStream {
        ByteStream::new(stream::iter(chunks))
    }

    async fn collect(body: ByteStream) -> Vec<u8> {
        body.map(|c| c.unwrap().to_vec())
            .collect::<Vec<_>>()
            .await
            .concat()
    }

    #[tokio::test]
    async fn keeps_what_arrived_before_a_drop_and_resumes_from_there() {
        let dir = tempfile::tempdir().unwrap();
        let sessions = LocalUploadSessions::open(dir.path()).unwrap();
        let target = UploadTarget {
            dir: RelativePath::parse("docs").unwrap(),
            name: FileName::parse("a.bin").unwrap(),
            size: 8,
            overwrite: false,
        };
        let id = sessions.create(target.clone()).await.unwrap().id;

        let dropped = part(vec![
            Ok(Bytes::from_static(b"abc")),
            Err(std::io::Error::other("connection reset")),
        ]);
        assert!(sessions.append(&id, 0, dropped).await.is_err());
        let now = sessions.get(&id).await.unwrap();
        assert_eq!((now.received, now.target), (3, target));

        assert!(matches!(
            sessions
                .append(&id, 0, part(vec![Ok(Bytes::from_static(b"x"))]))
                .await,
            Err(DomainError::Rule { .. })
        ));
        let too_long = part(vec![
            Ok(Bytes::from_static(b"de")),
            Ok(Bytes::from_static(b"fghijk")),
        ]);
        assert!(matches!(
            sessions.append(&id, 3, too_long).await,
            Err(DomainError::Rule { .. })
        ));
        assert_eq!(
            sessions.get(&id).await.unwrap().received,
            3,
            "a refused part is dropped whole"
        );

        let rest = sessions
            .append(&id, 3, part(vec![Ok(Bytes::from_static(b"defgh"))]))
            .await
            .unwrap();
        assert!(rest.is_complete());
        assert_eq!(collect(sessions.read(&id).await.unwrap()).await, b"abcdefgh");

        sessions.remove(&id).await.unwrap();
        sessions.remove(&id).await.unwrap();
        assert!(matches!(sessions.get(&id).await, Err(DomainError::NotFound(_))));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    fn target(size: u64) -> UploadTarget {
        UploadTarget {
            dir: RelativePath::root(),
            name: FileName::parse("a.bin").unwrap(),
            size,
            overwrite: false,
        }
    }

    fn age(path: &Path, hours: u64) {
        let at = SystemTime::now() - Duration::from_secs(hours * 60 * 60);
        std::fs::File::open(path).unwrap().set_modified(at).unwrap();
    }

    #[tokio::test]
    async fn an_upload_still_receiving_after_a_day_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let sessions = LocalUploadSessions::open(dir.path()).unwrap();
        let slow = sessions.create(target(8)).await.unwrap().id;
        let left = sessions.create(target(8)).await.unwrap().id;
        for id in [&slow, &left] {
            age(&sessions.meta_path(id), 48);
        }
        age(&sessions.staged(&left).await.unwrap(), 48);

        sessions.create(target(1)).await.unwrap();
        assert!(sessions.get(&slow).await.is_ok());
        assert!(matches!(sessions.get(&left).await, Err(DomainError::NotFound(_))));
    }

    #[tokio::test]
    async fn the_bytes_wait_on_the_disk_they_go_to_and_are_not_copied() {
        use std::os::unix::fs::MetadataExt;

        use lar_domain::files::FileStore;

        let disk = tempfile::tempdir_in("/dev/shm").unwrap();
        let data = tempfile::tempdir().unwrap();
        let sessions = LocalUploadSessions::open(data.path())
            .unwrap()
            .on_disks_of(disk.path())
            .unwrap();
        let target = target(3);
        let id = sessions.create(target.clone()).await.unwrap().id;
        sessions
            .append(&id, 0, part(vec![Ok(Bytes::from_static(b"abc"))]))
            .await
            .unwrap();
        let staged = sessions.staged(&id).await.unwrap();
        assert!(staged.starts_with(disk.path().join(UPLOADS)));
        let inode = std::fs::metadata(&staged).unwrap().ino();

        let store = crate::files::LocalFileStore::open(disk.path()).unwrap();
        // A name taken meanwhile leaves the bytes for another try.
        std::fs::write(disk.path().join("a.bin"), "other").unwrap();
        let bytes = sessions.read(&id).await.unwrap();
        assert!(store.publish(&target, Some(staged.clone()), bytes).await.is_err());
        std::fs::remove_file(disk.path().join("a.bin")).unwrap();
        let bytes = sessions.read(&id).await.unwrap();
        store.publish(&target, Some(staged), bytes).await.unwrap();
        sessions.remove(&id).await.unwrap();
        let done = std::fs::metadata(disk.path().join("a.bin")).unwrap();
        assert_eq!((done.ino(), done.mode() & 0o777), (inode, 0o644));
        assert_eq!(std::fs::read_dir(data.path()).unwrap().count(), 0);
        // The private folder is not listed with the files.
        let listed = store.list(&RelativePath::root()).await.unwrap();
        assert_eq!(listed.len(), 1);
    }

    #[tokio::test]
    async fn an_upload_that_does_not_fit_is_refused_before_it_starts() {
        let dir = tempfile::tempdir().unwrap();
        let sessions = LocalUploadSessions::open(dir.path()).unwrap();
        assert!(matches!(
            sessions.create(target(u64::MAX / 2)).await,
            Err(DomainError::Rule { .. })
        ));
    }
}
