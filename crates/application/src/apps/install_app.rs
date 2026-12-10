use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppFiles, AppId, AppRecord, AppRepository, ComposeRunner, ContainerEngine, InstallDefaults,
    InstallStatus, TaskRunner, plan_ports,
};
use lar_domain::store::CatalogStore;

use super::deploy;

/// Use case: install an app from the store. Checks run before answering
/// (known app, right architecture, free ports, not installed yet); pulling and
/// starting continue in the background, with progress in the app's record.
#[derive(Clone)]
pub struct InstallApp {
    catalog: Arc<dyn CatalogStore>,
    engine: Arc<dyn ContainerEngine>,
    compose: Arc<dyn ComposeRunner>,
    files: Arc<dyn AppFiles>,
    repo: Arc<dyn AppRepository>,
    tasks: Arc<dyn TaskRunner>,
    defaults: Arc<InstallDefaults>,
}

impl std::fmt::Debug for InstallApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InstallApp").finish_non_exhaustive()
    }
}

/// The adapters an install drives.
#[derive(Clone)]
pub struct InstallPorts {
    pub catalog: Arc<dyn CatalogStore>,
    pub engine: Arc<dyn ContainerEngine>,
    pub compose: Arc<dyn ComposeRunner>,
    pub files: Arc<dyn AppFiles>,
    pub repo: Arc<dyn AppRepository>,
    pub tasks: Arc<dyn TaskRunner>,
}

impl std::fmt::Debug for InstallPorts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InstallPorts").finish_non_exhaustive()
    }
}

impl InstallApp {
    pub fn new(ports: InstallPorts, defaults: InstallDefaults) -> Self {
        Self {
            catalog: ports.catalog,
            engine: ports.engine,
            compose: ports.compose,
            files: ports.files,
            repo: ports.repo,
            tasks: ports.tasks,
            defaults: Arc::new(defaults),
        }
    }

