use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppFiles, AppId, AppRecord, AppRepository, ComposeRunner, InstallStatus, TaskRunner};

use super::deploy;

/// Use case: download newer images of an installed app and recreate its
/// containers (`pull`, then `up`), in the background like an install.
#[derive(Clone)]
pub struct UpdateApp {
    compose: Arc<dyn ComposeRunner>,
    files: Arc<dyn AppFiles>,
    repo: Arc<dyn AppRepository>,
    tasks: Arc<dyn TaskRunner>,
}

impl std::fmt::Debug for UpdateApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateApp").finish_non_exhaustive()
    }
}

impl UpdateApp {
    pub fn new(
        compose: Arc<dyn ComposeRunner>,
        files: Arc<dyn AppFiles>,
        repo: Arc<dyn AppRepository>,
        tasks: Arc<dyn TaskRunner>,
    ) -> Self {
        Self {
            compose,
            files,
            repo,
            tasks,
        }
    }

    pub async fn execute(&self, id: &str) -> Result<AppRecord, DomainError> {
        let app_id = AppId::parse(id)?;
        let mut record = self
            .repo
            .get(&app_id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("app \"{id}\"")))?;
        if record.status.is_busy() {
            return Err(DomainError::Conflict(format!(
                "{} is still being installed or updated",
                record.name
            )));
        }
        let files = self.files.files(&app_id).await?;
        if files.is_empty() {
            return Err(DomainError::NotFound(format!("compose file of app \"{id}\"")));
        }
        record.status = InstallStatus::Pulling;
        self.repo.set_status(&app_id, &record.status).await?;
        let task = deploy(self.repo.clone(), self.compose.clone(), app_id, files);
        self.tasks.spawn(Box::pin(task));
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::RenderSettings;

    use super::*;
    use crate::apps::fakes::{FakeCompose, FakeFiles, FakeRepo, HeldTasks, record_for};

    fn update(
        repo: FakeRepo,
        files: FakeFiles,
    ) -> (UpdateApp, Arc<FakeCompose>, Arc<FakeRepo>, Arc<HeldTasks>) {
        let (compose, repo, tasks) = (
            Arc::new(FakeCompose::default()),
            Arc::new(repo),
            Arc::new(HeldTasks::default()),
        );
        let use_case = UpdateApp::new(compose.clone(), Arc::new(files), repo.clone(), tasks.clone());
        (use_case, compose, repo, tasks)
    }

    async fn files_for(id: &str) -> FakeFiles {
        let files = FakeFiles::default();
        let settings = RenderSettings {
            vars: vec![],
            ports: Default::default(),
        };
        files
            .write(&AppId::parse(id).unwrap(), "", &settings)
            .await
            .unwrap();
        files
    }

    #[tokio::test]
    async fn pulls_and_restarts_in_the_background() {
        let repo = FakeRepo::with([record_for("gitea", InstallStatus::Ready)]);
        let (update, compose, repo, tasks) = update(repo, files_for("gitea").await);
        let record = update.execute("gitea").await.unwrap();
        assert_eq!(record.status, InstallStatus::Pulling);
        tasks.run_all().await;
        assert_eq!(repo.status("gitea"), Some(InstallStatus::Ready));
        assert_eq!(*compose.calls.lock().unwrap(), ["pull gitea 1", "up gitea 1"]);
    }

    #[tokio::test]
    async fn refuses_unknown_busy_or_fileless_apps() {
        let repo = FakeRepo::with([
            record_for("busy", InstallStatus::Starting),
            record_for("nofile", InstallStatus::Ready),
        ]);
        let (update, _, _, tasks) = update(repo, files_for("busy").await);
        assert!(matches!(
            update.execute("nope").await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            update.execute("busy").await,
            Err(DomainError::Conflict(_))
        ));
        assert!(matches!(
            update.execute("nofile").await,
            Err(DomainError::NotFound(_))
        ));
        assert_eq!(tasks.len(), 0);
    }
}
