use super::super::fakes::{Engine, Repo, World, app};
use super::*;
use async_trait::async_trait;
use lar_domain::apps::InstalledApp;

struct WithLinks(Repo, DependencyGraph);

#[async_trait]
impl AppRepository for WithLinks {
    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        self.0.get(id).await
    }

    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        self.0.list().await
    }

    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        unreachable!()
    }

    async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
        unreachable!()
    }

    async fn dependencies(&self) -> Result<DependencyGraph, DomainError> {
        Ok(self.1.clone())
    }
}

fn setup(ready: bool, approved: bool) -> (ControlApp, Arc<Engine>, AppId) {
    let root = app("web").id;
    let graph = DependencyGraph(BTreeMap::from([(
        root.clone(),
        vec![
            AppDependency {
                id: app("metrics").id,
                required: false,
                approved: false,
            },
            AppDependency {
                id: app("db").id,
                required: true,
                approved,
            },
        ],
    )]));
    let repo = Arc::new(WithLinks(Repo(vec![app("web"), app("db")]), graph));
    let engine = Arc::new(Engine {
        containers: ready.then(Vec::new),
        ..Default::default()
    });
    (ControlApp::new(repo, engine.clone()), engine, root)
}

#[tokio::test]
async fn restart_waits_for_a_database_but_stop_leaves_it_alone() {
    let (control, engine, id) = setup(true, true);
    control.execute(&id, ContainerAction::Restart).await.unwrap();
    control.execute(&id, ContainerAction::Stop).await.unwrap();
    assert_eq!(
        *engine.calls.lock().unwrap(),
        ["prepare lar-db", "Restart lar-web", "Stop lar-web"]
    );
    assert!(control.waiting_for(&id).is_none());
}

#[tokio::test]
async fn a_moved_app_needs_the_new_bind_and_no_old_binds_to_start() {
    let (control, engine, id) = setup(true, true);
    let rt = World::new(vec![]).runtime();
    rt.files.move_data(&id, "aa").await.unwrap();
    let control = control.with_storage(&rt);
    let old = "/files/AppData/web/db";
    let new = "/files/Volumes/SSD/app/data/db";
    for sources in [
        vec![],
        vec![old],
        vec![old, new],
        vec!["/files/Volumes/SSD/app/database"],
    ] {
        engine.binds.lock().unwrap().insert(
            id.project().to_string(),
            sources.into_iter().map(Into::into).collect(),
        );
        for action in [ContainerAction::Start, ContainerAction::Restart] {
            let error = control.execute(&id, action).await.unwrap_err();
            assert_eq!(error.code(), Some("app_storage_mismatch"));
        }
    }
    control.execute(&id, ContainerAction::Stop).await.unwrap();
    assert_eq!(*engine.calls.lock().unwrap(), ["Stop lar-web"]);
    engine.binds.lock().unwrap().insert(
        id.project().to_string(),
        vec![new.into(), "/files/AppData/webhook".into()],
    );
    control.execute(&id, ContainerAction::Start).await.unwrap();
    assert_eq!(
        *engine.calls.lock().unwrap(),
        ["Stop lar-web", "prepare lar-db", "Start lar-web"]
    );
}

#[tokio::test]
async fn a_moved_dependency_is_checked_before_starting_any_container() {
    let (control, engine, id) = setup(true, true);
    let rt = World::new(vec![]).runtime();
    let db = app("db").id;
    rt.files.move_data(&db, "aa").await.unwrap();
    let control = control.with_storage(&rt);
    let project = db.project().to_string();
    engine
        .binds
        .lock()
        .unwrap()
        .insert(project.clone(), vec!["/files/AppData/db".into()]);
    let error = control.execute(&id, ContainerAction::Restart).await.unwrap_err();
    assert_eq!(error.code(), Some("app_storage_mismatch"));
    assert!(engine.calls.lock().unwrap().is_empty());
    engine
        .binds
        .lock()
        .unwrap()
        .insert(project, vec!["/files/Volumes/SSD/app/data".into()]);
    control.execute(&id, ContainerAction::Restart).await.unwrap();
    assert_eq!(
        *engine.calls.lock().unwrap(),
        ["prepare lar-db", "Restart lar-web"]
    );
}

#[tokio::test]
async fn no_start_when_unapproved_or_the_database_times_out() {
    let (control, engine, id) = setup(true, false);
    let error = control.execute(&id, ContainerAction::Start).await.unwrap_err();
    assert_eq!(error.code(), Some("app_dependency_approval"));
    assert!(engine.calls.lock().unwrap().is_empty());
    let (control, engine, id) = setup(false, true);
    let error = control.execute(&id, ContainerAction::Start).await.unwrap_err();
    assert_eq!(error.code(), Some("app_dependency_timeout"));
    assert_eq!(*engine.calls.lock().unwrap(), ["prepare lar-db"]);
    assert!(control.waiting_for(&id).is_none());
}

#[test]
fn cancellation_clears_the_current_wait_and_releases_control() {
    let (control, _, id) = setup(true, true);
    let operation = control.reserve(&id).unwrap();
    operation.waiting(Some(app("db").id));
    assert_eq!(control.waiting_for(&id), Some(app("db").id));
    assert!(control.reserve(&id).is_err());
    drop(operation);
    assert_eq!(control.waiting_for(&id), None);
    assert!(control.reserve(&id).is_ok());
}
