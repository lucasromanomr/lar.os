//! Builds the file index: the SQLite store, the folder scanner, the busy probe and the pass's
//! signals, shared by the search, Settings and the background pass.

use std::path::Path;
use std::sync::Arc;

use lar_application::files::{GetFileIndexStatus, IndexFolder, SearchFiles, SetFileIndex};
use lar_domain::DomainError;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::files::{
    IndexSignals, LocalFileSearcher, LocalFolderScanner, ProcBusyProbe, SqliteFileIndex,
};

use crate::file_index_worker::Worker;

/// The use cases that read or change the index, and the pass that fills it.
pub struct FileIndex {
    pub search: SearchFiles,
    pub status: GetFileIndexStatus,
    pub set: SetFileIndex,
    pub worker: Worker,
}

/// Blocking (opens the files root): call at start-up.
pub fn build(db: SqlitePool, files_root: &Path) -> Result<FileIndex, DomainError> {
    let store = Arc::new(SqliteFileIndex::new(db));
    let signals = IndexSignals::default();
    let control = Arc::new(signals.clone());
    Ok(FileIndex {
        search: SearchFiles::new(
            Arc::new(LocalFileSearcher::open(files_root)?),
            store.clone(),
            control.clone(),
        ),
        status: GetFileIndexStatus::new(store.clone(), control.clone()),
        set: SetFileIndex::new(store.clone(), control),
        worker: Worker {
            step: IndexFolder::new(store.clone(), Arc::new(LocalFolderScanner::open(files_root)?)),
            store,
            probe: Arc::new(ProcBusyProbe::new("/proc")),
            signals,
        },
    })
}
