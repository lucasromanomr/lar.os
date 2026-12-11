use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use lar_domain::files::{ByteRange, EntryKind};

use super::*;

/// One file, `notes.txt` in `docs`, written in place.
struct OneFile(Mutex<Option<(SystemTime, Vec<u8>)>>);

fn entry(modified: SystemTime, size: usize) -> Entry {
    Entry {
        name: "notes.txt".into(),
        path: RelativePath::parse("docs/notes.txt").unwrap(),
        kind: EntryKind::File,
        size_bytes: size as u64,
        modified,
    }
}

#[async_trait]
impl FileStore for OneFile {
    async fn list(&self, _: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        Ok(Vec::new())
    }
    async fn download(&self, path: &RelativePath, _: Option<ByteRange>) -> Result<Download, DomainError> {
        let file = self.0.lock().unwrap().clone();
        let (modified, bytes) = file.ok_or_else(|| DomainError::NotFound(path.to_string()))?;
        let body = ByteStream::new(futures_util::stream::iter([Ok(Bytes::from(bytes.clone()))]));
        Ok(Download::Full {
            entry: entry(modified, bytes.len()),
            body,
        })
    }
    async fn upload(
        &self,
        _: &RelativePath,
        _: &FileName,
        overwrite: bool,
        body: ByteStream,
    ) -> Result<Entry, DomainError> {
        if !overwrite && self.0.lock().unwrap().is_some() {
            return Err(DomainError::Conflict("exists".into()));
        }
        let mut bytes = Vec::new();
        let mut body = body;
        while let Some(chunk) = body.next().await {
            bytes.extend_from_slice(&chunk.unwrap());
        }
        let now = UNIX_EPOCH + Duration::from_secs(2_000);
        let size = bytes.len();
        *self.0.lock().unwrap() = Some((now, bytes));
        Ok(entry(now, size))
    }
    async fn create_dir(&self, _: &RelativePath) -> Result<Entry, DomainError> {
        unimplemented!()
    }
    async fn rename(&self, _: &RelativePath, _: &FileName) -> Result<Entry, DomainError> {
        unimplemented!()
    }
    async fn move_into(&self, _: &RelativePath, _: &RelativePath) -> Result<Entry, DomainError> {
        unimplemented!()
    }
}

const OPENED: Duration = Duration::from_secs(1_000);

fn setup(existing: bool) -> (Arc<OneFile>, SaveText) {
    let file = existing.then(|| (UNIX_EPOCH + OPENED + Duration::from_millis(400), b"old".to_vec()));
    let store = Arc::new(OneFile(Mutex::new(file)));
    (store.clone(), SaveText::new(store))
}

fn path() -> RelativePath {
    RelativePath::parse("docs/notes.txt").unwrap()
}

fn code(err: &DomainError) -> Option<&str> {
    match err {
        DomainError::Rule { code, .. } => Some(code),
        _ => None,
    }
}

#[tokio::test]
async fn saves_when_the_file_is_as_the_editor_left_it() {
    let (store, use_case) = setup(true);
    // Listings show whole seconds, so the sub-second part is ignored.
    let entry = use_case
        .execute(
            &path(),
            SaveMode::IfUnchanged(UNIX_EPOCH + OPENED),
            Bytes::from("new"),
        )
        .await
        .unwrap();
    assert_eq!(entry.size_bytes, 3);
    assert_eq!(store.0.lock().unwrap().as_ref().unwrap().1, b"new");
}

#[tokio::test]
async fn refuses_when_the_file_changed_or_vanished() {
    let (_, use_case) = setup(true);
    let later = UNIX_EPOCH + OPENED + Duration::from_secs(5);
    let err = use_case
        .execute(&path(), SaveMode::IfUnchanged(later), Bytes::from("x"))
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some("changed_elsewhere"));
    let (_, gone) = setup(false);
    let err = gone
        .execute(
            &path(),
            SaveMode::IfUnchanged(UNIX_EPOCH + OPENED),
            Bytes::from("x"),
        )
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some("changed_elsewhere"));
}

#[tokio::test]
async fn creates_new_files_only_when_asked_without_a_time() {
    let (store, use_case) = setup(false);
    use_case
        .execute(&path(), SaveMode::Create, Bytes::from("hi"))
        .await
        .unwrap();
    assert!(store.0.lock().unwrap().is_some());
    let (_, existing) = setup(true);
    assert!(
        existing
            .execute(&path(), SaveMode::Create, Bytes::from("hi"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn overwrite_replaces_whatever_is_there() {
    let (store, use_case) = setup(true);
    use_case
        .execute(&path(), SaveMode::Overwrite, Bytes::from("mine"))
        .await
        .unwrap();
    assert_eq!(store.0.lock().unwrap().as_ref().unwrap().1, b"mine");
}

#[tokio::test]
async fn refuses_binary_and_huge_text() {
    let (_, use_case) = setup(true);
    let at = SaveMode::IfUnchanged(UNIX_EPOCH + OPENED);
    let err = use_case
        .execute(&path(), at, Bytes::from_static(&[0xff, 0xfe]))
        .await
        .unwrap_err();
    assert_eq!(code(&err), Some("not_utf8_text"));
    let huge = Bytes::from(vec![b'a'; MAX_TEXT_BYTES + 1]);
    let err = use_case.execute(&path(), at, huge).await.unwrap_err();
    assert_eq!(code(&err), Some("text_too_large"));
}
