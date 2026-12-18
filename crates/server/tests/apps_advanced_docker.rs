//! End to end against the real Docker daemon: an app's host port, environment
//! variable and label set in its settings reach the container; an edited
//! compose file that cannot start goes back to the previous one; a good edit
//! applies, and "back to the original" restores the file the app came with.
//!
//! Needs access to a Docker daemon and Compose: `scripts/ci.sh docker`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with apps_docker.rs, which uses every field
mod support {
    pub mod real_docker;
}

use std::time::SystemTime;

use lar_application::apps::{
    EditAppCompose, GetAppCompose, GetAppSettings, InstallCustomApp, RemoveApp, ResetAppCompose,
    UpdateAppSettings,
};
use lar_domain::apps::{
    AppId, AppOverrides, AppSettings, AppSource, CustomApp, EnvOverride, ImageTagOverride, JobPhase,
    LabelOverride, PortOverride, PortProtocol,
};
use lar_domain::store::Catalog;
use serde_json::Value;
use support::real_docker::RealDocker;

const NAME: &str = "lar-e2e-advanced";
const FILE: &str = "services:
  web:
    image: docker.io/library/nginx:alpine
    container_name: lar-e2e-advanced
    ports: ['18095:80']
    environment:
      FROM_FILE: original
";

async fn inspect() -> Value {
    let out = tokio::process::Command::new("docker")
        .args(["inspect", NAME])
        .output()
        .await
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice::<Value>(&out.stdout).unwrap()[0].clone()
}

fn env(c: &Value) -> Vec<String> {
    c["Config"]["Env"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

fn host_port(c: &Value) -> String {
    c["HostConfig"]["PortBindings"]["80/tcp"][0]["HostPort"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
#[ignore = "needs a Docker daemon and Compose"]
async fn advanced_settings_and_compose_edits() {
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
    let id = AppId::parse(NAME).unwrap();
    let app = CustomApp {
        id: id.clone(),
        name: "E2E advanced".into(),
        icon: None,
        web_port: Some(18095),
        web_path: "/".into(),
        compose: FILE.into(),
        source: AppSource::Custom,
    };
    let ticket = InstallCustomApp::new(rt.clone())
        .execute(app, None)
        .await
        .unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);

    let settings = AppSettings {
        overrides: AppOverrides {
            image_tags: vec![],
            ports: vec![PortOverride {
                service: "web".into(),
                container_port: 80,
                protocol: PortProtocol::Tcp,
                host_port: 18096,
            }],
            env: vec![EnvOverride {
                service: "web".into(),
                name: "FROM_SETTINGS".into(),
                value: "s3cret value".into(),
            }],
            volumes: vec![],
            labels: vec![LabelOverride {
                service: "web".into(),
                key: "example.owner".into(),
                value: "lucas".into(),
            }],
        },
        ..AppSettings::default()
    };
    let ticket = UpdateAppSettings::new(rt.clone())
        .execute(&id, settings.clone())
        .await
        .unwrap()
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "settings: {job:?}");
    let c = inspect().await;
    assert_eq!(host_port(&c), "18096");
    let vars = env(&c);
    assert!(
        vars.contains(&"FROM_SETTINGS=s3cret value".to_owned()),
        "{vars:?}"
    );
    assert!(vars.contains(&"FROM_FILE=original".to_owned()), "{vars:?}");
    assert_eq!(c["Config"]["Labels"]["example.owner"], "lucas");

    // A bad tag fails before Compose runs, leaving the very same container.
    let mut bad = settings.clone();
    bad.overrides.image_tags.push(ImageTagOverride {
        service: "web".into(),
        tag: "no-such-tag-lar".into(),
    });
    let ticket = UpdateAppSettings::new(rt.clone())
        .execute(&id, bad)
        .await
        .unwrap()
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Failed, "missing image: {job:?}");
    assert_eq!(inspect().await["Id"], c["Id"]);
    let saved = GetAppSettings::new(rt.clone()).execute(&id).await.unwrap();
    assert_eq!(saved.settings, settings);

    // An image that does not exist: the job fails and the previous file runs again.
    let broken = FILE.replace("nginx:alpine", "nginx:no-such-tag-lar");
    let ticket = EditAppCompose::new(rt.clone())
        .execute(&id, &broken)
        .await
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Failed, "broken edit: {job:?}");
    let compose = GetAppCompose::new(rt.clone()).execute(&id).await.unwrap();
    assert!(!compose.edited, "{}", compose.yaml);
    assert!(inspect().await["State"]["Running"].as_bool().unwrap());

    let edited = FILE.replace("FROM_FILE: original", "FROM_FILE: edited");
    let ticket = EditAppCompose::new(rt.clone())
        .execute(&id, &edited)
        .await
        .unwrap();
    let job = docker.finished(ticket.job_id).await;
    assert_eq!(job.phase, JobPhase::Done, "edit: {job:?}");
    assert!(GetAppCompose::new(rt.clone()).execute(&id).await.unwrap().edited);
    let c = inspect().await;
    assert!(env(&c).contains(&"FROM_FILE=edited".to_owned()));
    assert_eq!(host_port(&c), "18096", "settings still apply over the edit");

    let ticket = ResetAppCompose::new(rt.clone()).execute(&id).await.unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);
    assert!(!GetAppCompose::new(rt.clone()).execute(&id).await.unwrap().edited);
    assert!(env(&inspect().await).contains(&"FROM_FILE=original".to_owned()));

    let ticket = RemoveApp::new(rt.clone()).execute(&id, true).await.unwrap();
    assert_eq!(docker.finished(ticket.job_id).await.phase, JobPhase::Done);
    docker.shutdown.cancel();
}
