use std::collections::BTreeMap;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppRecord, AppRepository, Container, ContainerEngine, ContainerState, InstallStatus, InstalledApp,
    RunState,
};

/// Use case: the apps Lar installed, with their containers and live usage.
/// Compose projects named `lar-*` that Lar has no record of still show up,
/// named after their id, so nothing runs unseen.
#[derive(Clone)]
pub struct ListInstalledApps {
    engine: Arc<dyn ContainerEngine>,
    repo: Arc<dyn AppRepository>,
}

impl std::fmt::Debug for ListInstalledApps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListInstalledApps").finish_non_exhaustive()
    }
}

impl ListInstalledApps {
    pub fn new(engine: Arc<dyn ContainerEngine>, repo: Arc<dyn AppRepository>) -> Self {
        Self { engine, repo }
    }

    pub async fn execute(&self) -> Result<Vec<InstalledApp>, DomainError> {
        let containers = self.engine.list().await?;
        let mut apps: BTreeMap<AppId, (Option<AppRecord>, Vec<Container>)> = BTreeMap::new();
        for record in self.repo.list().await? {
            apps.insert(record.id.clone(), (Some(record), Vec::new()));
        }
        for c in containers {
            if let Some(id) = c.project.as_deref().and_then(AppId::from_project) {
                apps.entry(id).or_default().1.push(c);
            }
        }

        let running: Vec<_> = apps
            .values()
            .flat_map(|(_, cs)| cs)
            .filter(|c| c.state == ContainerState::Running)
            .map(|c| c.id.clone())
            .collect();
        let stats = if running.is_empty() {
            Default::default()
        } else {
            self.engine.stats(&running).await?
        };

        let mut list: Vec<InstalledApp> = apps
            .into_iter()
            .map(|(id, (record, containers))| {
                let usage = containers.iter().filter_map(|c| stats.get(&c.id));
                let (cpu_percent, memory_bytes) = usage.fold((0.0, 0), |(cpu, mem), s| {
                    (cpu + s.cpu_percent, mem + s.memory_bytes)
                });
                InstalledApp {
                    record: record.unwrap_or_else(|| unknown_record(id, &containers)),
                    state: RunState::of(&containers),
                    containers,
                    cpu_percent,
                    memory_bytes,
                }
            })
            .collect();
        list.sort_by_cached_key(|a| a.record.name.to_lowercase());
        Ok(list)
    }
}

/// A record for a `lar-*` project Lar forgot (for example after its database was reset).
fn unknown_record(id: AppId, containers: &[Container]) -> AppRecord {
    AppRecord {
        name: id.as_str().to_owned(),
        web_port: containers
            .iter()
            .flat_map(|c| &c.ports)
            .map(|p| p.host_port)
            .next(),
        id,
        icon: String::new(),
        web_path: "/".into(),
        version: String::new(),
        status: InstallStatus::Ready,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::fakes::{FakeEngine, FakeRepo, container, record_for};

    #[tokio::test]
    async fn joins_records_containers_and_usage() {
        let engine = FakeEngine {
            containers: vec![
                container("web", Some("lar-jellyfin"), ContainerState::Running, Some(8096)),
                container("db", Some("lar-jellyfin"), ContainerState::Running, None),
                container("ghost", Some("lar-ghost"), ContainerState::Exited, Some(2368)),
                container("loose", None, ContainerState::Running, Some(80)),
                container("other", Some("immich"), ContainerState::Running, None),
            ],
            ..FakeEngine::default()
        };
        let repo = FakeRepo::with([
            record_for("jellyfin", InstallStatus::Ready),
            record_for("pending", InstallStatus::Pulling),
        ]);
        let apps = ListInstalledApps::new(Arc::new(engine), Arc::new(repo))
            .execute()
            .await
            .unwrap();

        let names: Vec<_> = apps.iter().map(|a| a.record.name.as_str()).collect();
        assert_eq!(names, ["ghost", "JELLYFIN", "PENDING"]);
        let ghost = &apps[0];
        assert_eq!(
            (ghost.state, ghost.record.web_port),
            (RunState::Stopped, Some(2368))
        );
        let jellyfin = &apps[1];
        assert_eq!(jellyfin.state, RunState::Running);
        assert_eq!(jellyfin.containers.len(), 2);
        assert_eq!((jellyfin.cpu_percent, jellyfin.memory_bytes), (3.0, 200));
        assert_eq!(apps[2].state, RunState::Missing);
    }

    #[tokio::test]
    async fn docker_missing_is_unavailable() {
        let engine = FakeEngine {
            missing: true,
            ..FakeEngine::default()
        };
        let err = ListInstalledApps::new(Arc::new(engine), Arc::new(FakeRepo::default()))
            .execute()
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("Docker")));
    }
}
