//! Checks shared by the settings and compose editor use cases: the settings
//! must fit the file they apply to, and new host ports must be free.

use std::collections::{BTreeMap, BTreeSet};

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppSettings, ComposeFile, GpuDevices, plan_ports};

use super::AppsRuntime;

/// `settings` fit `base`: read-only folders it mounts, services it has, extra
/// folders inside the files root or the app's data folder.
pub(super) fn check_settings(
    rt: &AppsRuntime,
    id: &AppId,
    settings: &AppSettings,
    base: &ComposeFile,
) -> Result<(), DomainError> {
    settings.check(&base.bind_sources())?;
    let data = rt.files.data_dir(id);
    settings
        .overrides
        .check(base, &[rt.defaults.files_root.as_str(), data.as_str()])
}

/// A client never sees or replaces the credentials shared by bundled services.
pub(super) fn retain_recipe_fields(
    base: &ComposeFile,
    previous: &AppSettings,
    next: &mut AppSettings,
) -> Result<(), DomainError> {
    let managed = base.managed_fields();
    let private = |e: &lar_domain::apps::EnvOverride| managed.contains(&(e.service.clone(), e.name.clone()));
    if next.overrides.env.iter().any(private) {
        return Err(DomainError::invalid(
            "app_env_managed",
            "this value is managed by LarOS",
        ));
    }
    next.overrides
        .env
        .extend(previous.overrides.env.iter().filter(|e| private(e)).cloned());
    base.with_settings(next, &GpuDevices::default()).check_recipe()
}

/// Fails when `base` with `settings` would publish a host port twice
/// (`Invalid`) or one that something else already uses (`Conflict`). Ports
/// the app publishes now are its own and stay allowed.
pub(super) async fn ensure_free_ports(
    rt: &AppsRuntime,
    id: &AppId,
    base: &ComposeFile,
    settings: &AppSettings,
) -> Result<(), DomainError> {
    let next = base.with_settings(settings, &GpuDevices::default());
    if let Some(port) = next.clashing_port() {
        let message = format!("host port {port} is published twice");
        return Err(DomainError::invalid("app_host_port_twice", message).with("port", port));
    }
    let own: BTreeSet<u16> = match rt.files.read_compose(id).await? {
        Some(text) => ComposeFile::parse(&text)
            .map(|f| f.published_ports().iter().map(|p| p.published).collect())
            .unwrap_or_default(),
        None => BTreeSet::new(),
    };
    let fresh: Vec<_> = next
        .published_ports()
        .into_iter()
        .filter(|p| !own.contains(&p.published))
        .collect();
    if fresh.is_empty() {
        return Ok(());
    }
    plan_ports(&fresh, &rt.taken_ports().await?, &BTreeMap::new())?
        .require_free()
        .map(drop)
}
