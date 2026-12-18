//! Ports shared by this feature's use case tests.
use std::sync::Mutex;
use std::time::SystemTime;

use async_trait::async_trait;
use futures_util::stream;
use lar_domain::DomainError;
use lar_domain::apps::*;

pub fn app(id: &str) -> InstalledApp {
    InstalledApp {
        id: AppId::parse(id).unwrap(),
        name: id.to_uppercase(),
        icon: None,
        web_port: Some(8080),
        web_path: "/".into(),
        web_scheme: Default::default(),
        source: AppSource::Custom,
        version: None,
        installed_at: SystemTime::UNIX_EPOCH,
        notes: Default::default(),
    }
}

pub fn container(name: &str, project: Option<&str>, state: ContainerState) -> AppContainer {
    AppContainer {
        id: format!("id-{name}"),
        name: name.into(),
        project: project.map(Into::into),
        service: project.map(|_| name.into()),
        image: "img:1".into(),
        state,
        status: String::new(),
        ports: vec![],
    }
}

pub struct Repo(pub Vec<InstalledApp>);

#[async_trait]
impl AppRepository for Repo {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(self.0.clone())
    }
    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(self.0.iter().find(|a| &a.id == id).cloned())
    }
    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
        unimplemented!()
    }
}

/// Records calls; `containers: None` plays a stopped Docker daemon.
#[derive(Default)]
pub struct Engine {
    pub containers: Option<Vec<AppContainer>>,
    pub usage: Vec<ContainerUsage>,
    pub binds: Mutex<std::collections::HashMap<String, Vec<std::path::PathBuf>>>,
    pub calls: Mutex<Vec<String>>,
}

impl Engine {
    fn up(&self) -> Result<(), DomainError> {
        self.containers
            .as_ref()
            .map(|_| ())
            .ok_or(DomainError::Unavailable("docker"))
    }
}

#[async_trait]
impl ContainerEngine for Engine {
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        self.containers.clone().ok_or(DomainError::Unavailable("docker"))
    }
    async fn project_bind_sources(
        &self,
        project: &ComposeProject,
    ) -> Result<Vec<std::path::PathBuf>, DomainError> {
        Ok(self
            .binds
            .lock()
            .unwrap()
            .get(project.as_str())
            .cloned()
            .unwrap_or_default())
    }
    async fn control(&self, project: &ComposeProject, action: ContainerAction) -> Result<(), DomainError> {
        self.up()?;
        self.calls.lock().unwrap().push(format!("{action:?} {project}"));
        Ok(())
    }
    async fn prepare_dependency(
        &self,
        project: &ComposeProject,
        remaining: std::time::Duration,
    ) -> Result<bool, DomainError> {
        assert!(!remaining.is_zero() && remaining.as_secs() <= 30);
        self.calls.lock().unwrap().push(format!("prepare {project}"));
        Ok(self.containers.is_some())
    }

    async fn logs(&self, project: &ComposeProject, query: LogQuery) -> Result<LogLines, DomainError> {
        self.up()?;
        self.calls
            .lock()
            .unwrap()
            .push(format!("logs {project} {} {}", query.tail.get(), query.follow));
        Ok(LogLines::new(stream::iter([Ok(LogLine {
            service: "web".into(),
            source: LogSource::Stdout,
            text: "hello".into(),
        })])))
    }
    async fn stats(&self, _: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError> {
        self.up()?;
        Ok(self.usage.clone())
    }
}

/// Remembers every event published; listeners get nothing.
#[derive(Default)]
pub struct Events {
    pub sent: Mutex<Vec<AppEvent>>,
}

impl AppEvents for Events {
    fn publish(&self, event: AppEvent) {
        self.sent.lock().unwrap().push(event);
    }
    fn subscribe(&self) -> EventStream<AppEvent> {
        EventStream::new(stream::empty())
    }
}

pub use super::fakes_world::{World, installed_store_app, store_app};

/// A live job log feed over a Tokio channel that also remembers what it sent.
pub struct Logs {
    tx: tokio::sync::broadcast::Sender<JobLogEvent>,
    pub sent: Mutex<Vec<JobLogEvent>>,
}

impl Default for Logs {
    fn default() -> Self {
        Self {
            tx: tokio::sync::broadcast::channel(4096).0,
            sent: Mutex::default(),
        }
    }
}

impl JobLogFeed for Logs {
    fn publish(&self, event: JobLogEvent) {
        self.sent.lock().unwrap().push(event.clone());
        let _ = self.tx.send(event);
    }
    fn subscribe(&self) -> EventStream<JobLogEvent> {
        EventStream::new(stream::unfold(self.tx.subscribe(), |mut rx| async move {
            rx.recv().await.ok().map(|e| (e, rx))
        }))
    }
}

/// A board with fake feeds, for tests that only need jobs.
pub fn board() -> std::sync::Arc<super::JobBoard> {
    super::JobBoard::new(
        std::sync::Arc::new(Events::default()),
        std::sync::Arc::new(Logs::default()),
    )
}

/// A label naming the app after its id.
pub fn label(id: &str) -> AppLabel {
    AppLabel {
        name: id.to_uppercase(),
        icon: None,
    }
}
