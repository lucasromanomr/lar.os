//! End to end against the real Docker daemon: an app on a moving tag shows the
//! build it runs, gets pinned to that build (the container then names the
//! image by digest), and following the tag again brings the tag back. Checked
//! with `docker inspect`.
//!
//! Needs Docker and root: `cargo test -p lar-server --test apps_pin_docker -- --ignored`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with apps_docker.rs, which uses every field
mod support {
    pub mod real_docker;
}

use std::sync::Arc;

use lar_application::apps::{CheckUpdates, GetAppVersions, InstallStoreApp, RemoveApp, UpdateAppSettings};
use lar_domain::apps::{AppId, AppSettings, ImagePolicy, ImageRef, JobPhase};
use support::real_docker::{RealDocker, one_app_catalog};

const IMAGE: &str = "public.ecr.aws/docker/library/nginx:alpine";
const REPOSITORY: &str = "public.ecr.aws/docker/library/nginx";

/// The image the app's container was created from, as `docker inspect` shows it.
async fn container_image(docker: &RealDocker) -> String {
    let id = docker
        .rt
        .engine
        .list_containers()
        .await
        .unwrap()
        .into_iter()
        .find(|c| c.project.as_deref() == Some("lar-e2e-pin"))
        .unwrap()
        .id;
    let out = tokio::process::Command::new("docker")
        .args(["inspect", "--format", "{{.Config.Image}}", &id])
        .output()
        .await
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

async fn set_policy(docker: &RealDocker, id: &AppId, image_policy: ImagePolicy) {
    let next = AppSettings {
        image_policy,
        ..AppSettings::default()
    };
    let ticket = UpdateAppSettings::new(docker.rt.clone())
        .execute(id, next)
        .await
        .unwrap()
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "reconfigure: {job:?}");
}

#[tokio::test]
#[ignore = "needs Docker and root"]
async fn pins_the_running_build_and_follows_the_tag_again() {
    let compose = format!("services:\n  web:\n    image: {IMAGE}\n    ports: ['18091:80']\n");
    let docker = RealDocker::new(one_app_catalog("e2e-pin", compose, 18091, "1")).await;
    let rt = &docker.rt;
    let id = AppId::parse("e2e-pin").unwrap();
    let ticket = InstallStoreApp::new(rt.clone())
        .execute(&id, &Default::default(), Vec::new(), None)
        .await
        .unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);

    let check = Arc::new(CheckUpdates::new(rt.clone()));
    assert!(
        check.execute().await.unwrap().is_empty(),
        "the build just pulled is the newest"
    );
    let remote = rt.images.remote_digest(&ImageRef::parse(IMAGE)).await.unwrap();
    let versions = GetAppVersions::new(rt.clone(), check).execute(&id).await.unwrap();
    let web = &versions.services[0];
    assert!(web.moving && !web.pinned, "{web:?}");
    assert!(
        remote.starts_with(web.current_digest.as_deref().unwrap()),
        "{web:?} vs {remote}"
    );
    println!(
        "running: {} ({:?}, built {:?})",
        web.current_version, web.current_digest, web.built
    );

    set_policy(&docker, &id, ImagePolicy::Pinned(Default::default())).await;
    let pinned = container_image(&docker).await;
    println!("pinned container image: {pinned}");
    assert_eq!(pinned, format!("{REPOSITORY}@{remote}"));
    let saved = rt.settings.get(&id).await.unwrap().image_policy;
    assert!(
        saved.pin_for("web", &ImageRef::parse(IMAGE)).is_some(),
        "{saved:?}"
    );

    set_policy(&docker, &id, ImagePolicy::Follow).await;
    let followed = container_image(&docker).await;
    println!("unpinned container image: {followed}");
    assert_eq!(followed, IMAGE);

    let ticket = RemoveApp::new(rt.clone()).execute(&id, true).await.unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);
    docker.shutdown.cancel();
}
