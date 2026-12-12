use lar_domain::apps::{ContainerState, JobPhase};

use super::*;
use crate::apps::fakes::{Engine, World, container, installed_store_app};

const YAML: &str = "services:\n  web:\n    image: demo:1\n    volumes: ['/files/AppData/web:/db', '/files/Media:/media:ro']\n";

async fn setup() -> (World, MoveAppData, Arc<Engine>, AppId) {
    let world = World::new(vec![]);
    let id = AppId::parse("web").unwrap();
    world.install(installed_store_app("web"), YAML);
    let engine = Arc::new(Engine {
        containers: Some(vec![container("web", Some("lar-web"), ContainerState::Running)]),
        ..Default::default()
    });
    let mut rt = world.runtime();
    rt.files.write_base(&id, YAML).await.unwrap();
    rt.engine = engine.clone();
    (world, MoveAppData::new(rt, Arc::default()), engine, id)
}

#[tokio::test]
async fn takes_the_backup_reservation_and_preserves_the_logical_file() {
    let (world, mover, engine, id) = setup().await;
    mover.execute(&id, "a1".into()).await.unwrap();
    assert!(Activity::claim(&mover.activity).is_err());
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    assert_eq!(*engine.calls.lock().unwrap(), ["Stop lar-web"]);
    assert_eq!(
        mover.location(&id).await.unwrap().as_deref(),
        Some("Volumes/SSD/app/data")
    );
    let active = world.compose_of("web").unwrap();
    assert!(active.contains("/files/Volumes/SSD/app/data"));
    assert!(active.contains("/files/Media:/media:ro"));
    assert_eq!(
        mover.rt.files.read_base(&id).await.unwrap().as_deref(),
        Some(YAML)
    );
    assert!(Activity::claim(&mover.activity).is_ok());
}

#[tokio::test]
async fn disk_loss_or_failed_launch_returns_to_the_original_compose_and_folder() {
    for failure in ["bad", "a1"] {
        let (world, mover, _, id) = setup().await;
        if failure == "a1" {
            world.fail_up();
        }
        mover.execute(&id, failure.into()).await.unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Failed);
        assert_ne!(world.last_job().error_code, Some("app_move_recovery_failed"));
        assert!(mover.location(&id).await.unwrap().is_none());
        assert_eq!(world.compose_of("web").unwrap(), YAML);
        assert_eq!(world.calls().last().unwrap(), "up lar-web");
    }
}

#[tokio::test]
async fn a_client_cannot_choose_a_path_or_interrupt_a_backup() {
    let (world, mover, engine, id) = setup().await;
    assert!(mover.execute(&id, "../escape".into()).await.is_err());
    let _guard = Activity::claim(&mover.activity).unwrap();
    assert!(mover.execute(&id, "a1".into()).await.is_err());
    world.settle().await;
    assert!(engine.calls.lock().unwrap().is_empty());
}
