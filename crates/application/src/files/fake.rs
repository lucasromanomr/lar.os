//! A file store and trash that remember what they were asked, for use-case tests.

use std::sync::Mutex;
use std::time::SystemTime;

use async_trait::async_trait;
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::files::{
    ArchiveKind, Archiver, ByteRange, ByteStream, Download, Entry, EntryKind, FileName, FileStore,
    RelativePath, Trash, TrashItem,
};

#[derive(Default)]
pub struct Fake {
    pub listing: Vec<Entry>,
    pub calls: Mutex<Vec<String>>,
}

impl Fake {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

pub fn entry(path: &str, kind: EntryKind) -> Entry {
    let path = RelativePath::parse(path).unwrap();
    Entry {
        name: path.name().unwrap_or_default().to_owned(),
        path,
        kind,
        size_bytes: 0,
        modified: SystemTime::UNIX_EPOCH,
    }
}

#[async_trait]
impl FileStore for Fake {
    async fn list(&self, dir: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        self.record(format!("list {dir}"));
        Ok(self.listing.clone())
    }

    async fn download(&self, path: &RelativePath, _: Option<ByteRange>) -> Result<Download, DomainError> {
        self.record(format!("download {path}"));
        Ok(Download::RangeNotSatisfiable { size: 0 })
    }

    async fn upload(
        &self,
        dir: &RelativePath,
        name: &FileName,
        _: bool,
        body: ByteStream,
    ) -> Result<Entry, DomainError> {
        let bytes: usize = body
            .map(|chunk| chunk.map_or(0, |b| b.len()))
            .collect::<Vec<_>>()
            .await
            .iter()
            .sum();
        self.record(format!("upload {} {bytes}", dir.child(name)));
        Ok(entry(dir.child(name).as_str(), EntryKind::File))
    }

    async fn create_dir(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        self.record(format!("mkdir {path}"));
        Ok(entry(path.as_str(), EntryKind::Dir))
    }

    async fn rename(&self, path: &RelativePath, new_name: &FileName) -> Result<Entry, DomainError> {
        self.record(format!("rename {path} {new_name}"));
        Ok(entry(new_name.as_str(), EntryKind::File))
    }

    async fn move_into(&self, from: &RelativePath, to_dir: &RelativePath) -> Result<Entry, DomainError> {
        self.record(format!("move {from} {to_dir}"));
        Ok(entry(from.as_str(), EntryKind::File))
    }
}

#[async_trait]
impl Trash for Fake {
    async fn put(&self, path: &RelativePath) -> Result<TrashItem, DomainError> {
        self.record(format!("trash {path}"));
        Ok(TrashItem {
            id: 1,
            original_path: path.clone(),
            name: path.name().unwrap_or_default().to_owned(),
            kind: EntryKind::File,
            size_bytes: 0,
            trashed_at: SystemTime::UNIX_EPOCH,
        })
    }

    async fn list(&self) -> Result<Vec<TrashItem>, DomainError> {
        Ok(Vec::new())
    }

    async fn restore(&self, id: i64) -> Result<Entry, DomainError> {
        self.record(format!("restore {id}"));
        Ok(entry("x", EntryKind::File))
    }

    async fn purge(&self, id: i64) -> Result<(), DomainError> {
        self.record(format!("purge {id}"));
        Ok(())
    }
}

/// An archiver that only records what it was asked.
#[derive(Default)]
pub struct FakeArchiver(Mutex<Vec<String>>);

impl FakeArchiver {
    pub fn calls(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl Archiver for FakeArchiver {
    async fn compress(&self, items: &[RelativePath], to: &RelativePath) -> Result<Entry, DomainError> {
        let items: Vec<&str> = items.iter().map(RelativePath::as_str).collect();
        self.0
            .lock()
            .unwrap()
            .push(format!("compress {} -> {to}", items.join(",")));
        Ok(entry(to.as_str(), EntryKind::File))
    }

    async fn extract(
        &self,
        archive: &RelativePath,
        kind: ArchiveKind,
        to: &RelativePath,
    ) -> Result<Entry, DomainError> {
        self.0
            .lock()
            .unwrap()
            .push(format!("extract {archive} {kind:?} -> {to}"));
        Ok(entry(to.as_str(), EntryKind::Dir))
    }
}

/// Upload sessions kept in memory, one at a time, for the resumable-upload use cases.
#[derive(Default)]
pub struct FakeSessions {
    pub session: Mutex<Option<(lar_domain::files::UploadSession, Vec<u8>)>>,
}

pub const FAKE_UPLOAD_ID: &str = "0123456789abcdef0123456789abcdef";

#[async_trait]
impl lar_domain::files::UploadSessions for FakeSessions {
    async fn create(
        &self,
        target: lar_domain::files::UploadTarget,
    ) -> Result<lar_domain::files::UploadSession, DomainError> {
        let session = lar_domain::files::UploadSession {
            id: lar_domain::files::UploadId::parse(FAKE_UPLOAD_ID)?,
            target,
            received: 0,
        };
        *self.session.lock().unwrap() = Some((session.clone(), Vec::new()));
        Ok(session)
    }

    async fn get(
        &self,
        _: &lar_domain::files::UploadId,
    ) -> Result<lar_domain::files::UploadSession, DomainError> {
        self.session
            .lock()
            .unwrap()
            .as_ref()
            .map(|(s, _)| s.clone())
            .ok_or_else(|| DomainError::NotFound("upload".into()))
    }

    async fn append(
        &self,
        _: &lar_domain::files::UploadId,
        offset: u64,
        body: ByteStream,
    ) -> Result<lar_domain::files::UploadSession, DomainError> {
        let chunks: Vec<_> = body.collect().await;
        let mut guard = self.session.lock().unwrap();
        let (session, bytes) = guard
            .as_mut()
            .ok_or_else(|| DomainError::NotFound("upload".into()))?;
        if offset != session.received {
            return Err(DomainError::conflict("upload_offset", "wrong offset"));
        }
        for chunk in chunks {
            bytes.extend_from_slice(&chunk.map_err(|e| DomainError::external("test", e))?);
        }
        session.received = bytes.len() as u64;
        Ok(session.clone())
    }

    async fn read(&self, _: &lar_domain::files::UploadId) -> Result<ByteStream, DomainError> {
        let bytes = self
            .session
            .lock()
            .unwrap()
            .as_ref()
            .map(|(_, b)| b.clone())
            .unwrap_or_default();
        Ok(ByteStream::new(futures_util::stream::iter([Ok(
            bytes::Bytes::from(bytes),
        )])))
    }

    async fn remove(&self, _: &lar_domain::files::UploadId) -> Result<(), DomainError> {
        *self.session.lock().unwrap() = None;
        Ok(())
    }
}
