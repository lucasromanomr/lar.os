//! End to end against the real Docker daemon: a custom app from a pasted
//! `docker run` command keeps its restart policy, memory limit and read-only
//! folder, then new settings (restart, memory, shared network) apply to the
//! running container. Everything is checked with `docker inspect`.
//!
//! Needs Docker and root: `cargo test -p lar-server --test apps_custom_docker -- --ignored`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with apps_docker.rs, which uses every field
mod support {
    pub mod real_docker;
}

use std::sync::Arc;
use std::time::SystemTime;

use lar_application::apps::{ConvertCustomApp, InstallCustomApp, RemoveApp, UpdateAppSettings};
use lar_domain::apps::{
    AppNetwork, AppSettings, AppSource, CustomApp, CustomSource, JobPhase, RestartPolicy,
};
use lar_domain::store::Catalog;
use lar_infrastructure::apps::LarComposeSources;
use serde_json::Value;
use support::real_docker::RealDocker;

const COMMAND: &str = "sudo docker run -d --name lar-e2e-custom --restart unless-stopped -m 64m \\
  -p 18090:80 -e GREETING='hello there' \\
  -v /DATA/e2e-custom/html:/usr/share/nginx/html:ro \\
  public.ecr.aws/docker/library/nginx:alpine";

/// `docker inspect` of one container, as JSON.
async fn inspect(name: &str) -> Value {
    let out = tokio::process::Command::new("docker")
        .args(["inspect", name])
        .output()
        .await
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice::<Value>(&out.stdout).unwrap()[0].clone()
}

fn html_mount(c: &Value) -> &Value {
    c["Mounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["Destination"] == "/usr/share/nginx/html")
        .unwrap()
}

#[tokio::test]
#[ignore = "needs Docker and root"]
async fn docker_run_app_with_settings() {
    let docker = RealDocker::new(Catalog::new(
        vec![],
        vec![],
        vec![],
        vec![],
        SystemTime::now(),
        None,
    ))
    .await;
    let rt = &docker.rt;
    let draft = ConvertCustomApp::new(rt.clone(), Arc::new(LarComposeSources))
        .execute(CustomSource::DockerRun(COMMAND.into()))
        .await
        .unwrap();
    assert_eq!(draft.preview.app_id.as_str(), "lar-e2e-custom");
    assert_eq!(draft.preview.web_port, Some(18090));
    let id = draft.preview.app_id.clone();
    let app = CustomApp {
        id: id.clone(),
        name: "E2E custom".into(),
        icon: None,
        web_port: draft.preview.web_port,
        web_path: "/".into(),
        compose: draft.compose,
        source: AppSource::Custom,
    };
    let ticket = InstallCustomApp::new(rt.clone())
        .execute(app, None)
        .await
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "install: {job:?}");

    let c = inspect("lar-e2e-custom").await;
    assert_eq!(c["HostConfig"]["RestartPolicy"]["Name"], "unless-stopped");
    assert_eq!(c["HostConfig"]["Memory"], 64 * 1024 * 1024);
    assert_eq!(html_mount(&c)["RW"], false);
    let source = html_mount(&c)["Source"].as_str().unwrap().to_owned();
    assert!(
        source.starts_with(docker.files_root.to_str().unwrap()),
        "/DATA moved under the files root: {source}"
    );
    assert!(
        c["Config"]["Env"]
            .as_array()
            .unwrap()
            .contains(&Value::from("GREETING=hello there"))
    );

    let settings = AppSettings {
        restart: Some(RestartPolicy::Always),
        memory_mib: Some(128),
        network: AppNetwork::Shared,
        ..AppSettings::default()
    };
    let ticket = UpdateAppSettings::new(rt.clone())
        .execute(&id, settings)
        .await
        .unwrap()
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "reconfigure: {job:?}");
    let c = inspect("lar-e2e-custom").await;
    assert_eq!(c["HostConfig"]["RestartPolicy"]["Name"], "always");
    assert_eq!(c["HostConfig"]["Memory"], 128 * 1024 * 1024);
    assert!(
        c["NetworkSettings"]["Networks"].get("lar-shared").is_some(),
        "{}",
        c["NetworkSettings"]["Networks"]
    );
    assert_eq!(html_mount(&c)["RW"], false, "the file's own :ro stays");

    let ticket = UpdateAppSettings::new(rt.clone())
        .execute(&id, AppSettings::default())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);
    let c = inspect("lar-e2e-custom").await;
    assert_eq!(
        c["HostConfig"]["Memory"],
        64 * 1024 * 1024,
        "back to the command's own limit"
    );
    assert!(c["NetworkSettings"]["Networks"].get("lar-shared").is_none());

    let ticket = RemoveApp::new(rt.clone()).execute(&id, true).await.unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);
    let _ = tokio::process::Command::new("docker")
        .args(["network", "rm", "lar-shared"])
        .output()
        .await;
    docker.shutdown.cancel();
}
