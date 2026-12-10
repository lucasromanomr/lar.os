//! End to end against the real Docker daemon: install a store app, update it
//! to an image that does not exist (the update must roll back on its own),
//! roll back by hand, then remove it with its data.
//!
//! Needs Docker and root: `cargo test -p lar-server --test apps_docker -- --ignored`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

mod support {
    pub mod real_docker;
}

use std::time::SystemTime;

use lar_application::apps::{InstallStoreApp, RemoveApp, RollbackApp, UpdateApp};
use lar_domain::apps::{AppId, ContainerEngine, JobPhase};
use lar_domain::store::{Catalog, CatalogCache, LocalizedText, StoreApp};
use lar_infrastructure::apps::BollardEngine;
use support::real_docker::RealDocker;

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
    let docker = RealDocker::new(catalog(IMAGE, "1")).await;
    let (rt, engine, cache, files_root) = (&docker.rt, &docker.engine, &docker.cache, &docker.files_root);
    let id = AppId::parse("e2e-web").unwrap();

    let ticket = InstallStoreApp::new(rt.clone())
        .execute(&id, &Default::default())
        .await
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "install: {job:?}");
    assert_eq!(running_images(engine).await, [IMAGE]);
    assert!(files_root.join("AppData/e2e-web/html").is_dir());

    cache.save(catalog(MISSING, "2")).await.unwrap();
    let ticket = UpdateApp::new(rt.clone()).execute(&id).await.unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Failed, "update: {job:?}");
    let error = job.error.unwrap();
    assert!(error.contains("previous version is back"), "{error}");
    assert_eq!(running_images(engine).await, [IMAGE], "rolled back by itself");

    let ticket = RollbackApp::new(rt.clone()).execute(&id).await.unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "rollback: {job:?}");
    assert_eq!(running_images(engine).await, [IMAGE]);

    let ticket = RemoveApp::new(rt.clone()).execute(&id, true).await.unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "remove: {job:?}");
    assert!(running_images(engine).await.is_empty());
    assert!(!files_root.join("AppData/e2e-web").exists());
    assert!(rt.repo.get(&id).await.unwrap().is_none());
    docker.shutdown.cancel();
}
