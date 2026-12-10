//! An apps runtime on the real Docker daemon, in a temporary folder, for the
//! end-to-end tests (`-- --ignored`, as root).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lar_application::apps::{AppsRuntime, JobBoard};
use lar_domain::apps::{InstallDefaults, Job, JobId};
use lar_domain::store::Catalog;
use lar_infrastructure::apps::{
    BollardEngine, BroadcastAppEvents, DockerComposeCli, HostGpuProbe, LocalAppFiles, ProcHostPorts,
    SqliteAppRepository, SqliteAppSettings, TokioTaskRunner, docker_arch,
};
use lar_infrastructure::store::FileCatalogCache;
use tokio_util::sync::CancellationToken;

/// The runtime with what the tests look at; the folder goes when it drops.
pub struct RealDocker {
    pub rt: AppsRuntime,
    pub engine: Arc<BollardEngine>,
    pub cache: Arc<FileCatalogCache>,
    pub files_root: PathBuf,
    pub shutdown: CancellationToken,
    _dir: tempfile::TempDir,
}

impl RealDocker {
    /// A fresh database, apps folder and files root, with `catalog` as the store.
    pub async fn new(catalog: Catalog) -> Self {
        use lar_domain::store::CatalogCache;
        let dir = tempfile::tempdir().unwrap();
        let files_root = dir.path().join("files");
        std::fs::create_dir_all(&files_root).unwrap();
        let db = lar_infrastructure::db::open(&dir.path().join("lar.db"))
            .await
            .unwrap();
        let cache = Arc::new(FileCatalogCache::new(dir.path().join("store")));
        cache.save(catalog).await.unwrap();
        let engine = Arc::new(BollardEngine::connect());
        let shutdown = CancellationToken::new();
        let rt = AppsRuntime {
            repo: Arc::new(SqliteAppRepository::new(db.clone())),
            settings: Arc::new(SqliteAppSettings::new(db)),
            networks: engine.clone(),
            gpu: Arc::new(HostGpuProbe::new("/dev", engine.as_ref().clone())),
            engine: engine.clone(),
            images: engine.clone(),
            compose: Arc::new(DockerComposeCli::default()),
            files: Arc::new(LocalAppFiles::new(&dir.path().join("apps"), &files_root).unwrap()),
            host_ports: Arc::new(ProcHostPorts::default()),
            tasks: Arc::new(TokioTaskRunner::new(shutdown.clone())),
            catalog: cache.clone(),
            board: JobBoard::new(Arc::new(BroadcastAppEvents::default())),
            defaults: Arc::new(InstallDefaults {
                arch: docker_arch().into(),
                puid: 1000,
                pgid: 1000,
                tz: "UTC".into(),
                files_root: files_root.to_string_lossy().into_owned(),
            }),
        };
        Self {
            rt,
            engine,
            cache,
            files_root,
            shutdown,
            _dir: dir,
        }
    }

    /// Waits for job `id` to end, failing after three minutes.
    pub async fn finished(&self, id: JobId) -> Job {
        for _ in 0..360 {
            let job = self.rt.board.list().into_iter().find(|j| j.id == id).unwrap();
            if job.phase.is_final() {
                return job;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        panic!("job {id} did not finish");
    }
}
