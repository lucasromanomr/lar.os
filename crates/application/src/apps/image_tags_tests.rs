//! A tag selection must be consistent through reconfiguration, updates and pinning.

use std::sync::Arc;

use lar_domain::apps::{AppId, AppOverrides, AppSettings, ImagePolicy, ImageRef, ImageTagOverride, JobPhase};

use super::fakes::{World, installed_store_app, store_app};
use super::{
    CheckUpdates, EditAppCompose, GetAppSettings, GetAppVersions, RollbackApp, UpdateApp, UpdateAppSettings,
};

const V1: &str = "services:\n  web: {image: 'nginx:1'}\n  worker: {image: 'worker:1'}\n";
const V2: &str = "services:\n  web: {image: 'nginx:2'}\n  worker: {image: 'worker:2'}\n";
const DIGEST: &str = "services:\n  web: {image: 'nginx@sha256:abc'}\n";

fn world(store: &str) -> (World, AppId) {
    let world = World::new(vec![store_app("web", store)]);
    world.install(installed_store_app("web"), V1);
    (world, AppId::parse("web").unwrap())
}

fn tagged(tag: &str) -> AppSettings {
    AppSettings {
        overrides: AppOverrides {
            image_tags: vec![ImageTagOverride {
                service: "web".into(),
                tag: tag.into(),
            }],
            ..Default::default()
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn pulls_before_reconfiguring_and_clears_back_to_the_unmodified_file() {
    let (world, id) = world(V2);
    let update = UpdateAppSettings::new(world.runtime());
    update.execute(&id, tagged("1.5")).await.unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    assert_eq!(
        world.calls(),
        ["save-settings web", "pull nginx:1.5", "up lar-web"]
    );
    let current = world.compose_of("web").unwrap();
    assert!(current.contains("nginx:1.5") && current.contains("worker:1"));
    let saved = GetAppSettings::new(world.runtime()).execute(&id).await.unwrap();
    assert_eq!(saved.file_services[0].image_tag.as_deref(), Some("1"));
    assert_eq!(saved.settings, tagged("1.5"));
    update.execute(&id, AppSettings::default()).await.unwrap();
    world.settle().await;
    let restored = world.compose_of("web").unwrap();
    assert!(restored.contains("nginx:1") && !restored.contains("nginx:1.5"));
}

#[tokio::test]
async fn unavailable_or_incompatible_images_leave_the_app_running_and_restore_settings() {
    for unavailable in [true, false] {
        let (world, id) = world(V2);
        if unavailable {
            world.fail_pull("nginx:next");
        } else {
            world.downloaded_platform("nginx:next", "windows/amd64");
        }
        UpdateAppSettings::new(world.runtime())
            .execute(&id, tagged("next"))
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Failed);
        let code = if unavailable {
            "app_image_tag_pull_failed"
        } else {
            "app_image_platform_unsupported"
        };
        assert_eq!(world.last_job().error_code, Some(code));
        assert_eq!(
            world.calls(),
            ["save-settings web", "pull nginx:next", "save-settings web"]
        );
        assert_eq!(
            world.runtime().settings.get(&id).await.unwrap(),
            AppSettings::default()
        );
        assert_eq!(world.compose_of("web").unwrap(), V1);
    }
}

#[tokio::test]
async fn a_failed_start_restores_the_last_selected_tag() {
    let (world, id) = world(V2);
    let update = UpdateAppSettings::new(world.runtime());
    update.execute(&id, tagged("working")).await.unwrap();
    world.settle().await;
    world.fail_up();
    update.execute(&id, tagged("bad")).await.unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Failed);
    assert_eq!(
        world.runtime().settings.get(&id).await.unwrap(),
        tagged("working")
    );
    assert!(world.compose_of("web").unwrap().contains("nginx:working"));
}

#[tokio::test]
async fn pins_the_chosen_tag_and_requires_unpinning_before_changing_it() {
    let (world, id) = world(V2);
    let update = UpdateAppSettings::new(world.runtime());
    let pinned = AppSettings {
        image_policy: ImagePolicy::Pinned(Default::default()),
        ..tagged("chosen")
    };
    assert_eq!(
        update.execute(&id, pinned.clone()).await.unwrap_err().code(),
        Some("app_image_tag_pinned")
    );
    update.execute(&id, tagged("chosen")).await.unwrap();
    world.settle().await;
    world.digests("nginx:chosen", "nginx@sha256:old", "sha256:new");
    update.execute(&id, pinned).await.unwrap();
    world.settle().await;
    assert!(world.compose_of("web").unwrap().contains("nginx@sha256:old"));
    assert_eq!(
        update.execute(&id, tagged("other")).await.unwrap_err().code(),
        Some("app_image_tag_pinned")
    );
    UpdateApp::new(world.runtime()).execute(&id, None).await.unwrap();
    world.settle().await;
    let policy = world.runtime().settings.get(&id).await.unwrap().image_policy;
    assert_eq!(
        policy
            .pin_for("web", &ImageRef::parse("nginx:chosen"))
            .unwrap()
            .digest
            .as_deref(),
        Some("sha256:new")
    );
    update.execute(&id, tagged("chosen")).await.unwrap();
    world.settle().await;
    assert!(world.compose_of("web").unwrap().contains("nginx:chosen"));
}

#[tokio::test]
async fn checks_and_updates_the_selected_tag_without_replacing_the_catalog_default() {
    let (world, id) = world(V2);
    let update = UpdateAppSettings::new(world.runtime());
    update.execute(&id, tagged("latest")).await.unwrap();
    world.settle().await;
    world.digests("nginx:latest", "nginx@sha256:old", "sha256:new");
    let check = Arc::new(CheckUpdates::new(world.runtime()));
    let found = check.execute().await.unwrap();
    assert_eq!(found[0].newer_images, ["nginx:latest"]);
    let versions = GetAppVersions::new(world.runtime(), check);
    let current = versions.execute(&id).await.unwrap();
    assert_eq!(current.services[0].tag.as_deref(), Some("latest"));
    assert!(current.services[0].available.is_some());
    UpdateApp::new(world.runtime()).execute(&id, None).await.unwrap();
    world.settle().await;
    let live = world.compose_of("web").unwrap();
    assert!(live.contains("nginx:latest") && live.contains("worker:2"));
    assert!(!world.calls().contains(&"pull nginx:2".to_owned()));
    update.execute(&id, AppSettings::default()).await.unwrap();
    world.settle().await;
    assert!(world.compose_of("web").unwrap().contains("nginx:2"));
    let current = versions.execute(&id).await.unwrap();
    assert!(current.services[0].available.is_none());
}

#[tokio::test]
async fn a_digest_in_a_replacement_file_cannot_be_silently_changed() {
    let (world, id) = world(DIGEST);
    world.set_settings("web", tagged("chosen"));
    let update = UpdateApp::new(world.runtime())
        .execute(&id, None)
        .await
        .unwrap_err();
    let edit = EditAppCompose::new(world.runtime())
        .execute(&id, DIGEST)
        .await
        .unwrap_err();
    for error in [update, edit] {
        assert_eq!(error.code(), Some("app_image_tag_unsupported"));
    }
    assert!(world.calls().is_empty());
}

#[tokio::test]
async fn a_failed_update_restores_the_alias_to_the_selected_tag() {
    let (world, id) = world(V2);
    UpdateAppSettings::new(world.runtime())
        .execute(&id, tagged("stable"))
        .await
        .unwrap();
    world.settle().await;
    world.fail_up();
    UpdateApp::new(world.runtime()).execute(&id, None).await.unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Failed);
    assert!(
        world
            .calls()
            .contains(&"tag nginx:stable lar-rollback/web-web:prev".into())
    );
    assert!(
        world
            .calls()
            .contains(&"tag lar-rollback/web-web:prev nginx:stable".into())
    );
    let current = world.compose_of("web").unwrap();
    assert!(current.contains("nginx:stable") && current.contains("worker:1"));
}

#[tokio::test]
async fn manual_rollback_never_redirects_a_tag_chosen_after_the_update() {
    let (world, id) = world(V2);
    let update = UpdateAppSettings::new(world.runtime());
    update.execute(&id, tagged("stable")).await.unwrap();
    world.settle().await;
    UpdateApp::new(world.runtime()).execute(&id, None).await.unwrap();
    world.settle().await;
    update.execute(&id, tagged("other")).await.unwrap();
    world.settle().await;
    RollbackApp::new(world.runtime()).execute(&id).await.unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    assert!(
        !world
            .calls()
            .contains(&"tag lar-rollback/web-web:prev nginx:other".into())
    );
    assert!(
        world
            .calls()
            .contains(&"tag lar-rollback/web-worker:prev worker:1".into())
    );
    let current = world.compose_of("web").unwrap();
    assert!(current.contains("nginx:other") && current.contains("worker:1"));
    let saved = GetAppSettings::new(world.runtime()).execute(&id).await.unwrap();
    assert_eq!(saved.file_services[0].image_tag.as_deref(), Some("1"));
}
