use std::collections::HashMap;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, AppPresence, AppRepository, AppSettingsRepository, AppStatus, ComposeProject,
    ContainerEngine, InstalledApp, Job, JobPhase,
};

use super::JobBoard;

/// An installed app with what Docker says about it.
#[derive(Debug, Clone, PartialEq)]
pub struct AppView {
    /// The record, with the name and icon the user chose in place of its own.
    pub app: InstalledApp,
    /// Whether the name is the user's.
    pub custom_name: bool,
    /// Whether the icon is the user's.
    pub custom_icon: bool,
    /// Whether the user wants the app's page in a LarOS window.
    pub open_in_window: bool,
    pub status: AppStatus,
    /// What the app's icon shows: its job while one runs, else its state.
    pub presence: AppPresence,
    /// The job working on the app now, if any.
    pub job: Option<Job>,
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
    settings: Arc<dyn AppSettingsRepository>,
    board: Arc<JobBoard>,
}

impl std::fmt::Debug for ListApps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListApps").finish_non_exhaustive()
    }
}

impl ListApps {
    pub fn new(
        repo: Arc<dyn AppRepository>,
        engine: Arc<dyn ContainerEngine>,
        settings: Arc<dyn AppSettingsRepository>,
        board: Arc<JobBoard>,
    ) -> Self {
        Self {
            repo,
            engine,
            settings,
            board,
        }
    }

    pub async fn execute(&self) -> Result<AppsOverview, DomainError> {
        let mut overview = self.overview().await?;
        for view in &mut overview.apps {
            let s = self.settings.get(&view.app.id).await?;
            view.custom_name = s.display_name.is_some();
            view.custom_icon = s.icon_url.is_some();
            view.open_in_window = s.open_in_window;
            view.app.name = s.display_name.unwrap_or(std::mem::take(&mut view.app.name));
            view.app.icon = s.icon_url.or(view.app.icon.take());
            let latest = self.board.latest(&view.app.id);
            view.job = latest.clone().filter(|j| !j.phase.is_final());
            let failed = latest.is_some_and(|j| j.phase == JobPhase::Failed);
            view.presence = AppPresence::of(view.status, view.job.as_ref(), failed);
        }
        // Only bundled pages with a running container are checked. Probe in
        // parallel so a slow page cannot delay each subsequent app in turn.
        let checks = overview.apps.iter_mut().filter_map(|view| {
            if view.presence != AppPresence::Running {
                return None;
            }
            let endpoint = view.app.selection_endpoint()?;
            Some(async move {
                if !self.engine.page_ready(&endpoint, false).await {
                    view.presence = AppPresence::Unavailable;
                }
            })
        });
        futures_util::future::join_all(checks).await;
        Ok(overview)
    }

    async fn overview(&self) -> Result<AppsOverview, DomainError> {
        let installed = self.repo.list().await?;
        let containers = match self.engine.list_containers().await {
            Ok(c) => c,
            Err(DomainError::Unavailable(_)) => {
                let apps = installed
                    .into_iter()
                    .map(|app| AppView {
                        app,
                        custom_name: false,
                        custom_icon: false,
                        open_in_window: false,
                        status: AppStatus::Unknown,
                        presence: AppPresence::Unknown,
                        job: None,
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
                    custom_name: false,
                    custom_icon: false,
                    open_in_window: false,
                    status: AppStatus::of(&containers),
                    presence: AppPresence::Unknown,
                    job: None,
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
    use lar_domain::apps::AppSettings;
    use lar_domain::apps::ContainerState::*;

    use lar_domain::apps::JobKind;

    use super::super::fakes::{Engine, Repo, World, app, board, container, label};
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
        let settings = World::new(vec![]);
        settings.set_settings(
            "wiki",
            AppSettings {
                display_name: Some("Team wiki".into()),
                ..AppSettings::default()
            },
        );
        let repo = Arc::new(Repo(vec![app("blog"), app("wiki")]));
        let jobs = board();
        let updating = jobs
            .start(&app("wiki").id, JobKind::Update, label("wiki"))
            .unwrap();
        let list = ListApps::new(repo, Arc::new(engine), Arc::new(settings), jobs.clone());
        let o = list.execute().await.unwrap();
        assert!(o.docker_available);
        assert_eq!(o.apps.len(), 2);
        assert_eq!(o.apps[0].status, AppStatus::Partial);
        assert_eq!(o.apps[0].containers.len(), 2);
        assert_eq!(o.apps[1].status, AppStatus::Missing);
        assert_eq!(
            (
                o.apps[1].app.name.as_str(),
                o.apps[1].custom_name,
                o.apps[0].custom_name
            ),
            ("Team wiki", true, false)
        );
        let others: Vec<_> = o.other_containers.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(others, ["alpha", "stray", "zeta"]);
        assert_eq!(o.apps[0].presence, AppPresence::Partial);
        assert_eq!(o.apps[1].presence, AppPresence::Updating);
        assert_eq!(o.apps[1].job.as_ref().map(|j| j.id), Some(updating.id()));
        updating.finish(Err(DomainError::external("docker", "down")));
        let o = list.execute().await.unwrap();
        assert_eq!(o.apps[1].presence, AppPresence::Error);
        assert!(o.apps[1].job.is_none());
    }

    #[tokio::test]
    async fn a_running_container_does_not_mean_the_bundled_page_is_ready() {
        let selected = super::super::fakes::installed_store_app("laros--notes");
        let custom = app("laros--custom");
        assert!(custom.selection_endpoint().is_none());
        let engine = Engine {
            containers: Some(vec![
                container("notes", Some("lar-laros--notes"), Running),
                container("custom", Some("lar-laros--custom"), Running),
            ]),
            ..Default::default()
        };
        let list = ListApps::new(
            Arc::new(Repo(vec![selected, custom])),
            Arc::new(engine),
            Arc::new(World::new(vec![])),
            board(),
        );
        let apps = list.execute().await.unwrap().apps;
        let notes = apps
            .iter()
            .find(|app| app.app.id.as_str() == "laros--notes")
            .unwrap();
        assert_eq!(notes.status, AppStatus::Running);
        assert_eq!(notes.presence, AppPresence::Unavailable);
        assert!(apps.iter().any(|app| app.presence == AppPresence::Running));
    }

    #[tokio::test]
    async fn docker_down_still_lists_apps() {
        let list = ListApps::new(
            Arc::new(Repo(vec![app("blog")])),
            Arc::new(Engine::default()),
            Arc::new(World::new(vec![])),
            board(),
        );
        let o = list.execute().await.unwrap();
        assert!(!o.docker_available);
        assert_eq!(o.apps[0].status, AppStatus::Unknown);
        assert_eq!(o.apps[0].presence, AppPresence::Unknown);
    }
}
