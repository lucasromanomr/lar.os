//! Turns what the user has (a Compose file, a link, a `docker run` command or
//! a form) into a Compose file and shows what installing it would do.

use std::collections::BTreeMap;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, ComposeFile, ComposeSources, ConvertedCompose, CustomSource, Permissions, PortProtocol,
    RenderSettings, plan_ports,
};

use super::{AppsRuntime, InstallPreview};

/// A custom app ready for the user to check before `InstallCustomApp`.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomDraft {
    /// The Compose file the install will use, as text the user can still edit.
    pub compose: String,
    /// What the conversion dropped or wants checked.
    pub warnings: Vec<String>,
    /// Id, permissions, ports and conflicts, as for a store app.
    pub preview: InstallPreview,
}

/// Use case: convert a custom source and preview the install. Nothing is installed.
#[derive(Clone)]
pub struct ConvertCustomApp {
    rt: AppsRuntime,
    sources: Arc<dyn ComposeSources>,
}

impl std::fmt::Debug for ConvertCustomApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConvertCustomApp").finish_non_exhaustive()
    }
}

impl ConvertCustomApp {
    /// Builds the use case from the apps runtime and the source converters.
    pub fn new(rt: AppsRuntime, sources: Arc<dyn ComposeSources>) -> Self {
        Self { rt, sources }
    }

    /// Converts `source`, then renders it like an install would to list its
    /// permissions and ports. A file that cannot be rendered is `Invalid`.
    pub async fn execute(&self, source: CustomSource) -> Result<CustomDraft, DomainError> {
        let converted = match source {
            CustomSource::Compose(compose) => plain(compose),
            CustomSource::Url(url) => plain(self.sources.fetch(&url).await?),
            CustomSource::DockerRun(command) => self.sources.convert_docker_run(&command)?,
            CustomSource::Form(form) => self.sources.convert_form(&form)?,
        };
        let parsed = ComposeFile::parse(&converted.compose)?;
        let app_id = suggested_id(converted.name.as_deref(), &parsed)?;
        let defaults = &self.rt.defaults;
        let settings = RenderSettings {
            vars: defaults.vars(&app_id),
            data_root: Some(defaults.files_root.clone()),
            port_moves: BTreeMap::new(),
            fill_empty: Vec::new(),
        };
        let file = ComposeFile::render(&converted.compose, &settings)?;
        let ports = file.published_ports();
        let plan = plan_ports(&ports, &self.rt.taken_ports().await?, &BTreeMap::new())?;
        let web_port = ports
            .iter()
            .find(|p| p.protocol == PortProtocol::Tcp)
            .map(|p| p.published);
        let preview = InstallPreview {
            name: display_name(&app_id),
            supported: true,
            installed: self.rt.repo.get(&app_id).await?.is_some(),
            library_service: None,
            permissions: Permissions::of(&file, &self.rt.files.data_dir(&app_id), &defaults.files_root),
            app_id,
            ports,
            moves: plan.moves,
            conflicts: plan.conflicts,
            web_port,
            notes: Default::default(),
            env: Vec::new(),
        };
        Ok(CustomDraft {
            compose: converted.compose,
            warnings: converted.warnings,
            preview,
        })
    }
}

fn plain(compose: String) -> ConvertedCompose {
    ConvertedCompose {
        compose,
        name: None,
        warnings: Vec::new(),
    }
}

/// The converter's name, else the project `name:`, else the first service.
fn suggested_id(name: Option<&str>, file: &ComposeFile) -> Result<AppId, DomainError> {
    let project = file.project_name();
    let first = file.services().next().map(|(n, _)| n.to_owned());
    match [name.map(str::to_owned), project, first]
        .into_iter()
        .flatten()
        .find_map(|n| AppId::normalize(&n).ok())
    {
        Some(id) => Ok(id),
        None => AppId::parse("custom-app"),
    }
}

