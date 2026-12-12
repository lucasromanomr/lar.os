use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lar_domain::DomainError;
use lar_domain::apps::{
    AppDependency, AppId, AppRepository, ContainerAction, ContainerEngine, DependencyGraph,
};

/// Use case: start, stop or restart every container of an installed app.
#[derive(Clone)]
pub struct ControlApp {
    repo: Arc<dyn AppRepository>,
    engine: Arc<dyn ContainerEngine>,
    storage: Option<Arc<dyn lar_domain::apps::AppFiles>>,
    board: Option<Arc<super::JobBoard>>,
    active: Arc<Mutex<BTreeMap<AppId, Option<AppId>>>>,
}

impl std::fmt::Debug for ControlApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControlApp").finish_non_exhaustive()
    }
}

impl ControlApp {
    pub fn new(repo: Arc<dyn AppRepository>, engine: Arc<dyn ContainerEngine>) -> Self {
        Self {
            repo,
            engine,
            board: None,
            storage: None,
            active: Arc::default(),
        }
    }

    /// Serialize administrative actions and automations with backup and update jobs.
    pub fn with_storage(mut self, rt: &super::AppsRuntime) -> Self {
        self.board = Some(rt.board.clone());
        self.storage = Some(rt.files.clone());
        self
    }

    pub async fn dependencies(&self, id: &AppId) -> Result<Vec<AppDependency>, DomainError> {
        super::require(self.repo.as_ref(), id).await?;
        Ok(self.repo.dependencies().await?.0.remove(id).unwrap_or_default())
    }

    pub async fn set_dependencies(&self, id: &AppId, links: &[AppDependency]) -> Result<(), DomainError> {
        let _operation = self.reserve(id)?;
        DependencyGraph::check_links(id, links)?;
        self.repo.set_dependencies(id, links).await
    }

    /// Snapshot without holding a mutex across a Docker or database operation.
    pub fn waiting_for(&self, id: &AppId) -> Option<AppId> {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()
            .flatten()
    }

    fn reserve<'a>(&'a self, id: &'a AppId) -> Result<Operation<'a>, DomainError> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if active.contains_key(id) {
            return Err(DomainError::conflict(
                "app_dependency_busy",
                "an app action is in progress",
            ));
        }
        let claim = self.board.as_ref().map(|board| board.reserve(id)).transpose()?;
        active.insert(id.clone(), None);
        Ok(Operation {
            control: self,
            id,
            _claim: claim,
        })
    }

    pub async fn execute(&self, id: &AppId, action: ContainerAction) -> Result<(), DomainError> {
        let operation = self.reserve(id)?;
        super::require(self.repo.as_ref(), id).await?;
        if action != ContainerAction::Stop {
            self.check_storage(id).await?;
            let links = self.repo.dependencies().await?;
            let order = links.startup(id)?;
            if !order.is_empty() {
                self.prepare(&operation, &order).await?;
            }
        }
        self.engine.control(&id.project(), action).await
    }

    async fn check_storage(&self, id: &AppId) -> Result<(), DomainError> {
        let Some(files) = &self.storage else { return Ok(()) };
        let Some(active) = files.active_data(id).await? else {
            return Ok(());
        };
        // A move can be interrupted after recording the new disk but before
        // Compose replaces the stopped containers. Start reuses those mounts.
        let original = files.data_dir(id);
        let sources = self.engine.project_bind_sources(&id.project()).await?;
        if !sources.iter().any(|path| path.starts_with(&active))
            || sources.iter().any(|path| path.starts_with(&original))
        {
            return Err(DomainError::conflict(
                "app_storage_mismatch",
                "the containers do not use the active data folder",
            )
            .with("app", id));
        }
        Ok(())
    }

    async fn prepare(&self, operation: &Operation<'_>, order: &[AppId]) -> Result<(), DomainError> {
        const BUDGET: Duration = Duration::from_secs(30);
        // Check every installation before starting any. Reservations also keep
        // a concurrent manual Stop from racing a database's health check.
        let _reserved = order
            .iter()
            .map(|id| self.reserve(id))
            .collect::<Result<Vec<_>, _>>()?;
        let installed = self.repo.list().await?;
        for id in order {
            if !installed.iter().any(|app| &app.id == id) {
                return Err(
                    DomainError::conflict("app_dependency_missing", "dependency missing").with("app", id),
                );
            }
            self.check_storage(id).await?;
        }
        let start = Instant::now();
        for id in order {
            operation.waiting(Some(id.clone()));
            let remaining = BUDGET.saturating_sub(start.elapsed());
            let ready = !remaining.is_zero()
                && self
                    .engine
                    .prepare_dependency(&id.project(), remaining)
                    .await
                    .map_err(|_| {
                        DomainError::unavailable_rule("app_dependency_failed", "dependency unavailable")
                            .with("app", id)
                    })?;
            if !ready {
                return Err(
                    DomainError::unavailable_rule("app_dependency_timeout", "dependency timeout")
                        .with("app", id),
                );
            }
        }
        operation.waiting(None);
        Ok(())
    }
}

/// Dropping a request, including cancellation while awaiting Docker, clears its status.
struct Operation<'a> {
    _claim: Option<super::job_board::AppReservation>,
    control: &'a ControlApp,
    id: &'a AppId,
}

impl Operation<'_> {
    fn waiting(&self, target: Option<AppId>) {
        let mut active = self.control.active.lock().unwrap_or_else(|e| e.into_inner());
        active.insert(self.id.clone(), target);
    }
}

impl Drop for Operation<'_> {
    fn drop(&mut self) {
        let mut active = self.control.active.lock().unwrap_or_else(|e| e.into_inner());
        active.remove(self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{Engine, Repo, app};
    use super::*;

    #[tokio::test]
    async fn controls_known_apps_only() {
        let engine = Arc::new(Engine {
            containers: Some(vec![]),
            ..Default::default()
        });
        let control = ControlApp::new(Arc::new(Repo(vec![app("blog")])), engine.clone());
        control
            .execute(&AppId::parse("blog").unwrap(), ContainerAction::Restart)
            .await
            .unwrap();
        assert_eq!(*engine.calls.lock().unwrap(), ["Restart lar-blog"]);

        let err = control
            .execute(&AppId::parse("nope").unwrap(), ContainerAction::Stop)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}

#[cfg(test)]
#[path = "control_dependency_tests.rs"]
mod dependency_tests;
