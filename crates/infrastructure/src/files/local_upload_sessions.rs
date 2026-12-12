//! Unfinished resumable uploads on disk, under `<data dir>/uploads`: `<scope>-<id>.json` says where the
//! file goes and how big it is, `<scope>-<id>.part` holds the bytes so far (its length is the offset).
//! Keeping them outside the files root means half-sent files never show up in folders or shares.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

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
}

/// Stores unfinished uploads in a private folder of the data directory.
#[derive(Debug, Clone)]
pub struct LocalUploadSessions {
    dir: PathBuf,
    scope: String,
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
    if error.kind() == ErrorKind::NotFound {
        DomainError::NotFound(format!("upload {context}"))
    } else {
        DomainError::external("uploads", error)
    }
}

impl LocalUploadSessions {
    /// Creates the folder (owner-only). Blocking: call at start-up.
    pub fn open(dir: &Path) -> Result<Self, DomainError> {
        std::fs::create_dir_all(dir).map_err(|e| DomainError::external("uploads", e))?;
        Ok(Self {
            dir: dir.to_path_buf(),
            scope: "owner".to_owned(),
            busy: Arc::default(),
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
            ..self.clone()
        }
    }

    fn key(&self, id: &UploadId) -> String {
        format!("{}-{}", self.scope, id.as_str())
    }

    fn meta_path(&self, id: &UploadId) -> PathBuf {
        self.dir.join(format!("{}.json", self.key(id)))
    }

    fn part_path(&self, id: &UploadId) -> PathBuf {
        self.dir.join(format!("{}.part", self.key(id)))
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

    /// Deletes files of uploads nobody touched for a day.
    async fn expire(&self) {
        let Ok(mut entries) = tokio::fs::read_dir(&self.dir).await else {
            return;
        };
        let cutoff = SystemTime::now() - EXPIRES_AFTER;
        while let Ok(Some(entry)) = entries.next_entry().await {
            let old = entry
                .metadata()
                .await
                .and_then(|m| m.modified())
                .is_ok_and(|t| t < cutoff);
            if old {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }
}

#[async_trait]
impl UploadSessions for LocalUploadSessions {
    async fn create(&self, target: UploadTarget) -> Result<UploadSession, DomainError> {
        self.expire().await;
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|e| DomainError::external("random source", e))?;
        let id = UploadId::parse(&bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())?;
        let meta = Meta {
            dir: target.dir.to_string(),
            name: target.name.as_str().to_owned(),
            size: target.size,
            overwrite: target.overwrite,
        };
        let json = serde_json::to_vec(&meta).map_err(|e| DomainError::external("uploads", e))?;
        tokio::fs::File::create(self.part_path(&id))
            .await
            .map_err(|e| io("part", e))?;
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
        let json = tokio::fs::read(self.meta_path(id))
            .await
            .map_err(|e| io(id.as_str(), e))?;
        let meta: Meta = serde_json::from_slice(&json).map_err(|e| DomainError::external("uploads", e))?;
        let received = tokio::fs::metadata(self.part_path(id))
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
        let path = self.part_path(id);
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
        let file = tokio::fs::File::open(self.part_path(id))
            .await
            .map_err(|e| io(id.as_str(), e))?;
        Ok(ByteStream::new(ReaderStream::new(file)))
    }

    async fn remove(&self, id: &UploadId) -> Result<(), DomainError> {
        for path in [self.part_path(id), self.meta_path(id)] {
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
}
