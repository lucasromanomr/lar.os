use super::super::fakes::{Engine, Repo, app};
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
