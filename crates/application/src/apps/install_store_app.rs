use std::collections::BTreeMap;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppLabel, AppSource, ComposeFile, InstalledApp, JobKind, Permissions, plan_ports, require_consent,
};

use super::consent::check_new;
use super::{AppsRuntime, JobTicket};

/// Use case: install an app from the store, in the background.
#[derive(Clone, Debug)]
pub struct InstallStoreApp {
    rt: AppsRuntime,
}

impl InstallStoreApp {
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// Checks everything that can fail fast (store entry, processor, ports,
    /// consent, already installed), then installs in the background. An app
    /// that asks for host-level power needs `approved`: the permissions the
    /// user saw and allowed, which must cover everything the file asks for.
    pub async fn execute(
        &self,
        store_id: &AppId,
        overrides: &BTreeMap<u16, u16>,
        approved: Option<&Permissions>,
    ) -> Result<JobTicket, DomainError> {
        let app = self.rt.store_app(store_id)?;
        let defaults = &self.rt.defaults;
        if !app.supports(&defaults.arch) {
            let message = format!("{} does not run on {}", app.name, defaults.arch);
            return Err(DomainError::invalid("app_arch_unsupported", message)
                .with("app", &app.name)
                .with("arch", &defaults.arch));
        }
        let fresh = ComposeFile::render(&app.compose, &defaults.store_render(&app.id, BTreeMap::new()))?;
        let plan =
            plan_ports(&fresh.published_ports(), &self.rt.taken_ports().await?, overrides)?.require_free()?;
        let web_port = app.web_port.map(|p| plan.final_port(p));
        let file = ComposeFile::render(&app.compose, &defaults.store_render(&app.id, plan.moves))?;
        let consent = check_new(&self.rt, &app.id, &file)?;
        require_consent(consent.needed, &consent.permissions, approved)?;
        let record = InstalledApp {
            id: app.id.clone(),
            name: app.name.clone(),
            icon: Some(app.icon.clone()).filter(|i| !i.is_empty()),
            web_port,
            web_path: app.web_path.clone(),
            web_scheme: app.web_scheme,
            source: AppSource::Store {
                store_id: app.id.to_string(),
            },
            version: Some(app.version.clone()),
            installed_at: SystemTime::now(),
        };
        self.rt.require_new(&record.id).await?;
        install(&self.rt, record, file)
    }
}

