//! In-memory app ports shared by the apps use-case tests. Each records the
//! calls it gets as short strings, so tests can assert what happened in order.
#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures_util::stream;
use lar_domain::DomainError;
use lar_domain::apps::{
    AppFiles, AppId, AppRecord, AppRepository, ComposeRunner, Container, ContainerAction, ContainerEngine,
    ContainerId, ContainerState, ContainerStats, InstallStatus, LogStream, PortBinding, RenderSettings, Task,
    TaskRunner,
};
use lar_domain::store::PortProtocol;

pub type Calls = Arc<Mutex<Vec<String>>>;

fn record(calls: &Calls, call: String) {
    calls.lock().unwrap().push(call);
}

pub fn container(
    id: &str,
    project: Option<&str>,
    state: ContainerState,
    host_port: Option<u16>,
) -> Container {
    Container {
        id: ContainerId::parse(id).unwrap(),
        name: id.into(),
        image: format!("{id}:latest"),
        state,
        status: String::new(),
        project: project.map(Into::into),
        service: project.map(|_| id.into()),
        ports: host_port
            .map(|p| PortBinding {
                host_port: p,
                container_port: 80,
                protocol: PortProtocol::Tcp,
            })
            .into_iter()
            .collect(),
        created: 0,
    }
}

#[derive(Default)]
pub struct FakeEngine {
    pub containers: Vec<Container>,
    /// When set, every call fails as if Docker were missing.
    pub missing: bool,
    pub calls: Calls,
}

