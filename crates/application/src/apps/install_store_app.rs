use std::collections::BTreeMap;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppLabel, AppSource, ComposeFile, EnvOverride, InstalledApp, JobKind, Permissions, plan_ports,
    require_consent,
};

use super::consent::check_new;
use super::install_env::{first_env, keep_env};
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
    /// variables, consent, already installed), then installs in the
    /// background. `env` holds the variables the user set in the install
    /// dialog; they are saved as the app's settings and empty signing secrets
    /// get random values. An app that asks for host-level power needs
    /// `approved`: the permissions the user saw and allowed, which must cover
    /// everything the file asks for.
    pub async fn execute(
        &self,
        store_id: &AppId,
        overrides: &BTreeMap<u16, u16>,
        env: Vec<EnvOverride>,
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
        let env = first_env(&self.rt, &file, env)?;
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
            notes: app.notes.clone(),
        };
        self.rt.require_new(&record.id).await?;
        let saved = keep_env(&self.rt, &record.id, env).await?;
        let id = record.id.clone();
        let started = install(&self.rt, record, file);
        if started.is_err() && saved {
            // Nothing is installed: the variables must not wait for a later install.
            let _ = self.rt.settings.delete(&id).await;
        }
        started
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
#[path = "install_store_app_tests.rs"]
mod tests;
