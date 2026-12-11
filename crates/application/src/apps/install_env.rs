//! The environment a store app starts with: what the user typed in the
//! install dialog plus a random value for each empty signing secret.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppOverrides, ComposeFile, EnvNeed, EnvOverride};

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

/// Saves `env` as the app's variables before its first start, so the install
/// job runs the file with them applied. Returns whether anything was saved.
pub(super) async fn keep_env(
    rt: &AppsRuntime,
    id: &AppId,
    env: Vec<EnvOverride>,
) -> Result<bool, DomainError> {
    if env.is_empty() {
        return Ok(false);
    }
    let mut settings = rt.settings.get(id).await?;
    settings.overrides.env = env;
    rt.settings.save(id, &settings).await?;
    Ok(true)
}
