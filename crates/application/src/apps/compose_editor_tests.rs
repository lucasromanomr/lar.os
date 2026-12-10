//! Reading, checking, saving and resetting an app's compose file.

use lar_domain::apps::{AppId, AppOverrides, AppSettings, EnvOverride, JobPhase};

use super::fakes::{World, installed_store_app, store_app};
use super::{CheckAppCompose, EditAppCompose, GetAppCompose, ResetAppCompose, UpdateApp};

const FILE: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n";
const EDIT: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n    privileged: true\n  cache:\n    image: redis:7\n";

fn world() -> (World, AppId) {
    let world = World::new(vec![store_app("web", &FILE.replace("nginx:1", "nginx:2"))]);
    world.install(installed_store_app("web"), FILE);
    (world, AppId::parse("web").unwrap())
}

#[tokio::test]
async fn checks_without_changing_anything() {
    let (world, id) = world();
    let check = CheckAppCompose::new(world.runtime());
    let ok = check.execute(&id, EDIT).await.unwrap();
    assert!(ok.errors.is_empty() && ok.permissions.privileged);
    let broken = check.execute(&id, "services: [").await.unwrap();
    assert_eq!(broken.errors.len(), 1);
    assert_eq!(broken.errors[0].code, "compose_file_broken");
    world.taken(&[9000]);
    let busy = check
        .execute(&id, "services:\n  web:\n    image: x\n    ports: ['9000:80']\n")
        .await
        .unwrap();
    assert_eq!(busy.errors[0].code, "app_port_in_use", "{:?}", busy.errors);
    assert_eq!(busy.errors[0].params[0], ("port", "9000".to_owned()));
    assert_eq!(world.compose_of("web").as_deref(), Some(FILE));
}

#[tokio::test]
async fn saves_an_edit_and_resets_to_the_original() {
    let (world, id) = world();
    let get = GetAppCompose::new(world.runtime());
    assert!(!get.execute(&id).await.unwrap().edited);
    EditAppCompose::new(world.runtime())
        .execute(&id, EDIT)
        .await
        .unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    assert!(world.compose_of("web").unwrap().contains("redis:7"));
    let read = get.execute(&id).await.unwrap();
    assert!(read.edited && read.yaml.contains("redis:7"));
    ResetAppCompose::new(world.runtime()).execute(&id).await.unwrap();
    world.settle().await;
    assert!(!world.compose_of("web").unwrap().contains("redis"));
    assert!(!get.execute(&id).await.unwrap().edited);
    let again = ResetAppCompose::new(world.runtime()).execute(&id).await;
    assert_eq!(again.unwrap_err().code(), Some("app_compose_not_edited"));
}

#[tokio::test]
async fn a_failed_edit_puts_the_previous_file_back() {
    let (world, id) = world();
    world.fail_pull("redis:7");
    EditAppCompose::new(world.runtime())
        .execute(&id, EDIT)
        .await
        .unwrap();
    world.settle().await;
    let job = world.last_job();
    assert_eq!(job.phase, JobPhase::Failed);
    assert!(job.error.unwrap().contains("previous one is back"));
    assert!(!world.compose_of("web").unwrap().contains("redis"));
    assert!(
        !GetAppCompose::new(world.runtime())
            .execute(&id)
            .await
            .unwrap()
            .edited
    );
}

#[tokio::test]
async fn refuses_an_edit_that_drops_a_service_the_settings_use() {
    let (world, id) = world();
    world.set_settings(
        "web",
        AppSettings {
            overrides: AppOverrides {
                env: vec![EnvOverride {
                    service: "web".into(),
                    name: "A".into(),
                    value: "1".into(),
                }],
                ..AppOverrides::default()
            },
            ..AppSettings::default()
        },
    );
    let other = "services:\n  app:\n    image: nginx:1\n";
    let refused = EditAppCompose::new(world.runtime()).execute(&id, other).await;
    assert_eq!(refused.unwrap_err().code(), Some("app_service_unknown"));
}

#[tokio::test]
async fn store_updates_keep_an_edited_file() {
    let (world, id) = world();
    EditAppCompose::new(world.runtime())
        .execute(&id, EDIT)
        .await
        .unwrap();
    world.settle().await;
    UpdateApp::new(world.runtime()).execute(&id, None).await.unwrap();
    world.settle().await;
    let running = world.compose_of("web").unwrap();
    assert!(
        running.contains("nginx:1") && running.contains("redis:7"),
        "{running}"
    );
}
