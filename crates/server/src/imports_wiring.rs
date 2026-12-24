//! The imports feature: copies from cameras, cards and folders, one job at a time.

use std::path::Path;
use std::sync::Arc;

use lar_api::imports::ImportsState;
use lar_application::imports::{
    CancelImport, ImportCancels, ImportDeps, ListImports, RunImport, SubmitImport, WatchImport,
};
use lar_domain::imports::ImportJobStore as _;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::imports::{
    ChannelImportQueue, LocalImportFiles, SqliteImportJobStore, WatchProgressHub,
};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::imports_worker;

/// Builds the state and starts the worker that runs the queued jobs.
pub async fn build(
    db: SqlitePool,
    files_root: &Path,
    stop: CancellationToken,
) -> anyhow::Result<(ImportsState, JoinHandle<()>)> {
    // Imports: one worker, jobs queued in a bounded channel. Jobs left open by
    // a previous run (crash, restart) are marked failed first.
    let import_store = Arc::new(SqliteImportJobStore::new(db));
    import_store.fail_unfinished(std::time::SystemTime::now()).await?;
    let (import_queue, import_jobs) = ChannelImportQueue::new(imports_worker::QUEUE_CAPACITY);
    let import_deps = ImportDeps {
        store: import_store,
        files: Arc::new(LocalImportFiles::open(files_root)?),
        hub: Arc::new(WatchProgressHub::default()),
        queue: Arc::new(import_queue),
        cancels: ImportCancels::default(),
        clock: Arc::new(SystemClock),
    };
    let imports = ImportsState {
        submit: SubmitImport::new(import_deps.clone()),
        list: ListImports::new(import_deps.clone()),
        cancel: CancelImport::new(import_deps.clone()),
        watch: WatchImport::new(import_deps.clone()),
    };
    let worker = imports_worker::spawn(
        import_jobs,
        RunImport::new(import_deps.clone()),
        import_deps.cancels,
        stop,
    );
    Ok((imports, worker))
}
