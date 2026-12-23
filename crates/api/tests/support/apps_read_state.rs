//! Fake app inventory and read-side adapters for HTTP tests.

use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use futures_util::stream;
use lar_api::apps::{self, AppsState};
use lar_application::app_access::GetAppAccess;
use lar_application::apps::{
    CheckAppFraming, ControlApp, DownloadAppLogs, GetAppLogs, GetAppStats, JobBoard, ListApps, ListAppsUsage,
    OpenAppFrame,
};
use lar_domain::DomainError;
use lar_domain::app_access::{AppAccessStore, GrantedApps};
use lar_domain::apps::{
    AppContainer, AppId, AppPageProbe, AppRepository, AppSource, ComposeProject, ContainerAction,
    ContainerEngine, ContainerState, ContainerStats, ContainerUsage, FrameListeners, FrameScheme,
    InstalledApp, LogLine, LogLines, LogQuery, LogSource, NetworkTotals, PageHeaders, PublishedPort,
    WebScheme,
};

/// Settings where only the first app has a name of the user's.
/// Members are granted nothing.
struct NoGrants;

#[async_trait]
impl AppAccessStore for NoGrants {
    async fn granted(&self, _: i64) -> Result<GrantedApps, DomainError> {
        Ok(GrantedApps::default())
    }

    async fn replace(&self, _: i64, _: &GrantedApps) -> Result<(), DomainError> {
        Ok(())
    }
}

struct Settings;

#[async_trait]
impl lar_domain::apps::AppSettingsRepository for Settings {
    async fn get(&self, _: &AppId) -> Result<lar_domain::apps::AppSettings, DomainError> {
        Ok(lar_domain::apps::AppSettings::default())
    }
    async fn save(&self, _: &AppId, _: &lar_domain::apps::AppSettings) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: &AppId) -> Result<(), DomainError> {
        Ok(())
    }
}

pub struct Repo;

#[async_trait]
impl AppRepository for Repo {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(vec![InstalledApp {
            id: AppId::parse("jellyfin").unwrap(),
            name: "Jellyfin".into(),
            icon: Some("https://example.com/j.svg".into()),
            web_port: Some(8097),
            web_path: "/".into(),
            web_scheme: WebScheme::Https,
            source: AppSource::Store {
                store_id: "jellyfin".into(),
            },
            version: Some("10.10".into()),
            installed_at: UNIX_EPOCH + Duration::from_secs(1_765_000_000),
            notes: Default::default(),
        }])
    }
    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(self.list().await?.into_iter().find(|a| &a.id == id))
    }
    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
        Ok(false)
    }
}

/// Feeds nobody listens to: these routes start no job.
struct NoEvents;

impl lar_domain::apps::AppEvents for NoEvents {
    fn publish(&self, _: lar_domain::apps::AppEvent) {}
    fn subscribe(&self) -> lar_domain::apps::EventStream<lar_domain::apps::AppEvent> {
        lar_domain::apps::EventStream::new(stream::empty())
    }
}

impl lar_domain::apps::JobLogFeed for NoEvents {
    fn publish(&self, _: lar_domain::apps::JobLogEvent) {}
    fn subscribe(&self) -> lar_domain::apps::EventStream<lar_domain::apps::JobLogEvent> {
        lar_domain::apps::EventStream::new(stream::empty())
    }
}

/// `up: false` plays a stopped Docker daemon.
pub struct Engine {
    up: bool,
    pub calls: Mutex<Vec<String>>,
}

impl Engine {
    fn check(&self) -> Result<(), DomainError> {
        if self.up {
            Ok(())
        } else {
            Err(DomainError::Unavailable("docker"))
        }
    }
}

#[async_trait]
impl ContainerEngine for Engine {
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        self.check()?;
        let c = |name: &str, project: Option<&str>| AppContainer {
            id: format!("id-{name}"),
            name: name.into(),
            project: project.map(Into::into),
            service: project.map(|_| name.into()),
            image: "img:1".into(),
            state: ContainerState::Running,
            status: "Up 1 hour".into(),
            ports: vec![PublishedPort {
                host_port: 8097,
                container_port: 8096,
                protocol: "tcp".into(),
            }],
        };
        Ok(vec![c("jellyfin", Some("lar-jellyfin")), c("portainer", None)])
    }
    async fn control(&self, project: &ComposeProject, action: ContainerAction) -> Result<(), DomainError> {
        self.check()?;
        self.calls.lock().unwrap().push(format!("{action:?} {project}"));
        Ok(())
    }
    async fn logs(&self, _: &ComposeProject, _: LogQuery) -> Result<LogLines, DomainError> {
        self.check()?;
        let line = |text: &str, source| LogLine {
            service: "jellyfin".into(),
            source,
            text: text.into(),
        };
        Ok(LogLines::new(stream::iter([
            Ok(line("started", LogSource::Stdout)),
            Ok(line("warn: slow disk", LogSource::Stderr)),
        ])))
    }
    async fn stats(&self, _: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError> {
        self.check()?;
        Ok(vec![ContainerUsage {
            name: "jellyfin".into(),
            service: Some("jellyfin".into()),
            stats: ContainerStats {
                cpu_percent: 12.5,
                memory_bytes: 300,
                memory_limit_bytes: 8000,
                network: Some(NetworkTotals {
                    rx_bytes: 5_000,
                    tx_bytes: 700,
                }),
            },
        }])
    }
}

/// Jellyfin's page refuses to be framed.
struct Probe;

#[async_trait]
impl AppPageProbe for Probe {
    async fn headers(&self, scheme: WebScheme, port: u16, _: &str) -> Result<PageHeaders, DomainError> {
        assert_eq!((scheme, port), (WebScheme::Https, 8097));
        Ok(PageHeaders {
            frame_options: Some("SAMEORIGIN".into()),
            content_security_policy: None,
        })
    }
}

/// Frame listeners that always answer port 9001.
struct Frames;

#[async_trait]
impl FrameListeners for Frames {
    async fn open(&self, _: u16, _: FrameScheme) -> Result<u16, DomainError> {
        Ok(9001)
    }
}

pub fn app_with(up: bool) -> (axum::Router, Arc<Engine>) {
    let (state, engine) = state_with(up, Arc::new(Repo));
    (
        axum::Router::new().nest("/api/v1/apps", apps::routes(state)),
        engine,
    )
}

/// Builds the real list handler over an injected install repository.
pub fn state_with(up: bool, repo: Arc<dyn AppRepository>) -> (AppsState, Arc<Engine>) {
    let engine = Arc::new(Engine {
        up,
        calls: Mutex::default(),
    });
    let board = JobBoard::new(Arc::new(NoEvents), Arc::new(NoEvents));
    let state = AppsState {
        public_hosts: None,
        list: ListApps::new(repo.clone(), engine.clone(), Arc::new(Settings), board),
        control: ControlApp::new(repo.clone(), engine.clone()),
        logs: GetAppLogs::new(repo.clone(), engine.clone()),
        download_logs: DownloadAppLogs::new(repo.clone(), engine.clone()),
        stats: GetAppStats::new(repo.clone(), engine.clone()),
        usage: ListAppsUsage::new(repo.clone(), engine.clone()),
        framing: CheckAppFraming::new(repo.clone(), Arc::new(Probe)),
        frame: OpenAppFrame::new(repo, Arc::new(Frames)),
        access: GetAppAccess::new(Arc::new(NoGrants)),
    };
    (state, engine)
}
