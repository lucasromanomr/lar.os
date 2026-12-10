//! The safety rules of the cleanup plan, case by case.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::apps::ImageRef;

fn image(id: &str, tags: &[&str]) -> DockerImage {
    DockerImage {
        id: id.into(),
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        digests: Vec::new(),
        size: 100,
        shared_size: Some(40),
    }
}

fn container(id: &str, image_id: &str, run: ContainerRun) -> DockerContainer {
    DockerContainer {
        id: id.into(),
        name: id.into(),
        image_id: image_id.into(),
        run,
        size: 10,
        labels: BTreeMap::new(),
        volumes: Vec::new(),
    }
}

fn labelled(mut c: DockerContainer, key: &str, value: &str) -> DockerContainer {
    c.labels.insert(key.into(), value.into());
    c
}

fn in_project(c: DockerContainer, project: &str) -> DockerContainer {
    labelled(c, "com.docker.compose.project", project)
}

fn volume(name: &str, labels: &[(&str, &str)]) -> DockerVolume {
    DockerVolume {
        name: name.into(),
        labels: labels
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        size: Some(1000),
    }
}

fn apps(images: &[&str], projects: &[&str]) -> InstalledImages {
    InstalledImages {
        images: images.iter().map(|r| ImageRef::parse(r)).collect(),
        projects: projects.iter().map(|p| (*p).to_owned()).collect::<BTreeSet<_>>(),
    }
}

fn removed(plan: &CleanupPlan, kind: ItemKind) -> Vec<&str> {
    plan.removing(kind).map(|i| i.id.as_str()).collect()
}

fn kept(plan: &CleanupPlan, id: &str) -> Option<KeepReason> {
    plan.kept.iter().find(|k| k.item.id == id).map(|k| k.reason)
}

#[test]
fn an_unused_image_goes_with_its_unique_size() {
    let inv = DockerInventory {
        images: vec![
            image("sha256:old", &["nginx:1.25"]),
            image("sha256:dangling", &[]),
        ],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, CleanupScope::IMAGES, &InstalledImages::default());
    assert_eq!(removed(&plan, ItemKind::Image), ["sha256:old", "sha256:dangling"]);
    assert_eq!(plan.reclaimable(), 120);
    assert_eq!(plan.remove[1].name, "dangling");
}

#[test]
fn images_used_by_any_container_stay() {
    let inv = DockerInventory {
        images: vec![image("sha256:run", &["a:1"]), image("sha256:stop", &["b:1"])],
        containers: vec![
            container("c1", "sha256:run", ContainerRun::Active),
            container("c2", "sha256:stop", ContainerRun::Stopped),
        ],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, CleanupScope::IMAGES, &InstalledImages::default());
    assert!(plan.remove.is_empty());
    assert_eq!(kept(&plan, "sha256:run"), Some(KeepReason::InUse));
    assert_eq!(kept(&plan, "sha256:stop"), Some(KeepReason::InUse));
}

#[test]
fn an_image_freed_by_a_removed_container_goes_too() {
    let inv = DockerInventory {
        images: vec![image("sha256:stop", &["b:1"])],
        containers: vec![container("c2", "sha256:stop", ContainerRun::Stopped)],
        ..DockerInventory::default()
    };
    let scope = CleanupScope {
        images: true,
        stopped_containers: true,
        ..CleanupScope::default()
    };
    let plan = plan_cleanup(&inv, scope, &InstalledImages::default());
    assert_eq!(removed(&plan, ItemKind::Container), ["c2"]);
    assert_eq!(removed(&plan, ItemKind::Image), ["sha256:stop"]);
    // Containers come first, so their image is free when its turn comes.
    assert_eq!(plan.remove[0].kind, ItemKind::Container);
}

#[test]
fn rollback_images_always_stay() {
    let inv = DockerInventory {
        images: vec![
            image("sha256:rb", &["lar-rollback/immich-server:prev"]),
            image("sha256:both", &["nginx:1.25", "lar-rollback/web-web:prev"]),
        ],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, CleanupScope::ALL, &InstalledImages::default());
    assert_eq!(kept(&plan, "sha256:rb"), Some(KeepReason::Rollback));
    assert_eq!(kept(&plan, "sha256:both"), Some(KeepReason::Rollback));
}

#[test]
fn images_named_by_installed_apps_stay_even_without_containers() {
    let mut pinned = image("sha256:pin", &[]);
    pinned.digests = vec!["ghcr.io/a/b@sha256:ff".into()];
    let inv = DockerInventory {
        images: vec![
            image("sha256:app", &["nginx:latest"]),
            pinned,
            image("sha256:x", &["redis:7"]),
        ],
        ..DockerInventory::default()
    };
    let installed = apps(&["docker.io/library/nginx", "ghcr.io/a/b:1@sha256:ff"], &[]);
    let plan = plan_cleanup(&inv, CleanupScope::IMAGES, &installed);
    assert_eq!(kept(&plan, "sha256:app"), Some(KeepReason::AppImage));
    assert_eq!(kept(&plan, "sha256:pin"), Some(KeepReason::AppImage));
    assert_eq!(removed(&plan, ItemKind::Image), ["sha256:x"]);
}

