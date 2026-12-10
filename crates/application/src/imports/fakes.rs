//! In-memory ports shared by the import use-case tests.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::files::RelativePath;
use lar_domain::imports::{
    CancelSignal, CopyOp, ImportFiles, ImportFilter, ImportJob, ImportJobId, ImportJobStore, ImportMode,
    ImportProgress, ImportProgressHub, ImportQueue, ImportRequest, JobStatus, JobStream, Organize,
    SourceFile, Transfer,
};

use super::{ImportCancels, ImportDeps};

fn p(raw: &str) -> RelativePath {
    RelativePath::parse(raw).unwrap()
}

/// `Volumes/Card` into `Photos`, media only, keeping folders, skipping duplicates.
pub fn request() -> ImportRequest {
    ImportRequest::new(
        p("Volumes/Card"),
        p("Photos"),
        ImportMode::Copy,
        ImportFilter::Media,
        Organize::None,
        true,
    )
    .unwrap()
}

#[derive(Debug)]
pub struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    }
}

#[derive(Default)]
pub struct MemStore(Mutex<Vec<ImportJob>>);

#[async_trait]
impl ImportJobStore for MemStore {
    async fn insert(&self, request: &ImportRequest, now: SystemTime) -> Result<ImportJob, DomainError> {
        let mut jobs = self.0.lock().unwrap();
        let job = ImportJob {
            id: jobs.len() as i64 + 1,
            request: request.clone(),
            status: JobStatus::Queued,
            progress: ImportProgress::default(),
            created_at: now,
            started_at: None,
            finished_at: None,
        };
        jobs.push(job.clone());
        Ok(job)
    }
    async fn save(&self, job: &ImportJob) -> Result<(), DomainError> {
        let mut jobs = self.0.lock().unwrap();
        *jobs.iter_mut().find(|j| j.id == job.id).unwrap() = job.clone();
        Ok(())
    }
    async fn get(&self, id: ImportJobId) -> Result<Option<ImportJob>, DomainError> {
        Ok(self.0.lock().unwrap().iter().find(|j| j.id == id).cloned())
    }
    async fn list(&self) -> Result<Vec<ImportJob>, DomainError> {
        Ok(self.0.lock().unwrap().iter().rev().cloned().collect())
    }
    async fn fail_unfinished(&self, _: SystemTime) -> Result<u64, DomainError> {
        Ok(0)
    }
}

#[derive(Default)]
pub struct MemHub(Mutex<HashMap<ImportJobId, (ImportJob, bool)>>);

impl MemHub {
    pub fn latest_status(&self, id: ImportJobId) -> Option<JobStatus> {
        self.0.lock().unwrap().get(&id).map(|(j, _)| j.status)
    }
    pub fn is_finished(&self, id: ImportJobId) -> bool {
        self.0.lock().unwrap().get(&id).is_some_and(|(_, done)| *done)
    }
}

impl ImportProgressHub for MemHub {
    fn publish(&self, job: &ImportJob) {
        self.0.lock().unwrap().insert(job.id, (job.clone(), false));
    }
    fn track(&self, job: &ImportJob) {
        self.0
            .lock()
            .unwrap()
            .entry(job.id)
            .or_insert((job.clone(), false));
    }
    fn latest(&self, id: ImportJobId) -> Option<ImportJob> {
        self.0
            .lock()
            .unwrap()
            .get(&id)
            .filter(|(_, done)| !done)
            .map(|(j, _)| j.clone())
    }
    fn watch(&self, _: ImportJobId) -> Option<JobStream> {
        None
    }
    fn finish(&self, id: ImportJobId) {
        if let Some(entry) = self.0.lock().unwrap().get_mut(&id) {
            entry.1 = true;
        }
    }
}

#[derive(Default)]
pub struct FakeQueue {
    ids: Mutex<Vec<ImportJobId>>,
    full: Mutex<bool>,
}

impl FakeQueue {
    pub fn ids(&self) -> Vec<ImportJobId> {
        self.ids.lock().unwrap().clone()
    }
    pub fn fill(&self) {
        *self.full.lock().unwrap() = true;
    }
}

