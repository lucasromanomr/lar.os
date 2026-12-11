//! End to end against the real Docker daemon: an app that runs as `1001`
//! (like OpenList) gets its data folder created owned by that user, can
//! write to it, and "Repair permissions" hands a root-owned folder back.
//!
//! Needs Docker and root: `cargo test -p lar-server --test apps_owner_docker -- --ignored`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with apps_docker.rs, which uses every field
mod support {
    pub mod real_docker;
}

use std::os::unix::fs::MetadataExt;

use lar_application::apps::{InstallStoreApp, RemoveApp, RepairAppPermissions};
use lar_domain::apps::{AppId, JobPhase};
use support::real_docker::{RealDocker, one_app_catalog};

// The container exits (and the install fails) unless it can write its probe.
const COMPOSE: &str = "services:
  web:
    image: public.ecr.aws/docker/library/alpine:3
    user: '1001:1001'
    command: ['sh', '-c', 'echo ok > /data/probe && exec sleep 3600']
    volumes:
      - /DATA/AppData/$AppID/data:/data
";

fn owner(path: &std::path::Path) -> (u32, u32) {
    let meta = std::fs::symlink_metadata(path).unwrap();
    (meta.uid(), meta.gid())
}

#[tokio::test]
#[ignore = "needs Docker and root"]
async fn data_folders_belong_to_the_container_user() {
    let docker = RealDocker::new(one_app_catalog("e2e-owner", COMPOSE.into(), 18090, "1")).await;
    let rt = &docker.rt;
    let id = AppId::parse("e2e-owner").unwrap();
    let data = docker.files_root.join("AppData/e2e-owner/data");

    let ticket = InstallStoreApp::new(rt.clone())
        .execute(&id, &Default::default(), Vec::new(), None)
        .await
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "install: {job:?}");
    assert_eq!(owner(&data), (1001, 1001));
    for _ in 0..50 {
        if data.join("probe").exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(std::fs::read_to_string(data.join("probe")).unwrap(), "ok\n");
    assert_eq!(owner(&data.join("probe")), (1001, 1001));

    // What Docker or an older LarOS left behind: everything root's.
    std::os::unix::fs::lchown(&data, Some(0), Some(0)).unwrap();
    std::os::unix::fs::lchown(data.join("probe"), Some(0), Some(0)).unwrap();
    let report = RepairAppPermissions::new(rt.clone()).execute(&id).await.unwrap();
    assert_eq!((report.created, report.fixed), (0, 2));
    assert_eq!(owner(&data), (1001, 1001));
    assert_eq!(owner(&data.join("probe")), (1001, 1001));

    let ticket = RemoveApp::new(rt.clone()).execute(&id, true).await.unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "remove: {job:?}");
    docker.shutdown.cancel();
}
