use std::collections::BTreeMap;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile, EnvVar, Permissions, PortConflict, ServicePort, plan_ports};
use lar_domain::store::LocalizedText;

use super::AppsRuntime;

/// What installing a store app would do, shown before the user confirms.
#[derive(Debug, Clone, PartialEq)]
pub struct InstallPreview {
    pub app_id: AppId,
    pub name: String,
    /// Whether the app has an image for this server's processor.
    pub supported: bool,
    pub installed: bool,
    /// Main service that can be granted one extra library.
    pub library_service: Option<String>,
    pub permissions: Permissions,
    /// Ports as the store file publishes them.
    pub ports: Vec<ServicePort>,
    /// Port in the file → port that would be published, where they differ.
    pub moves: BTreeMap<u16, u16>,
    pub conflicts: Vec<PortConflict>,
    /// Where the web page would be.
    pub web_port: Option<u16>,
    /// The catalog's notes: default sign-in, first steps.
    pub notes: LocalizedText,
    /// The file's environment, with what still needs a value.
    pub env: Vec<EnvVar>,
}

/// Use case: preview a store install (permissions, ports, compatibility).
#[derive(Clone, Debug)]
pub struct PlanInstall {
    pub(super) rt: AppsRuntime,
}

impl PlanInstall {
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// `overrides` maps a port of the store file to the port the user wants instead.
    pub async fn execute(
        &self,
        store_id: &AppId,
        overrides: &BTreeMap<u16, u16>,
    ) -> Result<InstallPreview, DomainError> {
        let app = self.rt.store_app(store_id)?;
        let defaults = &self.rt.defaults;
        let file = ComposeFile::render(&app.compose, &defaults.store_render(&app.id, BTreeMap::new()))?;
        let ports = file.published_ports();
        let plan = plan_ports(&ports, &self.rt.taken_ports().await?, overrides)?;
        let data = self.rt.files.data_dir(&app.id);
        Ok(InstallPreview {
            app_id: app.id.clone(),
            name: app.name.clone(),
            supported: app.supports(&defaults.arch),
            installed: self.rt.repo.get(&app.id).await?.is_some(),
            library_service: file
                .accepts_library(&app.main_service)
                .then(|| app.main_service.clone()),
            permissions: Permissions::of(&file, &data, &defaults.files_root),
            web_port: app.web_port.map(|p| plan.final_port(p)),
            ports,
            moves: plan.moves,
            conflicts: plan.conflicts,
            notes: app.notes.clone(),
            env: if app.store_id == lar_domain::store::LAROS_STORE {
                file.recipe_inputs()
            } else {
                file.env_vars()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{World, store_app};
    use super::*;

    #[tokio::test]
    async fn shows_ports_permissions_and_conflicts() {
        let world = World::new(vec![store_app(
            "web",
            "services:\n  web:\n    image: nginx:1\n    network_mode: bridge\n    privileged: true\n    ports: ['8080:80']\n",
        )]);
        world.taken(&[8080]);
        let plan = PlanInstall::new(world.runtime());
        let p = plan
            .execute(&AppId::parse("web").unwrap(), &BTreeMap::new())
            .await
            .unwrap();
        assert!(p.supported && !p.installed && p.permissions.privileged);
        assert_eq!(
            p.conflicts,
            [PortConflict {
                port: 8080,
                suggestion: Some(8081)
            }]
        );
        assert_eq!(p.web_port, Some(8080));

        let p = plan
            .execute(&AppId::parse("web").unwrap(), &BTreeMap::from([(8080, 9000)]))
            .await
            .unwrap();
        assert!(p.conflicts.is_empty());
        assert_eq!(p.web_port, Some(9000));
    }
}
