//! An in-memory file index, folder scanner and pass control, for the index use-case tests.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{
    EntryKind, FileIndexStore, FolderScanner, IndexActivity, IndexControl, IndexSettings, RelativePath,
    ScannedFolder, SearchQuery, SearchResult,
};

/// Folders by path, each with its stamp and items.
pub struct MemoryIndex {
    pub settings: Mutex<IndexSettings>,
    pub folders: Mutex<BTreeMap<String, ScannedFolder>>,
    pub searches: AtomicUsize,
}

impl MemoryIndex {
    pub fn new(enabled: bool, ready: bool) -> Self {
        Self {
            settings: Mutex::new(IndexSettings {
                enabled,
                ready,
                last_pass: None,
                last_full_pass: None,
            }),
            folders: Mutex::new(BTreeMap::new()),
            searches: AtomicUsize::new(0),
        }
    }

    pub fn paths(&self) -> Vec<String> {
        self.folders.lock().unwrap().keys().cloned().collect()
    }
}

fn below(path: &str, dir: &str) -> bool {
    path == dir || dir.is_empty() || path.starts_with(&format!("{dir}/"))
}

#[async_trait]
impl FileIndexStore for MemoryIndex {
    async fn settings(&self) -> Result<IndexSettings, DomainError> {
        Ok(self.settings.lock().unwrap().clone())
    }

    async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        let mut settings = self.settings.lock().unwrap();
        settings.enabled = enabled;
        if !enabled {
            settings.ready = false;
            self.folders.lock().unwrap().clear();
        }
        Ok(())
    }

    async fn folder_stamp(&self, dir: &RelativePath) -> Result<Option<i64>, DomainError> {
        Ok(self.folders.lock().unwrap().get(dir.as_str()).map(|f| f.stamp))
    }

    async fn child_folders(&self, dir: &RelativePath) -> Result<Vec<RelativePath>, DomainError> {
        let folders = self.folders.lock().unwrap();
        let Some(folder) = folders.get(dir.as_str()) else {
            return Ok(Vec::new());
        };
        Ok(folder
            .entries
            .iter()
            .filter(|e| e.kind == EntryKind::Dir)
            .map(|e| e.path.clone())
            .collect())
    }

    async fn replace_folder(&self, dir: &RelativePath, folder: &ScannedFolder) -> Result<(), DomainError> {
        self.folders
            .lock()
            .unwrap()
            .insert(dir.as_str().to_owned(), folder.clone());
        Ok(())
    }

    async fn remove_folder(&self, dir: &RelativePath) -> Result<(), DomainError> {
        self.folders
            .lock()
            .unwrap()
            .retain(|path, _| !below(path, dir.as_str()));
        Ok(())
    }

    async fn finish_pass(&self, at: SystemTime, full: bool) -> Result<(), DomainError> {
        let mut settings = self.settings.lock().unwrap();
        settings.ready = true;
        settings.last_pass = Some(at);
        if full {
            settings.last_full_pass = Some(at);
        }
        Ok(())
    }

    async fn count(&self) -> Result<u64, DomainError> {
        Ok(self
            .folders
            .lock()
            .unwrap()
            .values()
            .map(|f| f.entries.len() as u64)
            .sum())
    }

    async fn search(&self, query: &SearchQuery) -> Result<SearchResult, DomainError> {
        self.searches.fetch_add(1, Ordering::SeqCst);
        let folders = self.folders.lock().unwrap();
        let entries = folders
            .values()
            .flat_map(|f| f.entries.iter())
            .filter(|e| below(e.path.as_str(), query.dir.as_str()) && query.matches_name(&e.name))
            .cloned()
            .collect();
        Ok(SearchResult {
            entries,
            truncated: false,
        })
    }
}

/// Folders on the "disk": `None` means gone or not indexable.
#[derive(Default)]
pub struct FakeScanner {
    pub folders: BTreeMap<String, Option<ScannedFolder>>,
    pub scans: Mutex<Vec<String>>,
}

#[async_trait]
impl FolderScanner for FakeScanner {
    async fn stamp(&self, dir: &RelativePath) -> Result<Option<i64>, DomainError> {
        Ok(self.folders.get(dir.as_str()).cloned().flatten().map(|f| f.stamp))
    }

    async fn scan(&self, dir: &RelativePath) -> Result<ScannedFolder, DomainError> {
        self.scans.lock().unwrap().push(dir.as_str().to_owned());
        self.folders
            .get(dir.as_str())
            .cloned()
            .flatten()
            .ok_or_else(|| DomainError::NotFound("folder".into()))
    }
}

/// Counts pass requests; always idle.
#[derive(Default)]
pub struct FakeControl {
    pub requests: AtomicUsize,
}

impl IndexControl for FakeControl {
    fn request_pass(&self) {
        self.requests.fetch_add(1, Ordering::SeqCst);
    }

    fn activity(&self) -> IndexActivity {
        IndexActivity::Idle
    }
}
