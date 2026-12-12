//! The environment a store app starts with: what the user typed in the
//! install dialog plus a random value for each empty signing secret.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppOverrides, ComposeFile, EnvNeed, EnvOverride, VolumeOverride};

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
    if env.is_empty() && library.is_none() {
        return Ok(());
    }
    let mut settings = rt.settings.get(id).await?;
    settings.overrides.env = env;
    settings.overrides.volumes = library.into_iter().collect();
    rt.settings.save(id, &settings).await
}