impl ImportQueue for FakeQueue {
    fn enqueue(&self, id: ImportJobId) -> Result<(), DomainError> {
        if *self.full.lock().unwrap() {
            return Err(DomainError::Conflict("queue full".into()));
        }
        self.ids.lock().unwrap().push(id);
        Ok(())
    }
}

/// Sources and targets by path; `bad*` files fail to copy.
#[derive(Default)]
pub struct FakeFiles {
    sources: Mutex<Vec<(String, u64)>>,
    /// path -> (size, same content as any source)
    targets: Mutex<HashMap<String, (u64, bool)>>,
    written: Mutex<Vec<String>>,
    cancel_at: Mutex<Option<String>>,
    scan_fails: Mutex<bool>,
    check_fails: Mutex<bool>,
}

impl FakeFiles {
    pub fn add_source(&self, path: &str, size: u64) {
        self.sources.lock().unwrap().push((path.into(), size));
    }
    pub fn add_target(&self, path: &str, size: u64, same: bool) {
        self.targets.lock().unwrap().insert(path.into(), (size, same));
    }
    pub fn written(&self) -> Vec<String> {
        self.written.lock().unwrap().clone()
    }
    pub fn cancel_during(&self, path: &str) {
        *self.cancel_at.lock().unwrap() = Some(path.into());
    }
    pub fn fail_scan(&self) {
        *self.scan_fails.lock().unwrap() = true;
    }
    pub fn refuse_check(&self) {
        *self.check_fails.lock().unwrap() = true;
    }
}

#[async_trait]
impl ImportFiles for FakeFiles {
    async fn check(&self, _: &RelativePath, _: &RelativePath) -> Result<(), DomainError> {
        if *self.check_fails.lock().unwrap() {
            return Err(DomainError::NotFound("Volumes/Card".into()));
        }
        Ok(())
    }
    async fn scan(
        &self,
        _: &RelativePath,
        _: bool,
        _: &CancelSignal,
    ) -> Result<Vec<SourceFile>, DomainError> {
        if *self.scan_fails.lock().unwrap() {
            return Err(DomainError::NotFound("Volumes/Card".into()));
        }
        let sources = self.sources.lock().unwrap();
        Ok(sources
            .iter()
            .map(|(path, size)| SourceFile {
                path: p(path),
                size: *size,
                modified: SystemTime::UNIX_EPOCH,
                taken: None,
            })
            .collect())
    }
    async fn size_of(&self, path: &RelativePath) -> Result<Option<u64>, DomainError> {
        Ok(self.targets.lock().unwrap().get(path.as_str()).map(|(s, _)| *s))
    }
    async fn same_content(&self, _: &RelativePath, b: &RelativePath) -> Result<bool, DomainError> {
        Ok(self
            .targets
            .lock()
            .unwrap()
            .get(b.as_str())
            .is_some_and(|(_, same)| *same))
    }
    async fn transfer(
        &self,
        op: &CopyOp,
        _: ImportMode,
        cancel: &CancelSignal,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<Transfer, DomainError> {
        if op.source.name().unwrap().starts_with("bad") {
            return Err(DomainError::external("disk", "read error"));
        }
        if self.cancel_at.lock().unwrap().as_deref() == Some(op.source.as_str()) {
            cancel.cancel();
            return Ok(Transfer::Cancelled);
        }
        progress(op.size);
        self.written.lock().unwrap().push(op.target.to_string());
        self.targets
            .lock()
            .unwrap()
            .insert(op.target.to_string(), (op.size, false));
        Ok(Transfer::Done)
    }
}

#[derive(Default)]
pub struct Fx {
    pub store: Arc<MemStore>,
    pub files: Arc<FakeFiles>,
    pub hub: Arc<MemHub>,
    pub queue: Arc<FakeQueue>,
    pub cancels: ImportCancels,
}

impl Fx {
    pub fn deps(&self) -> ImportDeps {
        ImportDeps {
            store: self.store.clone(),
            files: self.files.clone(),
            hub: self.hub.clone(),
            queue: self.queue.clone(),
            cancels: self.cancels.clone(),
            clock: Arc::new(Fixed),
        }
    }
}
