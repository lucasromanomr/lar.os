//! Adds a part to a resumable upload and, once every byte arrived, moves the file into place.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{ByteStream, Entry, FileStore, UploadId, UploadSession, UploadSessions};

/// What an appended part led to.
#[derive(Debug)]
pub enum UploadProgress {
    /// More bytes are expected.
    Partial(UploadSession),
    /// The file is complete and saved in its folder.
    Done(Entry),
}

/// Use case: receive one part of a resumable upload.
#[derive(Clone)]
pub struct AppendUpload {
    store: Arc<dyn FileStore>,
    sessions: Arc<dyn UploadSessions>,
}

impl std::fmt::Debug for AppendUpload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppendUpload").finish_non_exhaustive()
    }
}

impl AppendUpload {
    pub fn new(store: Arc<dyn FileStore>, sessions: Arc<dyn UploadSessions>) -> Self {
        Self { store, sessions }
    }

    /// An empty part at the end retries the final move, for example after a conflict.
    pub async fn execute(
        &self,
        id: &UploadId,
        offset: u64,
        body: ByteStream,
    ) -> Result<UploadProgress, DomainError> {
        let session = self.sessions.append(id, offset, body).await?;
        if !session.is_complete() {
            return Ok(UploadProgress::Partial(session));
        }
        let target = &session.target;
        let bytes = self.sessions.read(id).await?;
        // The bytes are copied into the files root rather than renamed: the uploads folder may sit
        // on another disk. The session stays when this fails, so the client can retry the move.
        let entry = self
            .store
            .upload(&target.dir, &target.name, target.overwrite, bytes)
            .await?;
        self.sessions.remove(id).await?;
        Ok(UploadProgress::Done(entry))
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use futures_util::stream;
    use lar_domain::files::{FileName, RelativePath, UploadTarget};

    use super::super::fake::{Fake, FakeSessions};
    use super::*;

    fn part(text: &'static str) -> ByteStream {
        ByteStream::new(stream::iter([Ok(Bytes::from_static(text.as_bytes()))]))
    }

    #[tokio::test]
    async fn upload_tags_only_reach_the_final_store_on_the_tenth_part() {
        let store = Arc::new(Fake::default());
        let sessions = Arc::new(FakeSessions::default());
        let id = sessions
            .create(UploadTarget {
                dir: RelativePath::parse("Docs").unwrap(),
                name: FileName::parse("bill.pdf").unwrap(),
                size: 10,
                overwrite: false,
            })
            .await
            .unwrap()
            .id;
        let append = AppendUpload::new(store.clone(), sessions);
        for offset in 0..9 {
            assert!(matches!(
                append.execute(&id, offset, part("a")).await.unwrap(),
                UploadProgress::Partial(_)
            ));
            assert!(store.calls().is_empty());
        }
        assert!(matches!(
            append.execute(&id, 9, part("a")).await.unwrap(),
            UploadProgress::Done(_)
        ));
        assert!(append.execute(&id, 10, part("")).await.is_err());
        assert_eq!(store.calls(), ["upload Docs/bill.pdf 10"]);
    }

    #[tokio::test]
    async fn saves_the_file_when_the_last_part_arrives() {
        let store = Arc::new(Fake::default());
        let sessions = Arc::new(FakeSessions::default());
        let target = UploadTarget {
            dir: RelativePath::parse("docs").unwrap(),
            name: FileName::parse("a.bin").unwrap(),
            size: 6,
            overwrite: false,
        };
        let id = sessions.create(target).await.unwrap().id;
        let append = AppendUpload::new(store.clone(), sessions.clone());

        assert!(
            matches!(append.execute(&id, 0, part("abc")).await.unwrap(), UploadProgress::Partial(s) if s.received == 3)
        );
        assert!(
            matches!(
                append.execute(&id, 0, part("abc")).await,
                Err(DomainError::Rule { .. })
            ),
            "a resent part is refused"
        );
        assert!(
            matches!(append.execute(&id, 3, part("def")).await.unwrap(), UploadProgress::Done(e) if e.path.as_str() == "docs/a.bin")
        );
        assert_eq!(store.calls(), ["upload docs/a.bin 6"]);
        assert!(sessions.get(&id).await.is_err(), "the session is gone");
    }
}
