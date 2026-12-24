//! Factory reset: the boot step that finishes a staged reset, and the
//! feature's state for the API.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use lar_api::factory_reset::FactoryResetState;
use lar_application::apps::AppsRuntime;
use lar_application::cloudflare::ForgetCloudflare;
use lar_application::factory_reset::{FactoryReset, FactoryResetPorts};
use lar_domain::auth::{PasswordHasher, UserRepository};
use lar_infrastructure::factory_reset::{DataDirReset, RestartSignal, apply_pending};
use tokio_util::sync::CancellationToken;

use crate::config::Config;

/// Finishes a reset staged before the last restart: moves the old state into
/// `backups/`. Runs before the database opens; the files root is never moved,
/// even when it sits inside the data folder (the development layout).
pub fn apply_at_boot(config: &Config) -> anyhow::Result<()> {
    let backup =
        apply_pending(&config.data_dir, &[&config.files_root]).context("finish the factory reset")?;
    if let Some(backup) = backup {
        tracing::warn!(backup = %backup.display(), "factory reset done (old state in the backup folder, unless it was erased too): starting with no accounts, settings or apps");
    }
    Ok(())
}

/// The feature's state and the signal `main` reads to exit for a restart.
pub fn build(
    config: &Config,
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    apps: &AppsRuntime,
    cloudflare: ForgetCloudflare,
    shutdown: &CancellationToken,
) -> (FactoryResetState, RestartSignal) {
    let restart = RestartSignal::new(shutdown.clone());
    let reset = FactoryReset::new(FactoryResetPorts {
        users,
        hasher,
        apps: apps.repo.clone(),
        compose: apps.compose.clone(),
        cloudflare,
        stager: Arc::new(DataDirReset::new(&config.data_dir)),
        restart: Arc::new(restart.clone()),
    });
    let state = FactoryResetState {
        reset,
        run_delay: Duration::from_secs(1),
    };
    (state, restart)
}
