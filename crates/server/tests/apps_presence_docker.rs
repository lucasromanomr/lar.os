//! End to end against the real Docker daemon: an install shows as a ghost
//! `installing` icon, its log has the image pull and Compose's own lines,
//! and the app then reads `running`.
//!
//! Needs Docker and root: `cargo test -p lar-server --test apps_presence_docker -- --ignored`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with apps_docker.rs, which uses every field
mod support {
    pub mod real_docker;
}

use lar_application::apps::{GetJobLog, InstallStoreApp, ListApps, ListPresence, RemoveApp};
use lar_domain::apps::{AppId, AppPresence, JobPhase};
use support::real_docker::{RealDocker, one_app_catalog};

const IMAGE: &str = "public.ecr.aws/docker/library/nginx:alpine";

#[tokio::test]
#[ignore = "needs Docker and root"]
async fn an_install_is_a_ghost_then_runs_and_logs_its_steps() {
    let compose = format!("services:\n  web:\n    image: {IMAGE}\n    ports: ['18091:80']\n");
    let docker = RealDocker::new(one_app_catalog("e2e-presence", compose, 18091, "1")).await;
    let rt = &docker.rt;
    let id = AppId::parse("e2e-presence").unwrap();
    let list = ListApps::new(
        rt.repo.clone(),
        rt.engine.clone(),
        rt.settings.clone(),
        rt.board.clone(),
    );
    let presence = ListPresence::new(list, rt.board.clone());

    let ticket = InstallStoreApp::new(rt.clone())
        .execute(&id, &Default::default(), Vec::new(), None)
        .await
        .unwrap();
    let during = presence.execute().await.unwrap();
    let ghost = during.apps.iter().find(|a| a.app_id == id).unwrap();
    assert!(ghost.ghost, "{ghost:?}");
    assert_eq!(ghost.presence, AppPresence::Installing);
    assert_eq!(ghost.label.name, "e2e-presence");

    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "install: {job:?}");
    let after = presence.execute().await.unwrap();
    let app = after.apps.iter().find(|a| a.app_id == id).unwrap();
    assert!(!app.ghost);
    assert_eq!(app.presence, AppPresence::Running, "{app:?}");

    let (_, lines) = GetJobLog::new(rt.board.clone()).execute(ticket.job_id).unwrap();
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert!(
        texts.iter().any(|t| t.starts_with(&format!("Pulled {IMAGE}"))),
        "{texts:#?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Container lar-e2e-presence")),
        "compose lines: {texts:#?}"
    );
    assert_eq!(texts.last(), Some(&"Done"));

    let ticket = RemoveApp::new(rt.clone()).execute(&id, true).await.unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);
    docker.shutdown.cancel();
}
