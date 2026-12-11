//! The file index: names of everything below the files root kept in the database, so a search
//! answers at once instead of walking the disk. A background pass keeps it up to date, folder
//! by folder, reading again only the folders whose modification time changed.

use std::time::SystemTime;

use async_trait::async_trait;

use super::{Entry, RelativePath, SearchQuery, SearchResult};
use crate::DomainError;

/// What the background pass is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexActivity {
    /// Waiting for the next pass.
    Idle,
    /// Walking the folders.
    Scanning,
    /// Waiting for the server to be quiet again (high load or a video being converted).
    Paused,
}

impl IndexActivity {
    /// The wire name (`idle`, `scanning`, `paused`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Scanning => "scanning",
            Self::Paused => "paused",
        }
    }
}

/// What the database knows about the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexSettings {
    /// The person wants the index (on by default).
    pub enabled: bool,
    /// One full pass finished since it was turned on, so searches may trust it.
    pub ready: bool,
    /// When the last pass finished.
    pub last_pass: Option<SystemTime>,
    /// When the last pass that read every folder, changed or not, finished.
    pub last_full_pass: Option<SystemTime>,
}

impl IndexSettings {
    /// Whether searches should use the index instead of walking the disk.
    pub fn usable(&self) -> bool {
        self.enabled && self.ready
    }
}

/// A folder as the disk has it now: its modification time and its visible items.
#[derive(Debug, Clone)]
pub struct ScannedFolder {
    /// Nanoseconds since the epoch; changes whenever an item is added, removed or renamed.
    pub stamp: i64,
    pub entries: Vec<Entry>,
}

/// Port: the stored index.
#[async_trait]
pub trait FileIndexStore: Send + Sync {
    async fn settings(&self) -> Result<IndexSettings, DomainError>;
    /// Turning it off also forgets every item, so a later "on" starts clean.
    async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError>;
    /// The stamp stored for `dir` by its last read, if it was read.
    async fn folder_stamp(&self, dir: &RelativePath) -> Result<Option<i64>, DomainError>;
    /// The sub-folders stored for `dir`, to walk on without reading an unchanged folder.
    async fn child_folders(&self, dir: &RelativePath) -> Result<Vec<RelativePath>, DomainError>;
    /// Replaces what is stored for `dir` with `folder`, forgetting sub-folders that are gone.
    async fn replace_folder(&self, dir: &RelativePath, folder: &ScannedFolder) -> Result<(), DomainError>;
    /// Forgets `dir` and everything below it (it is gone, or can't be indexed).
    async fn remove_folder(&self, dir: &RelativePath) -> Result<(), DomainError>;
    /// Marks a pass finished at `at`; `full` when it read every folder.
    async fn finish_pass(&self, at: SystemTime, full: bool) -> Result<(), DomainError>;
    /// How many items are stored.
    async fn count(&self) -> Result<u64, DomainError>;
    /// Items matching `query`, nearest folders first, like the walk.
    async fn search(&self, query: &SearchQuery) -> Result<SearchResult, DomainError>;
}

/// Port: reads one folder of the files root from the disk.
#[async_trait]
pub trait FolderScanner: Send + Sync {
    /// The folder's stamp, or `None` when it is gone or must not be indexed (a network or cloud
    /// drive mounted there, whose walk would be slow or cost requests).
    async fn stamp(&self, dir: &RelativePath) -> Result<Option<i64>, DomainError>;
    /// The folder's visible items (hidden names skipped, links listed but not followed).
    async fn scan(&self, dir: &RelativePath) -> Result<ScannedFolder, DomainError>;
}

/// Port: the background pass's controls, shared by the pass and the API.
pub trait IndexControl: Send + Sync {
    /// Asks for a pass soon (a setting changed, or someone searched).
    fn request_pass(&self);
    /// What the pass is doing now.
    fn activity(&self) -> IndexActivity;
}

/// Port: whether the server is busy enough that background work should wait.
#[async_trait]
pub trait BusyProbe: Send + Sync {
    async fn busy(&self) -> bool;
}
