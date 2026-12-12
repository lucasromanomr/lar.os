use std::collections::BTreeMap;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppSource, ComposeFile, CustomApp, InstalledApp, Permissions, RenderSettings, WebScheme, plan_ports,
    require_consent,
};

use super::consent::check_new;
use super::install_store_app::install;
use super::{AppsRuntime, JobTicket};

/// Use case: install an app from its own compose file (pasted by the user or
/// handed over by a migration), in the background.
#[derive(Clone, Debug)]
pub struct InstallCustomApp {
    rt: AppsRuntime,
}

impl InstallCustomApp {
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// Fills in the LarOS's variables and moves `/DATA` paths like a store file;
    /// named volumes (including `external` ones a migration keeps) stay as written.
    /// Ports are not moved: a clash is reported as an `app_port_in_use` conflict.
    /// Like a store app, a file that asks for host-level power needs `approved`
    /// to cover it; an imported app already ran with those powers on this
    /// server, so it needs none.
    pub async fn execute(
        &self,
        app: CustomApp,
        approved: Option<&Permissions>,
    ) -> Result<JobTicket, DomainError> {
        app.check()?;
        let defaults = &self.rt.defaults;
        // An app taken over from another system already points at its real host
        // folders (`/DATA/...`); moving them under the Files root would start it empty.
        let imported = matches!(app.source, AppSource::Imported { .. });
        let settings = RenderSettings {
            vars: defaults.vars(&app.id),
            data_root: (!imported).then(|| defaults.files_root.clone()),
            port_moves: BTreeMap::new(),
            fill_empty: Vec::new(),
        };
        let file = ComposeFile::render(&app.compose, &settings)?;
        let consent = check_new(&self.rt, &app.id, &file)?;
        require_consent(consent.needed && !imported, &consent.permissions, approved)?;
        plan_ports(
            &file.published_ports(),
            &self.rt.taken_ports().await?,
            &BTreeMap::new(),
        )?
        .require_free()?;
        self.rt.require_new(&app.id).await?;
        let record = InstalledApp {
            version: file.version_of(None),
            id: app.id,
            name: app.name,
            icon: app.icon,
            web_port: app.web_port,
            web_path: app.web_path,
            web_scheme: WebScheme::Http,
            source: app.source,
            installed_at: SystemTime::now(),
            notes: Default::default(),
        };
        install(&self.rt, record, file, Vec::new(), None).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppId, AppSource, JobPhase};

    use super::super::fakes::World;
    use super::*;

    fn custom(compose: &str) -> CustomApp {
        CustomApp {
            id: AppId::parse("old-app").unwrap(),
            name: "Old app".into(),
            icon: None,
            web_port: Some(8000),
            web_path: "/".into(),
            compose: compose.into(),
            source: AppSource::Imported {
                from: "homeio".into(),
            },
        }
    }

    #[tokio::test]
    async fn installs_imported_apps_keeping_external_volumes() {
        let world = World::new(vec![]);
        let file = "services:\n  app:\n    image: busybox:1.36\n    volumes: ['data:/d']\nvolumes:\n  data: {external: true, name: old_data}\n";
        InstallCustomApp::new(world.runtime())
            .execute(custom(file), None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        let saved = world.saved("old-app").unwrap();
        assert_eq!(
            saved.source,
            AppSource::Imported {
                from: "homeio".into()
            }
        );
        assert_eq!(saved.version.as_deref(), Some("1.36"));
        assert!(world.compose_of("old-app").unwrap().contains("old_data"));
    }

    #[tokio::test]
    async fn imported_apps_keep_the_images_already_on_the_machine() {
        let world = World::new(vec![]);
        world.image("busybox:1.36");
        world.fail_pull("busybox:1.36");
        let file = "services:\n  app:\n    image: busybox:1.36\n  db:\n    image: redis:7\n";
        InstallCustomApp::new(world.runtime())
            .execute(custom(file), None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        let pulls: Vec<_> = world
            .calls()
            .into_iter()
            .filter(|c| c.starts_with("pull"))
            .collect();
        assert_eq!(pulls, ["pull redis:7"]);
    }

    #[tokio::test]
    async fn imported_apps_keep_their_host_folders() {
        let world = World::new(vec![]);
        let file =
            "services:\n  app:\n    image: busybox:1.36\n    volumes: ['/DATA/Apps/old/config:/config']\n";
        InstallCustomApp::new(world.runtime())
            .execute(custom(file), None)
            .await
            .unwrap();
        world.settle().await;
        assert!(
            world
                .compose_of("old-app")
                .unwrap()
                .contains("/DATA/Apps/old/config:/config")
        );
    }

    #[tokio::test]
    async fn rejects_broken_files_and_taken_ports() {
        let world = World::new(vec![]);
        let install = InstallCustomApp::new(world.runtime());
        assert!(matches!(
            install.execute(custom("services: ["), None).await,
            Err(DomainError::Rule {
                code: "compose_file_broken",
                ..
            })
        ));
        world.taken(&[8000]);
        let busy = install
            .execute(
                custom("services:\n  a:\n    image: x\n    ports: ['8000:80']\n"),
                None,
            )
            .await;
        assert!(matches!(
            busy,
            Err(DomainError::Rule {
                code: "app_port_in_use",
                ..
            })
        ));
    }

    #[tokio::test]
    async fn pasted_apps_need_approval_for_host_power_but_imported_ones_do_not() {
        let world = World::new(vec![]);
        let install = InstallCustomApp::new(world.runtime());
        let file = "services:\n  a:\n    image: x\n    network_mode: host\n";
        let pasted = CustomApp {
            source: AppSource::Custom,
            ..custom(file)
        };
        let err = install.execute(pasted.clone(), None).await.unwrap_err();
        assert_eq!(err.code(), Some("app_permissions_unapproved"));
        let host = Permissions {
            host_network: true,
            ..Permissions::default()
        };
        install.execute(pasted, Some(&host)).await.unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        let imported = CustomApp {
            id: AppId::parse("imported").unwrap(),
            ..custom(file)
        };
        install.execute(imported, None).await.unwrap();
    }
}