#[test]
fn legacy_images_stay() {
    let inv = DockerInventory {
        images: vec![
            image("sha256:h", &["homeio/dashboard:2"]),
            image("sha256:c", &["icewhale/casaos-x:1"]),
        ],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, CleanupScope::IMAGES, &InstalledImages::default());
    assert!(plan.remove.is_empty());
    assert_eq!(kept(&plan, "sha256:h"), Some(KeepReason::Legacy));
}

#[test]
fn only_stopped_containers_are_candidates() {
    let inv = DockerInventory {
        containers: vec![
            container("run", "i", ContainerRun::Active),
            container("old", "i", ContainerRun::Stopped),
        ],
        ..DockerInventory::default()
    };
    let scope = CleanupScope {
        stopped_containers: true,
        ..CleanupScope::default()
    };
    let plan = plan_cleanup(&inv, scope, &InstalledImages::default());
    assert_eq!(removed(&plan, ItemKind::Container), ["old"]);
    assert!(plan.kept.is_empty(), "running containers are not listed");
}

#[test]
fn stopped_containers_of_apps_legacy_and_laros_stay() {
    let stopped = |id: &str| container(id, "i", ContainerRun::Stopped);
    let mut parked = stopped("p");
    parked.name = "jellyfin.homeio-parked.unless-stopped".into();
    let inv = DockerInventory {
        containers: vec![
            in_project(stopped("app"), "lar-immich"),
            parked,
            labelled(
                stopped("wd"),
                "com.docker.compose.project.working_dir",
                "/var/lib/casaos/apps/x",
            ),
            labelled(stopped("cf"), "lar.component", "cloudflare-tunnel"),
            in_project(stopped("gone"), "lar-removed"),
        ],
        ..DockerInventory::default()
    };
    let scope = CleanupScope {
        stopped_containers: true,
        ..CleanupScope::default()
    };
    let plan = plan_cleanup(&inv, scope, &apps(&[], &["lar-immich"]));
    assert_eq!(kept(&plan, "app"), Some(KeepReason::InstalledApp));
    assert_eq!(kept(&plan, "p"), Some(KeepReason::Legacy));
    assert_eq!(kept(&plan, "wd"), Some(KeepReason::Legacy));
    assert_eq!(kept(&plan, "cf"), Some(KeepReason::System));
    assert_eq!(removed(&plan, ItemKind::Container), ["gone"]);
}

#[test]
fn a_container_in_a_project_with_a_parked_sibling_is_legacy() {
    let mut parked = in_project(container("p", "i", ContainerRun::Stopped), "media");
    parked.name = "db.homeio-parked.no".into();
    let inv = DockerInventory {
        containers: vec![
            parked,
            in_project(container("web", "i", ContainerRun::Stopped), "media"),
        ],
        ..DockerInventory::default()
    };
    let scope = CleanupScope {
        stopped_containers: true,
        ..CleanupScope::default()
    };
    let plan = plan_cleanup(&inv, scope, &InstalledImages::default());
    assert_eq!(kept(&plan, "web"), Some(KeepReason::Legacy));
}

fn volumes_scope() -> CleanupScope {
    CleanupScope {
        volumes: true,
        ..CleanupScope::default()
    }
}

#[test]
fn anonymous_and_unlabelled_unused_volumes_go() {
    let hex = "a".repeat(64);
    let inv = DockerInventory {
        volumes: vec![
            volume(&hex, &[]),
            volume("scratch", &[]),
            volume("anon", &[("com.docker.volume.anonymous", "")]),
        ],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, volumes_scope(), &InstalledImages::default());
    assert_eq!(
        removed(&plan, ItemKind::Volume),
        [hex.as_str(), "scratch", "anon"]
    );
}

#[test]
fn mounted_volumes_stay_even_by_a_stopped_container() {
    let mut c = container("c", "i", ContainerRun::Stopped);
    c.volumes = vec!["data".into()];
    let inv = DockerInventory {
        volumes: vec![volume("data", &[])],
        containers: vec![c],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, volumes_scope(), &InstalledImages::default());
    assert_eq!(kept(&plan, "data"), Some(KeepReason::InUse));
    // With the container removed in the same cleanup, the volume is free.
    let scope = CleanupScope {
        stopped_containers: true,
        ..volumes_scope()
    };
    let plan = plan_cleanup(&inv, scope, &InstalledImages::default());
    assert_eq!(removed(&plan, ItemKind::Volume), ["data"]);
}

