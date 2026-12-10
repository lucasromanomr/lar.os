use std::collections::HashMap;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, AppRepository, AppStatus, ComposeProject, ContainerEngine, InstalledApp,
};

/// An installed app with what Docker says about it.
#[derive(Debug, Clone, PartialEq)]
pub struct AppView {
    pub app: InstalledApp,
    pub status: AppStatus,
    pub containers: Vec<AppContainer>,
}

/// Everything the Apps screen shows.
#[derive(Debug, Clone, PartialEq)]
pub struct AppsOverview {
    /// `false` when Docker could not be reached; apps then read `Unknown`.
    pub docker_available: bool,
    pub apps: Vec<AppView>,
    /// Containers outside any `lar-*` project (made by hand or by another tool).
    pub other_containers: Vec<AppContainer>,
}

/// Use case: installed apps with their live state, plus the containers the LarOS
/// does not manage.
#[derive(Clone)]
pub struct ListApps {
    repo: Arc<dyn AppRepository>,
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for ListApps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListApps").finish_non_exhaustive()
    }
}

impl ListApps {
    pub fn new(repo: Arc<dyn AppRepository>, engine: Arc<dyn ContainerEngine>) -> Self {
        Self { repo, engine }
    }

    pub async fn execute(&self) -> Result<AppsOverview, DomainError> {
        let installed = self.repo.list().await?;
        let containers = match self.engine.list_containers().await {
            Ok(c) => c,
            Err(DomainError::Unavailable(_)) => {
                let apps = installed
                    .into_iter()
                    .map(|app| AppView {
                        app,
                        status: AppStatus::Unknown,
                        containers: vec![],
                    })
                    .collect();
                return Ok(AppsOverview {
                    docker_available: false,
                    apps,
                    other_containers: vec![],
                });
            }
            Err(e) => return Err(e),
        };

        let mut by_project: HashMap<String, Vec<AppContainer>> = HashMap::new();
        let mut other_containers = Vec::new();
        for c in containers {
            // A lar-* project without a record (left over from an interrupted removal)
            // joins the loose containers, so nothing hides.
            match c.project.as_deref().and_then(ComposeProject::app_of) {
                Some(id) if installed.iter().any(|a| a.id == id) => {
                    by_project
                        .entry(id.project().as_str().to_owned())
                        .or_default()
                        .push(c);
                }
                _ => other_containers.push(c),
            }
        }
        let apps = installed
            .into_iter()
            .map(|app| {
                let containers = by_project.remove(app.id.project().as_str()).unwrap_or_default();
                AppView {
                    status: AppStatus::of(&containers),
                    app,
                    containers,
                }
            })
            .collect();
        other_containers.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(AppsOverview {
            docker_available: true,
            apps,
            other_containers,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::ContainerState::*;

    use super::super::fakes::{Engine, Repo, app, container};
    use super::*;

    #[tokio::test]
    async fn joins_containers_to_apps() {
        let engine = Engine {
            containers: Some(vec![
                container("web", Some("lar-blog"), Running),
                container("db", Some("lar-blog"), Exited),
                container("zeta", None, Running),
                container("stray", Some("lar-gone"), Running),
                container("alpha", Some("other"), Exited),
            ]),
            ..Default::default()
        };
        let list = ListApps::new(Arc::new(Repo(vec![app("blog"), app("wiki")])), Arc::new(engine));
        let o = list.execute().await.unwrap();
        assert!(o.docker_available);
        assert_eq!(o.apps.len(), 2);
        assert_eq!(o.apps[0].status, AppStatus::Partial);
        assert_eq!(o.apps[0].containers.len(), 2);
        assert_eq!(o.apps[1].status, AppStatus::Missing);
        let others: Vec<_> = o.other_containers.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(others, ["alpha", "stray", "zeta"]);
    }

    #[tokio::test]
    async fn docker_down_still_lists_apps() {
        let list = ListApps::new(Arc::new(Repo(vec![app("blog")])), Arc::new(Engine::default()));
        let o = list.execute().await.unwrap();
        assert!(!o.docker_available);
        assert_eq!(o.apps[0].status, AppStatus::Unknown);
    }
}