/// Starts the install job shared by store and custom installs.
pub(super) fn install(
    rt: &AppsRuntime,
    record: InstalledApp,
    file: ComposeFile,
) -> Result<JobTicket, DomainError> {
    let label = AppLabel {
        name: record.name.clone(),
        icon: record.icon.clone(),
    };
    let job = rt.board.start(&record.id, JobKind::Install, label)?;
    let ticket = JobTicket {
        job_id: job.id(),
        app_id: record.id.clone(),
    };
    rt.run(job, move |rt, job| async move {
        let existed = rt.files.ensure_data_dir(&record.id).await?;
        let outcome = async {
            if matches!(record.source, AppSource::Imported { .. }) {
                rt.pull_missing(&job, &file).await?;
            } else {
                rt.pull_all(&job, &file).await?;
            }
            rt.start(&job, &file).await?;
            rt.repo.save(&record).await
        }
        .await;
        if outcome.is_err() {
            rt.clean_failed_install(&job, !existed).await;
        }
        outcome
    });
    Ok(ticket)
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::JobPhase;

    use super::super::fakes::{World, store_app};
    use super::*;

    const FILE: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n    volumes: ['/DATA/AppData/$AppID:/data']\n";

    fn id() -> AppId {
        AppId::parse("web").unwrap()
    }

    #[tokio::test]
    async fn installs_with_moved_ports_and_data_root() {
        let world = World::new(vec![store_app("web", FILE)]);
        world.taken(&[8080]);
        let install = InstallStoreApp::new(world.runtime());
        let err = install.execute(&id(), &BTreeMap::new(), None).await.unwrap_err();
        assert_eq!(err.code(), Some("app_port_in_use"));

        install
            .execute(&id(), &BTreeMap::from([(8080, 9090)]), None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        let saved = world.saved("web").unwrap();
        assert_eq!(saved.web_port, Some(9090));
        let yaml = world.compose_of("web").unwrap();
        assert!(
            yaml.contains("9090:80") && yaml.contains("/files/AppData/web:/data"),
            "{yaml}"
        );
        assert_eq!(world.calls(), ["pull nginx:1", "up lar-web"]);
        let job = world.last_job();
        assert_eq!(
            (job.label.name.as_str(), job.label.icon.as_deref()),
            ("WEB", Some("https://example.com/i.png"))
        );
        assert_eq!(
            world.last_log(),
            [
                "Install of WEB started",
                "downloading nginx:1 (1 of 1)",
                "Pulled nginx:1 (10 B)",
                "starting containers",
                "Container lar-web-web-1  Started",
                "Done"
            ]
        );
        let again = install
            .execute(&id(), &BTreeMap::from([(8080, 9091)]), None)
            .await
            .unwrap_err();
        assert_eq!(again.code(), Some("app_already_installed"));
    }

    #[tokio::test]
    async fn failed_install_cleans_up_but_keeps_existing_data() {
        let world = World::new(vec![store_app("web", FILE)]);
        world.fail_up();
        world.data_exists("web");
        InstallStoreApp::new(world.runtime())
            .execute(&id(), &BTreeMap::new(), None)
            .await
            .unwrap();
        world.settle().await;
        let job = world.last_job();
        assert_eq!(job.phase, JobPhase::Failed);
        assert!(world.saved("web").is_none());
        assert_eq!(
            world.calls(),
            ["pull nginx:1", "up lar-web", "down lar-web", "remove-app web"]
        );
        let log = world.last_log();
        assert!(log.iter().any(|l| l.starts_with("The install failed")), "{log:?}");
        assert_eq!(
            log.last().map(String::as_str),
            Some("Failed: docker compose failed: container is unhealthy")
        );
    }

    #[tokio::test]
    async fn refuses_other_processors() {
        let mut app = store_app("web", FILE);
        app.architectures = vec!["riscv".into()];
        let world = World::new(vec![app]);
        let err = InstallStoreApp::new(world.runtime())
            .execute(&id(), &BTreeMap::new(), None)
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("app_arch_unsupported"));
    }

    #[tokio::test]
    async fn keeps_the_catalogs_web_scheme() {
        let mut app = store_app("web", FILE);
        app.web_scheme = lar_domain::apps::WebScheme::Https;
        let world = World::new(vec![app]);
        InstallStoreApp::new(world.runtime())
            .execute(&id(), &BTreeMap::new(), None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(
            world.saved("web").unwrap().web_scheme,
            lar_domain::apps::WebScheme::Https
        );
    }

    #[tokio::test]
    async fn elevated_apps_need_the_users_approval() {
        let file =
            "services:\n  web:\n    image: frigate:1\n    privileged: true\n    devices: ['/dev/dri']\n";
        let world = World::new(vec![store_app("web", file)]);
        let install = InstallStoreApp::new(world.runtime());
        let err = install.execute(&id(), &BTreeMap::new(), None).await.unwrap_err();
        assert_eq!(err.code(), Some("app_permissions_unapproved"));
        let partial = Permissions {
            privileged: true,
            ..Permissions::default()
        };
        let err = install
            .execute(&id(), &BTreeMap::new(), Some(&partial))
            .await
            .unwrap_err();
        assert_eq!(
            err.code(),
            Some("app_permissions_unapproved"),
            "devices not approved"
        );
        let all = Permissions {
            devices: vec!["/dev/dri".into()],
            ..partial
        };
        install
            .execute(&id(), &BTreeMap::new(), Some(&all))
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        let base = world.runtime().files.read_base(&id()).await.unwrap().unwrap();
        assert_eq!(
            world.approval_of("web"),
            Some(lar_domain::apps::ComposeDigest::of(&base).as_str().to_owned())
        );
    }
}