impl FakeEngine {
    fn check(&self) -> Result<(), DomainError> {
        if self.missing {
            Err(DomainError::Unavailable("Docker"))
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl ContainerEngine for FakeEngine {
    async fn list(&self) -> Result<Vec<Container>, DomainError> {
        self.check()?;
        Ok(self.containers.clone())
    }

    async fn stats(&self, ids: &[ContainerId]) -> Result<HashMap<ContainerId, ContainerStats>, DomainError> {
        self.check()?;
        Ok(ids
            .iter()
            .map(|id| {
                let stats = ContainerStats {
                    cpu_percent: 1.5,
                    memory_bytes: 100,
                };
                (id.clone(), stats)
            })
            .collect())
    }

    async fn act(&self, id: &ContainerId, action: ContainerAction) -> Result<(), DomainError> {
        self.check()?;
        if !self.containers.iter().any(|c| &c.id == id) {
            return Err(DomainError::NotFound(format!("container {id}")));
        }
        record(&self.calls, format!("{action:?} {id}").to_lowercase());
        Ok(())
    }

    async fn logs(&self, id: &ContainerId, tail: usize) -> Result<Vec<String>, DomainError> {
        self.check()?;
        Ok((0..tail).map(|i| format!("{id} line {i}")).collect())
    }

    async fn follow_logs(&self, id: &ContainerId, tail: usize) -> Result<LogStream, DomainError> {
        let lines = self.logs(id, tail).await?;
        Ok(Box::pin(stream::iter(lines.into_iter().map(Ok))))
    }
}

#[derive(Default)]
pub struct FakeCompose {
    pub fail_pull: bool,
    pub calls: Calls,
}

#[async_trait]
impl ComposeRunner for FakeCompose {
    async fn pull(&self, app: &AppId, files: &[PathBuf]) -> Result<(), DomainError> {
        record(&self.calls, format!("pull {app} {}", files.len()));
        if self.fail_pull {
            return Err(DomainError::external("docker compose", "pull access denied"));
        }
        Ok(())
    }

    async fn up(&self, app: &AppId, files: &[PathBuf]) -> Result<(), DomainError> {
        record(&self.calls, format!("up {app} {}", files.len()));
        Ok(())
    }

    async fn down(&self, app: &AppId, files: &[PathBuf], remove_volumes: bool) -> Result<(), DomainError> {
        record(
            &self.calls,
            format!("down {app} {} {remove_volumes}", files.len()),
        );
        Ok(())
    }
}

/// Remembers what was written per app; `files` answers one path per written app.
#[derive(Default)]
pub struct FakeFiles {
    pub written: Mutex<BTreeMap<AppId, (String, RenderSettings)>>,
    pub calls: Calls,
}

#[async_trait]
impl AppFiles for FakeFiles {
    async fn write(
        &self,
        app: &AppId,
        compose: &str,
        settings: &RenderSettings,
    ) -> Result<Vec<PathBuf>, DomainError> {
        self.written
            .lock()
            .unwrap()
            .insert(app.clone(), (compose.to_owned(), settings.clone()));
        record(&self.calls, format!("write {app}"));
        self.files(app).await
    }

    async fn files(&self, app: &AppId) -> Result<Vec<PathBuf>, DomainError> {
        let known = self.written.lock().unwrap().contains_key(app);
        Ok(known
            .then(|| PathBuf::from(format!("/apps/{app}.yml")))
            .into_iter()
            .collect())
    }

    async fn remove(&self, app: &AppId) -> Result<(), DomainError> {
        self.written.lock().unwrap().remove(app);
        record(&self.calls, format!("remove {app}"));
        Ok(())
    }

    async fn remove_data(&self, app: &AppId) -> Result<(), DomainError> {
        record(&self.calls, format!("remove_data {app}"));
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeRepo(pub Mutex<BTreeMap<AppId, AppRecord>>);

impl FakeRepo {
    pub fn with(records: impl IntoIterator<Item = AppRecord>) -> Self {
        Self(Mutex::new(
            records.into_iter().map(|r| (r.id.clone(), r)).collect(),
        ))
    }

    pub fn status(&self, id: &str) -> Option<InstallStatus> {
        let id = AppId::parse(id).unwrap();
        self.0.lock().unwrap().get(&id).map(|r| r.status.clone())
    }
}

#[async_trait]
impl AppRepository for FakeRepo {
    async fn list(&self) -> Result<Vec<AppRecord>, DomainError> {
        Ok(self.0.lock().unwrap().values().cloned().collect())
    }

    async fn get(&self, id: &AppId) -> Result<Option<AppRecord>, DomainError> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }

    async fn claim(&self, record: &AppRecord) -> Result<(), DomainError> {
        let mut map = self.0.lock().unwrap();
        if map
            .get(&record.id)
            .is_some_and(|r| !matches!(r.status, InstallStatus::Failed(_)))
        {
            return Err(DomainError::Conflict("already installed".into()));
        }
        map.insert(record.id.clone(), record.clone());
        Ok(())
    }

    async fn set_status(&self, id: &AppId, status: &InstallStatus) -> Result<(), DomainError> {
        let mut map = self.0.lock().unwrap();
        let record = map
            .get_mut(id)
            .ok_or_else(|| DomainError::NotFound("app".into()))?;
        record.status = status.clone();
        Ok(())
    }

    async fn delete(&self, id: &AppId) -> Result<(), DomainError> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }

    async fn fail_unfinished(&self) -> Result<(), DomainError> {
        Ok(())
    }
}

/// Keeps spawned tasks until the test runs them, so tests see the state in between.
#[derive(Default)]
pub struct HeldTasks(Mutex<Vec<Task>>);

impl HeldTasks {
    pub async fn run_all(&self) {
        let tasks: Vec<Task> = std::mem::take(&mut *self.0.lock().unwrap());
        for task in tasks {
            task.await;
        }
    }

    pub fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }
}

impl TaskRunner for HeldTasks {
    fn spawn(&self, task: Task) {
        self.0.lock().unwrap().push(task);
    }
}

pub fn record_for(id: &str, status: InstallStatus) -> AppRecord {
    AppRecord {
        id: AppId::parse(id).unwrap(),
        name: id.to_uppercase(),
        icon: String::new(),
        web_port: Some(8080),
        web_path: "/".into(),
        version: "1".into(),
        status,
    }
}
