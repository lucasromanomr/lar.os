//! End to end against the real Docker daemon: a dangling image, an unused
//! image with two tags, an installed app's image, a `lar-rollback/…` image,
//! an image and a volume used by a running container, and unused, the previous installation and
//! foreign volumes. The preview and the cleanup must remove exactly the
//! dangling and unused images and the unused volume, checked with the CLI.
//!
//! The use cases see only this test's own images and volumes, so other things
//! on the machine are never touched. Needs Docker and root:
//! `cargo test -p lar-server --test docker_space_docker -- --ignored`.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the apps end-to-end tests
mod support {
    pub mod real_docker;
}

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use lar_application::docker_space::{CleanDockerSpace, CleanupLock, DockerSpaceDeps, PreviewCleanup};
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppSource, InstalledApp};
use lar_domain::docker_space::{
    CleanupScope, ContainerRun, DockerImage, DockerInventory, DockerSpace, ItemKind, KeepReason,
};
use lar_infrastructure::apps::BollardEngine;
use support::real_docker::{RealDocker, one_app_catalog};

const BASE: &str = "public.ecr.aws/docker/library/alpine:3";
const PREFIX: &str = "lar-e2e-space";

async fn docker(args: &[&str]) -> String {
    let out = tokio::process::Command::new("docker")
        .args(args)
        .output()
        .await
        .unwrap();
    assert!(
        out.status.success(),
        "docker {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

async fn exists(kind: &str, name: &str) -> bool {
    tokio::process::Command::new("docker")
        .args([kind, "inspect", name])
        .output()
        .await
        .unwrap()
        .status
        .success()
}

/// A new image made from `BASE` with its own label, so it has its own id.
async fn new_image(label: &str, tag: Option<&str>) -> String {
    let src = format!("{PREFIX}-src");
    docker(&["create", "--name", &src, BASE, "true"]).await;
    let change = format!("LABEL lar.e2e={label}");
    let mut args = vec!["commit", "--change", &change, &src];
    if let Some(tag) = tag {
        args.push(tag);
    }
    let id = docker(&args).await;
    docker(&["rm", &src]).await;
    id
}

/// The real Docker, seen through this test's own images and volumes only;
/// every other container counts as running, so nothing else is removed.
struct OnlyOurs {
    real: BollardEngine,
    images: BTreeSet<String>,
    our_container: String,
}

#[async_trait]
impl DockerSpace for OnlyOurs {
    async fn inventory(&self) -> Result<DockerInventory, DomainError> {
        let mut inv = self.real.inventory().await?;
        inv.images.retain(|i| self.images.contains(&i.id));
        inv.volumes.retain(|v| v.name.starts_with(PREFIX));
        for c in &mut inv.containers {
            if c.name != self.our_container {
                c.run = ContainerRun::Active;
            }
        }
        inv.build_cache = Default::default();
        Ok(inv)
    }
    async fn remove_container(&self, id: &str) -> Result<(), DomainError> {
        self.real.remove_container(id).await
    }
    async fn remove_image(&self, image: &DockerImage) -> Result<(), DomainError> {
        self.real.remove_image(image).await
    }
    async fn remove_volume(&self, name: &str) -> Result<(), DomainError> {
        self.real.remove_volume(name).await
    }
    async fn prune_build_cache(&self) -> Result<u64, DomainError> {
        unreachable!("not in scope")
    }
}

async fn clean_up() {
    for args in [
        vec!["rm", "-f", "lar-e2e-space-user", "lar-e2e-space-src"],
        vec![
            "volume",
            "rm",
            "-f",
            "lar-e2e-space-free",
            "lar-e2e-space-used",
            "lar-e2e-space-homeio",
            "lar-e2e-space-other",
        ],
        vec![
            "rmi",
            "-f",
            "lar-e2e-space/img:1",
            "lar-e2e-space/old:1",
            "lar-e2e-space/old:2",
            "lar-e2e-space/app:1",
            "lar-rollback/e2e-space-web:prev",
        ],
    ] {
        let _ = tokio::process::Command::new("docker").args(&args).output().await;
    }
}

#[tokio::test]
#[ignore = "needs Docker and root"]
async fn removes_only_what_the_rules_allow() {
    clean_up().await;
    if !exists("image", BASE).await {
        docker(&["pull", BASE]).await;
    }
    let base = docker(&["image", "inspect", "--format", "{{.Id}}", BASE]).await;
    // Tagged, then the tag moves on: the first build is left dangling.
    let dangling = new_image("1", Some("lar-e2e-space/img:1")).await;
    let rollback = new_image("2", Some("lar-e2e-space/img:1")).await;
    docker(&["tag", "lar-e2e-space/img:1", "lar-rollback/e2e-space-web:prev"]).await;
    let old = new_image("3", Some("lar-e2e-space/old:1")).await;
    docker(&["tag", "lar-e2e-space/old:1", "lar-e2e-space/old:2"]).await;
    let app = new_image("4", Some("lar-e2e-space/app:1")).await;
    for v in ["free", "used", "homeio"] {
        docker(&["volume", "create", &format!("{PREFIX}-{v}")]).await;
    }
    docker(&[
        "volume",
        "create",
        "--label",
        "io.example.owner=1",
        "lar-e2e-space-other",
    ])
    .await;
    docker(&[
        "run",
        "-d",
        "--name",
        "lar-e2e-space-user",
        "-v",
        "lar-e2e-space-used:/data",
        BASE,
        "sleep",
        "300",
    ])
    .await;

    let world = RealDocker::new(one_app_catalog("e2e-space", String::new(), 18099, "1")).await;
    let id = AppId::parse("e2e-space").unwrap();
    world
        .rt
        .repo
        .save(&InstalledApp {
            id: id.clone(),
            name: "e2e".into(),
            icon: None,
            web_port: None,
            web_path: "/".into(),
            web_scheme: Default::default(),
            source: AppSource::Custom,
            version: None,
            installed_at: SystemTime::now(),
            notes: Default::default(),
        })
        .await
        .unwrap();
    world
        .rt
        .files
        .write_compose(&id, "services:\n  web:\n    image: lar-e2e-space/app:1\n")
        .await
        .unwrap();
    let deps = DockerSpaceDeps {
        space: Arc::new(OnlyOurs {
            real: BollardEngine::connect(),
            images: [&base, &dangling, &rollback, &old, &app]
                .into_iter()
                .cloned()
                .collect(),
            our_container: "lar-e2e-space-user".into(),
        }),
        apps: world.rt.repo.clone(),
        files: world.rt.files.clone(),
        settings: world.rt.settings.clone(),
        running: Arc::new(CleanupLock::default()),
    };
    let scope = CleanupScope {
        images: true,
        volumes: true,
        ..CleanupScope::default()
    };

    let plan = PreviewCleanup::new(deps.clone()).execute(scope).await.unwrap();
    let removing: BTreeSet<&str> = plan.remove.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(
        removing,
        BTreeSet::from([dangling.as_str(), old.as_str(), "lar-e2e-space-free"])
    );
    let reason = |id: &str| plan.kept.iter().find(|k| k.item.id == id).map(|k| k.reason);
    assert_eq!(reason(&rollback), Some(KeepReason::Rollback));
    assert_eq!(reason(&app), Some(KeepReason::AppImage));
    assert_eq!(reason(&base), Some(KeepReason::InUse));
    assert_eq!(reason("lar-e2e-space-used"), Some(KeepReason::InUse));
    assert_eq!(reason("lar-e2e-space-homeio"), Some(KeepReason::Legacy));
    assert_eq!(reason("lar-e2e-space-other"), Some(KeepReason::UnknownOwner));
    assert!(exists("image", &dangling).await, "the preview removes nothing");

    let report = CleanDockerSpace::new(deps).execute(scope).await.unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(
        report
            .removed
            .iter()
            .filter(|i| i.kind == ItemKind::Image)
            .count(),
        2
    );
    assert!(!exists("image", &dangling).await);
    assert!(!exists("image", &old).await);
    assert!(!exists("volume", "lar-e2e-space-free").await);
    for kept in [&rollback, &app, &base] {
        assert!(exists("image", kept).await, "{kept}");
    }
    for kept in [
        "lar-e2e-space-used",
        "lar-e2e-space-homeio",
        "lar-e2e-space-other",
    ] {
        assert!(exists("volume", kept).await, "{kept}");
    }
    clean_up().await;
}
