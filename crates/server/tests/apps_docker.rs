//! End to end against the real Docker daemon: install a store app, update it
//! to an image that does not exist (the update must roll back on its own),
//! roll back by hand, then remove it with its data.
//!
//! Needs Docker and root: `cargo test -p lar-server --test apps_docker -- --ignored`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use lar_application::apps::{AppsRuntime, InstallStoreApp, JobBoard, RemoveApp, RollbackApp, UpdateApp};
use lar_domain::apps::{AppId, ContainerEngine, InstallDefaults, Job, JobId, JobPhase};
use lar_domain::store::{Catalog, CatalogCache, LocalizedText, StoreApp};
use lar_infrastructure::apps::{
    BollardEngine, BroadcastAppEvents, DockerComposeCli, HostGpuProbe, LocalAppFiles, ProcHostPorts,
    SqliteAppRepository, SqliteAppSettings, TokioTaskRunner, docker_arch,
};
use lar_infrastructure::store::FileCatalogCache;
use tokio_util::sync::CancellationToken;

const IMAGE: &str = "public.ecr.aws/docker/library/nginx:alpine";
const MISSING: &str = "public.ecr.aws/docker/library/nginx:lar-e2e-does-not-exist";

fn compose(image: &str) -> String {
    format!(
        "services:\n  web:\n    image: {image}\n    ports: ['18089:80']\n    volumes:\n      - /DATA/AppData/$AppID/html:/usr/share/nginx/html:ro\n"
    )
}

fn catalog(image: &str, version: &str) -> Catalog {
    let app = StoreApp {
        id: AppId::parse("e2e-web").unwrap(),
        store_id: "e2e".into(),
        source_app_id: None,
        name: "E2E web".into(),
        tagline: LocalizedText::default(),
        description: LocalizedText::default(),
        release_notes: LocalizedText::default(),
        category: "Tools".into(),
        developer: String::new(),
        author: String::new(),
        icon: String::new(),
        thumbnail: None,
        screenshots: vec![],
        architectures: vec![],
        main_service: "web".into(),
        web_port: Some(18089),
        web_path: "/".into(),
        version: version.into(),
        updated_at: None,
        compose: compose(image),
    };
    Catalog::new(vec![app], vec![], vec![], vec![], SystemTime::now(), None)
}

/// Waits for job `id` to end, failing after three minutes.
async fn finished(board: &JobBoard, id: JobId) -> Job {
    for _ in 0..360 {
        let job = board.list().into_iter().find(|j| j.id == id).unwrap();
        if job.phase.is_final() {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("job {id} did not finish");
}

async fn running_images(engine: &BollardEngine) -> Vec<String> {
    engine
        .list_containers()
        .await
        .unwrap()
        .into_iter()
        .filter(|c| c.project.as_deref() == Some("lar-e2e-web"))
        .map(|c| c.image)
        .collect()
}

#[tokio::test]
#[ignore = "needs Docker and root"]
async fn install_update_with_rollback_and_remove() {
    let dir = tempfile::tempdir().unwrap();
    let files_root = dir.path().join("files");
    std::fs::create_dir_all(&files_root).unwrap();
    let db = lar_infrastructure::db::open(&dir.path().join("lar.db"))
        .await
        .unwrap();
    let cache = Arc::new(FileCatalogCache::new(dir.path().join("store")));
    cache.save(catalog(IMAGE, "1")).await.unwrap();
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
    let id = AppId::parse("e2e-web").unwrap();
    let board = rt.board.clone();

    let ticket = InstallStoreApp::new(rt.clone())
        .execute(&id, &Default::default())
        .await
        .unwrap();
    let job = finished(&board, ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "install: {job:?}");
    assert_eq!(running_images(&engine).await, [IMAGE]);
    assert!(files_root.join("AppData/e2e-web/html").is_dir());

    cache.save(catalog(MISSING, "2")).await.unwrap();
    let ticket = UpdateApp::new(rt.clone()).execute(&id).await.unwrap();
    let job = finished(&board, ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Failed, "update: {job:?}");
    let error = job.error.unwrap();
    assert!(error.contains("previous version is back"), "{error}");
    assert_eq!(running_images(&engine).await, [IMAGE], "rolled back by itself");

    let ticket = RollbackApp::new(rt.clone()).execute(&id).await.unwrap();
    let job = finished(&board, ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "rollback: {job:?}");
    assert_eq!(running_images(&engine).await, [IMAGE]);

    let ticket = RemoveApp::new(rt.clone()).execute(&id, true).await.unwrap();
    let job = finished(&board, ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "remove: {job:?}");
    assert!(running_images(&engine).await.is_empty());
    assert!(!files_root.join("AppData/e2e-web").exists());
    assert!(rt.repo.get(&id).await.unwrap().is_none());
    shutdown.cancel();
}