    /// `ports` moves published host ports: store port → port to use instead.
    pub async fn execute(&self, id: &str, ports: &BTreeMap<u16, u16>) -> Result<AppRecord, DomainError> {
        let app_id = AppId::parse(id)?;
        let catalog = self.catalog.current();
        let app = catalog
            .find(id)
            .ok_or_else(|| DomainError::NotFound(format!("app \"{id}\" in the store")))?;
        if !app.supports(&self.defaults.arch) {
            return Err(DomainError::Invalid(format!(
                "{} does not run on this server ({}); it supports {}",
                app.name,
                self.defaults.arch,
                app.architectures.join(", ")
            )));
        }

        // Ports of every other container count as taken, stopped ones too: they come back on start.
        let project = app_id.project();
        let taken: BTreeSet<u16> = self
            .engine
            .list()
            .await?
            .iter()
            .filter(|c| c.project.as_deref() != Some(project.as_str()))
            .flat_map(|c| &c.ports)
            .map(|p| p.host_port)
            .chain(self.defaults.reserved_ports.iter().copied())
            .collect();
        let plan = plan_ports(app, &taken, ports)?;

        let record = AppRecord {
            id: app_id.clone(),
            name: app.name.clone(),
            icon: app.icon.clone(),
            web_port: plan.web_port,
            web_path: app.web_path.clone(),
            version: app.version.clone(),
            status: InstallStatus::Pulling,
        };
        self.repo.claim(&record).await?;

        let settings = self.defaults.render_settings(&app_id, plan.ports);
        let files = match self.files.write(&app_id, &app.compose, &settings).await {
            Ok(files) => files,
            Err(e) => {
                let failed = InstallStatus::Failed("could not save the app's compose file".into());
                self.repo.set_status(&app_id, &failed).await?;
                return Err(e);
            }
        };
        let task = deploy(self.repo.clone(), self.compose.clone(), app_id, files);
        self.tasks.spawn(Box::pin(task));
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::ContainerState;
    use lar_domain::store::{Catalog, PortProtocol, ServicePort};

    use super::*;
    use crate::apps::fakes::{
        FakeCompose, FakeEngine, FakeFiles, FakeRepo, HeldTasks, container, record_for,
    };
    use crate::store::fakes::{app, store_with};

    struct World {
        install: InstallApp,
        compose: Arc<FakeCompose>,
        files: Arc<FakeFiles>,
        repo: Arc<FakeRepo>,
        tasks: Arc<HeldTasks>,
    }

    fn world(engine: FakeEngine, compose: FakeCompose, repo: FakeRepo) -> World {
        let mut speed = app("speed", "Networking");
        speed.architectures = vec!["amd64".into(), "arm64".into()];
        speed.web_port = Some(3004);
        speed.ports = vec![ServicePort {
            service: "speed".into(),
            published: 3004,
            target: 3000,
            protocol: PortProtocol::Tcp,
        }];
        speed.compose = Arc::from("services: {}");
        let mut x86 = app("x86only", "Others");
        x86.architectures = vec!["amd64".into()];
        let catalog = store_with(Catalog {
            apps: vec![speed, x86],
            ..Catalog::default()
        });
        let (compose, files, repo, tasks) = (
            Arc::new(compose),
            Arc::new(FakeFiles::default()),
            Arc::new(repo),
            Arc::new(HeldTasks::default()),
        );
        let ports = InstallPorts {
            catalog,
            engine: Arc::new(engine),
            compose: compose.clone(),
            files: files.clone(),
            repo: repo.clone(),
            tasks: tasks.clone(),
        };
        let defaults = InstallDefaults {
            arch: "arm64".into(),
            puid: 1000,
            pgid: 1000,
            tz: "UTC".into(),
            reserved_ports: vec![3000],
        };
        World {
            install: InstallApp::new(ports, defaults),
            compose,
            files,
            repo,
            tasks,
        }
    }

    #[tokio::test]
    async fn installs_in_the_background_and_reports_progress() {
        let w = world(FakeEngine::default(), FakeCompose::default(), FakeRepo::default());
        let record = w.install.execute("speed", &BTreeMap::new()).await.unwrap();
        assert_eq!(record.status, InstallStatus::Pulling);
        assert_eq!(record.web_port, Some(3004));
        assert_eq!(w.repo.status("speed"), Some(InstallStatus::Pulling));
        assert_eq!(w.tasks.len(), 1);

        let (compose, settings) = w.files.written.lock().unwrap()[&AppId::parse("speed").unwrap()].clone();
        assert_eq!(compose, "services: {}");
        assert!(settings.vars.contains(&("AppID".into(), "speed".into())));

        w.tasks.run_all().await;
        assert_eq!(w.repo.status("speed"), Some(InstallStatus::Ready));
        assert_eq!(*w.compose.calls.lock().unwrap(), ["pull speed 1", "up speed 1"]);
    }

    #[tokio::test]
    async fn failed_pull_is_recorded_with_its_reason() {
        let compose = FakeCompose {
            fail_pull: true,
            ..FakeCompose::default()
        };
        let w = world(FakeEngine::default(), compose, FakeRepo::default());
        w.install.execute("speed", &BTreeMap::new()).await.unwrap();
        w.tasks.run_all().await;
        let Some(InstallStatus::Failed(reason)) = w.repo.status("speed") else {
            panic!("expected a failure")
        };
        assert!(reason.contains("pull access denied"));
        // A failed install can be tried again.
        w.install.execute("speed", &BTreeMap::new()).await.unwrap();
    }

    #[tokio::test]
    async fn rejects_unknown_apps_and_wrong_architecture() {
        let w = world(FakeEngine::default(), FakeCompose::default(), FakeRepo::default());
        let unknown = w.install.execute("nope", &BTreeMap::new()).await;
        assert!(matches!(unknown, Err(DomainError::NotFound(_))));
        let arch = w.install.execute("x86only", &BTreeMap::new()).await;
        assert!(matches!(arch, Err(DomainError::Invalid(m)) if m.contains("arm64")));
        assert_eq!(w.tasks.len(), 0);
    }

    #[tokio::test]
    async fn port_conflict_suggests_another_and_override_resolves_it() {
        let engine = FakeEngine {
            containers: vec![container("other", None, ContainerState::Exited, Some(3004))],
            ..FakeEngine::default()
        };
        let w = world(engine, FakeCompose::default(), FakeRepo::default());
        let err = w.install.execute("speed", &BTreeMap::new()).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(m) if m.contains("try 3005")));
        assert_eq!(w.repo.status("speed"), None);

        let record = w
            .install
            .execute("speed", &BTreeMap::from([(3004, 3005)]))
            .await
            .unwrap();
        assert_eq!(record.web_port, Some(3005));
        let (_, settings) = w.files.written.lock().unwrap()[&AppId::parse("speed").unwrap()].clone();
        assert_eq!(settings.ports, BTreeMap::from([(3004, 3005)]));
    }

    #[tokio::test]
    async fn already_installed_is_a_conflict() {
        let repo = FakeRepo::with([record_for("speed", InstallStatus::Ready)]);
        let w = world(FakeEngine::default(), FakeCompose::default(), repo);
        let err = w.install.execute("speed", &BTreeMap::new()).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
    }

    #[tokio::test]
    async fn docker_missing_is_unavailable() {
        let engine = FakeEngine {
            missing: true,
            ..FakeEngine::default()
        };
        let w = world(engine, FakeCompose::default(), FakeRepo::default());
        let err = w.install.execute("speed", &BTreeMap::new()).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)));
    }
}
