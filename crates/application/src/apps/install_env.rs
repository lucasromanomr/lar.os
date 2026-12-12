//! The environment a store app starts with: what the user typed in the
//! install dialog plus a random value for each empty signing secret.

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppOverrides, ComposeFile, EnvNeed, EnvOverride, LIBRARY_TARGET, VolumeOverride,
};

use super::AppsRuntime;

/// Checks `edits` against `file` and adds a generated value for every empty
/// secret (see `GENERATED_SECRETS`) the user left alone. Values never reach a log.
pub(super) fn first_env(
    rt: &AppsRuntime,
    file: &ComposeFile,
    edits: Vec<EnvOverride>,
) -> Result<Vec<EnvOverride>, DomainError> {
    let overrides = AppOverrides {
        env: edits,
        ..AppOverrides::default()
    };
    overrides.check(file, &[])?;
    let mut env = overrides.env;
    for var in file
        .env_vars()
        .into_iter()
        .filter(|v| v.need == EnvNeed::Generated)
    {
        for service in var.services {
            if !env.iter().any(|e| e.service == service && e.name == var.name) {
                let value = rt.secrets.new_secret()?;
                env.push(EnvOverride {
                    service,
                    name: var.name.clone(),
                    value,
                });
            }
        }
    }
    Ok(env)
}

/// Save the first configuration only after reserving the install job.
pub(super) async fn keep_initial(
    rt: &AppsRuntime,
    id: &AppId,
    env: Vec<EnvOverride>,
    library: Option<VolumeOverride>,
) -> Result<(), DomainError> {
    // An interrupted job can leave settings before an app record exists.
    // Replace only the fields owned by the install dialog, even on an empty retry.
    let mut settings = rt.settings.get(id).await?;
    let mounts = &mut settings.overrides.volumes;
    let previous = mounts.len();
    mounts.retain(|mount| mount.container_path != LIBRARY_TARGET);
    if library.is_none() && mounts.len() == previous && settings.overrides.env == env {
        return Ok(());
    }
    mounts.extend(library);
    settings.overrides.env = env;
    rt.settings.save(id, &settings).await
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use lar_domain::apps::{AppLibrary, AppSettings, JobPhase};
    use lar_domain::files::RelativePath;

    use super::super::InstallStoreApp;
    use super::super::fakes::{World, store_app};
    use super::*;

    #[tokio::test]
    async fn retry_after_interruption_does_not_reuse_variables_or_a_library_grant() {
        let file = "services:\n  web:\n    image: x:1\n    environment: {LEVEL: info}\n";
        let world = World::new(vec![store_app("web", file)]);
        let id = AppId::parse("web").unwrap();
        let previous = AppSettings {
            display_name: Some("Gallery".into()),
            overrides: AppOverrides {
                volumes: vec![VolumeOverride {
                    service: "web".into(),
                    host_path: "/files/Art".into(),
                    container_path: "/art".into(),
                    read_only: true,
                }],
                ..Default::default()
            },
            ..Default::default()
        };
        world.set_settings("web", previous.clone());
        let rt = world.runtime();
        let install = InstallStoreApp::new(rt.clone());
        let variable = EnvOverride {
            service: "web".into(),
            name: "LEVEL".into(),
            value: "debug".into(),
        };
        let library = AppLibrary {
            service: "web".into(),
            folder: RelativePath::parse("Family/Music").unwrap(),
            writable: true,
        };
        install
            .execute_with_library(&id, &BTreeMap::new(), vec![variable], None, Some(library))
            .await
            .unwrap();
        world.interrupt_tasks();
        assert_eq!(world.last_job().error_code, Some("app_job_interrupted"));
        assert_eq!(rt.settings.get(&id).await.unwrap().overrides.volumes.len(), 2);

        install
            .execute(&id, &BTreeMap::new(), vec![], None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        assert_eq!(rt.settings.get(&id).await.unwrap(), previous);
        let yaml = world.compose_of("web").unwrap();
        assert!(yaml.contains("LEVEL: info"));
        assert!(yaml.contains("/files/Art"));
        assert!(!yaml.contains("/files/Family/Music"));
    }
}
