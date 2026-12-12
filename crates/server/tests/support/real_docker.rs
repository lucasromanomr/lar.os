//! An apps runtime on the real Docker daemon, in a temporary folder, for the
//! end-to-end tests (`-- --ignored`, as root).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lar_application::apps::{AppsRuntime, JobBoard};
use lar_domain::apps::{AppId, InstallDefaults, Job, JobId};
use lar_domain::store::{Catalog, LocalizedText, StoreApp};
use lar_infrastructure::apps::{
    BollardEngine, BroadcastAppEvents, BroadcastJobLogs, DockerComposeCli, HostGpuProbe, LocalAppFiles,
    ProcHostPorts, SqliteAppRepository, SqliteAppSettings, TokioTaskRunner, docker_arch,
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
            protection: Default::default(),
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
            secrets: Arc::new(lar_infrastructure::apps::OsSecretSource),
            catalog: cache.clone(),
            notifier: None,
            board: JobBoard::new(
                Arc::new(BroadcastAppEvents::default()),
                Arc::new(BroadcastJobLogs::default()),
            ),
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

/// A store with one app, `id`, that runs `compose` and serves its web UI on `port`.
pub fn one_app_catalog(id: &str, compose: String, port: u16, version: &str) -> Catalog {
    let app = StoreApp {
        id: AppId::parse(id).unwrap(),
        store_id: "e2e".into(),
        source_app_id: None,
        name: id.into(),
        tagline: LocalizedText::default(),
        description: LocalizedText::default(),
        release_notes: LocalizedText::default(),
        notes: LocalizedText::default(),
        category: "Tools".into(),
        developer: String::new(),
        author: String::new(),
        icon: String::new(),
        thumbnail: None,
        screenshots: vec![],
        architectures: vec![],
        main_service: "web".into(),
        web_port: Some(port),
        web_path: "/".into(),
        web_scheme: Default::default(),
        version: version.into(),
        updated_at: None,
        compose,
    };
    Catalog::new(
        vec![app],
        vec![],
        vec![],
        vec![],
        std::time::SystemTime::now(),
        None,
    )
}