#[test]
fn volumes_of_projects_are_judged_by_the_project() {
    fn project(p: &str) -> [(&str, &str); 1] {
        [("com.docker.compose.project", p)]
    }
    let inv = DockerInventory {
        volumes: vec![
            volume("lar-immich_db", &project("lar-immich")),
            volume("blog_data", &project("blog")),
            volume("old_data", &project("old")),
        ],
        containers: vec![in_project(container("b", "i", ContainerRun::Active), "blog")],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, volumes_scope(), &apps(&[], &["lar-immich"]));
    assert_eq!(kept(&plan, "lar-immich_db"), Some(KeepReason::InstalledApp));
    assert_eq!(kept(&plan, "blog_data"), Some(KeepReason::ProjectActive));
    assert_eq!(removed(&plan, ItemKind::Volume), ["old_data"]);
}

#[test]
fn legacy_volumes_always_stay() {
    let mut parked = in_project(container("p", "i", ContainerRun::Stopped), "media");
    parked.name = "web.homeio-parked.always".into();
    let inv = DockerInventory {
        volumes: vec![
            volume("homeio_db", &[]),
            volume("x", &[("com.docker.compose.project", "Home-IO")]),
            volume("media_cfg", &[("com.docker.compose.project", "media")]),
        ],
        containers: vec![parked],
        ..DockerInventory::default()
    };
    // Even with stopped containers in scope: the parked one is never removed.
    let scope = CleanupScope {
        stopped_containers: true,
        ..volumes_scope()
    };
    let plan = plan_cleanup(&inv, scope, &InstalledImages::default());
    assert!(plan.remove.is_empty(), "{:?}", plan.remove);
    for id in ["homeio_db", "x", "media_cfg"] {
        assert_eq!(kept(&plan, id), Some(KeepReason::Legacy), "{id}");
    }
}

#[test]
fn volumes_from_other_tools_stay() {
    let inv = DockerInventory {
        volumes: vec![volume("portainer_data", &[("io.portainer", "1")])],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, volumes_scope(), &InstalledImages::default());
    assert_eq!(kept(&plan, "portainer_data"), Some(KeepReason::UnknownOwner));
}

#[test]
fn build_cache_goes_whole_and_only_when_asked() {
    let inv = DockerInventory {
        build_cache: BuildCache {
            count: 3,
            size: 500,
            reclaimable: 300,
        },
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, CleanupScope::IMAGES, &InstalledImages::default());
    assert!(plan.remove.is_empty());
    let scope = CleanupScope {
        build_cache: true,
        ..CleanupScope::default()
    };
    let plan = plan_cleanup(&inv, scope, &InstalledImages::default());
    assert_eq!(plan.reclaimable(), 300);
    assert_eq!(removed(&plan, ItemKind::BuildCache), ["build-cache"]);
}

#[test]
fn categories_out_of_scope_are_untouched() {
    let inv = DockerInventory {
        images: vec![image("sha256:x", &[])],
        containers: vec![container("c", "sha256:y", ContainerRun::Stopped)],
        volumes: vec![volume("v", &[])],
        ..DockerInventory::default()
    };
    let plan = plan_cleanup(&inv, CleanupScope::IMAGES, &InstalledImages::default());
    assert_eq!(removed(&plan, ItemKind::Image), ["sha256:x"]);
    assert!(removed(&plan, ItemKind::Container).is_empty());
    assert!(removed(&plan, ItemKind::Volume).is_empty());
}

#[test]
fn the_overview_measures_every_category() {
    let mut used = container("c", "sha256:a", ContainerRun::Active);
    used.volumes = vec!["v1".into()];
    let inv = DockerInventory {
        images: vec![image("sha256:a", &["a:1"]), image("sha256:b", &[])],
        containers: vec![used, container("s", "sha256:a", ContainerRun::Stopped)],
        volumes: vec![volume("v1", &[]), volume("v2", &[])],
        build_cache: BuildCache {
            count: 2,
            size: 50,
            reclaimable: 20,
        },
    };
    let plan = plan_cleanup(&inv, CleanupScope::ALL, &InstalledImages::default());
    let usage = SpaceUsage::measure(&inv, &plan);
    assert_eq!((usage.images.count, usage.images.size), (2, 160));
    assert_eq!((usage.images.unused_count, usage.images.reclaimable), (1, 60));
    assert_eq!(
        (usage.containers.unused_count, usage.containers.reclaimable),
        (1, 10)
    );
    assert_eq!((usage.volumes.unused_count, usage.volumes.reclaimable), (1, 1000));
    assert_eq!(usage.build_cache.reclaimable, 20);
    assert_eq!(usage.reclaimable(), 1090);
}
