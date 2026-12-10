use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppFiles, AppId, AppRepository, ComposeRunner, ContainerEngine};

/// Use case: remove an installed app: its containers, networks and compose
/// files, and, when asked, its volumes and data folder.
#[derive(Clone)]
pub struct UninstallApp {
    engine: Arc<dyn ContainerEngine>,
    compose: Arc<dyn ComposeRunner>,
    files: Arc<dyn AppFiles>,
    repo: Arc<dyn AppRepository>,
}

impl std::fmt::Debug for UninstallApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UninstallApp").finish_non_exhaustive()
    }
}

impl UninstallApp {
    pub fn new(
        engine: Arc<dyn ContainerEngine>,
        compose: Arc<dyn ComposeRunner>,
        files: Arc<dyn AppFiles>,
        repo: Arc<dyn AppRepository>,
    ) -> Self {
        Self {
            engine,
            compose,
            files,
            repo,
        }
    }

    pub async fn execute(&self, id: &str, delete_data: bool) -> Result<(), DomainError> {
        let app_id = AppId::parse(id)?;
        let record = self.repo.get(&app_id).await?;
        if let Some(r) = record.as_ref().filter(|r| r.status.is_busy()) {
            return Err(DomainError::Conflict(format!(
                "{} is still being installed or updated",
                r.name
            )));
        }
        let project = app_id.project();
        let has_containers = self
            .engine
            .list()
            .await?
            .iter()
            .any(|c| c.project.as_deref() == Some(project.as_str()));
        if record.is_none() && !has_containers {
            return Err(DomainError::NotFound(format!("app \"{id}\"")));
        }
        if has_containers {
            let files = self.files.files(&app_id).await?;
            self.compose.down(&app_id, &files, delete_data).await?;
        }
        self.files.remove(&app_id).await?;
        if delete_data {
            self.files.remove_data(&app_id).await?;
        }
        self.repo.delete(&app_id).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{ContainerState, InstallStatus};

    use super::*;
    use crate::apps::fakes::{FakeCompose, FakeEngine, FakeFiles, FakeRepo, container, record_for};

    fn uninstall(
        engine: FakeEngine,
        repo: FakeRepo,
    ) -> (UninstallApp, Arc<FakeCompose>, Arc<FakeFiles>, Arc<FakeRepo>) {
        let (compose, files, repo) = (
            Arc::new(FakeCompose::default()),
            Arc::new(FakeFiles::default()),
            Arc::new(repo),
        );
        let use_case = UninstallApp::new(Arc::new(engine), compose.clone(), files.clone(), repo.clone());
        (use_case, compose, files, repo)
    }

    fn running(project: &str) -> FakeEngine {
        FakeEngine {
            containers: vec![container("web", Some(project), ContainerState::Running, None)],
            ..FakeEngine::default()
        }
    }

    #[tokio::test]
    async fn removes_containers_files_and_record_keeping_data() {
        let repo = FakeRepo::with([record_for("gitea", InstallStatus::Ready)]);
        let (uninstall, compose, files, repo) = uninstall(running("lar-gitea"), repo);
        uninstall.execute("gitea", false).await.unwrap();
        assert_eq!(*compose.calls.lock().unwrap(), ["down gitea 0 false"]);
        assert_eq!(*files.calls.lock().unwrap(), ["remove gitea"]);
        assert_eq!(repo.status("gitea"), None);
    }

    #[tokio::test]
    async fn can_delete_data_too() {
        let (uninstall, compose, files, _) = uninstall(running("lar-gitea"), FakeRepo::default());
        uninstall.execute("gitea", true).await.unwrap();
        assert_eq!(*compose.calls.lock().unwrap(), ["down gitea 0 true"]);
        assert_eq!(
            *files.calls.lock().unwrap(),
            ["remove gitea", "remove_data gitea"]
        );
    }

    #[tokio::test]
    async fn failed_install_without_containers_skips_compose() {
        let repo = FakeRepo::with([record_for("gitea", InstallStatus::Failed("x".into()))]);
        let (uninstall, compose, _, repo) = uninstall(FakeEngine::default(), repo);
        uninstall.execute("gitea", false).await.unwrap();
        assert!(compose.calls.lock().unwrap().is_empty());
        assert_eq!(repo.status("gitea"), None);
    }

    #[tokio::test]
    async fn refuses_unknown_and_busy_apps() {
        let repo = FakeRepo::with([record_for("busy", InstallStatus::Pulling)]);
        let (uninstall, _, _, _) = uninstall(FakeEngine::default(), repo);
        assert!(matches!(
            uninstall.execute("nope", false).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            uninstall.execute("busy", false).await,
            Err(DomainError::Conflict(_))
        ));
    }
}