/// `my-notes` → `My notes`.
fn display_name(id: &AppId) -> String {
    let text = id.as_str().replace('-', " ");
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use lar_domain::apps::{AppForm, ComposeUrl};

    use super::super::fakes::World;
    use super::*;

    /// Answers every source with a fixed file, so the use case's own rules show.
    struct Sources;

    #[async_trait]
    impl ComposeSources for Sources {
        async fn fetch(&self, url: &ComposeUrl) -> Result<String, DomainError> {
            match url.as_str() {
                "https://example.com/ok.yml" => {
                    Ok("name: Remote Notes\nservices:\n  web:\n    image: nginx\n".into())
                }
                _ => Err(DomainError::Unavailable("download failed")),
            }
        }
        fn convert_docker_run(&self, command: &str) -> Result<ConvertedCompose, DomainError> {
            if command.contains("--bogus") {
                return Err(
                    DomainError::invalid("custom_flags_unsupported", "unsupported options: --bogus")
                        .with("flags", "--bogus"),
                );
            }
            Ok(ConvertedCompose {
                compose: "services:\n  web:\n    image: nginx\n    privileged: true\n    ports: ['8080:80', '53:53/udp']\n    volumes: ['/files/media:/media']\n".into(),
                name: Some("Jelly Fin".into()),
                warnings: vec!["--rm is ignored".into()],
            })
        }
        fn convert_form(&self, _: &AppForm) -> Result<ConvertedCompose, DomainError> {
            Ok(ConvertedCompose {
                compose: "services: [".into(),
                name: None,
                warnings: vec![],
            })
        }
    }

    fn convert(world: &World) -> ConvertCustomApp {
        ConvertCustomApp::new(world.runtime(), Arc::new(Sources))
    }

    #[tokio::test]
    async fn docker_run_shows_permissions_ports_and_warnings() {
        let world = World::new(vec![]);
        world.taken(&[8080]);
        let draft = convert(&world)
            .execute(CustomSource::DockerRun("docker run nginx".into()))
            .await
            .unwrap();
        let p = &draft.preview;
        assert_eq!(p.app_id.as_str(), "jelly-fin");
        assert_eq!(p.name, "Jelly fin");
        assert!(p.permissions.privileged);
        assert_eq!(p.web_port, Some(8080));
        assert_eq!(p.conflicts.len(), 1);
        assert_eq!(draft.warnings, ["--rm is ignored"]);
        assert!(draft.compose.contains("privileged"));
    }

    #[tokio::test]
    async fn names_come_from_the_file_when_the_source_has_none() {
        let world = World::new(vec![]);
        let url = ComposeUrl::parse("https://example.com/ok.yml").unwrap();
        let draft = convert(&world).execute(CustomSource::Url(url)).await.unwrap();
        assert_eq!(draft.preview.app_id.as_str(), "remote-notes");
        let pasted = "services:\n  Web_UI:\n    image: nginx\n";
        let draft = convert(&world)
            .execute(CustomSource::Compose(pasted.into()))
            .await
            .unwrap();
        assert_eq!(draft.preview.app_id.as_str(), "web-ui");
        assert!(!draft.preview.installed && draft.preview.web_port.is_none());
    }

    #[tokio::test]
    async fn errors_pass_through() {
        let world = World::new(vec![]);
        let c = convert(&world);
        let bad = c
            .execute(CustomSource::DockerRun("docker run --bogus x".into()))
            .await;
        assert!(
            matches!(bad, Err(DomainError::Rule { params, .. }) if params == [("flags", "--bogus".to_owned())])
        );
        let url = ComposeUrl::parse("https://example.com/missing.yml").unwrap();
        assert!(matches!(
            c.execute(CustomSource::Url(url)).await,
            Err(DomainError::Unavailable(_))
        ));
        assert!(matches!(
            c.execute(CustomSource::Form(AppForm::default())).await,
            Err(DomainError::Rule { .. })
        ));
    }
}
