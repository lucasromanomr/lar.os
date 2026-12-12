//! Installs Store apps after checking their settings and image platforms.

use std::collections::BTreeMap;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppLabel, AppSource, ComposeFile, EnvOverride, ImageRef, InstalledApp, JobKind, Permissions,
    plan_ports, require_consent,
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
    /// Uses the shared app runtime to look up the Store and start install jobs.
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
        check_store_images(&self.rt, &file).await?;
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

async fn check_store_images(rt: &AppsRuntime, file: &ComposeFile) -> Result<(), DomainError> {
    let platform = format!("linux/{}", rt.defaults.arch);
    let mut checked = Vec::new();
    for (service, image) in file.images() {
        if let Some(requested) = file.platform(&service)
            && requested != platform
            && !requested
                .strip_prefix(&platform)
                .is_some_and(|rest| rest.starts_with('/'))
        {
            return Err(unsupported_image(&image, &platform));
        }
        if checked.contains(&image) {
            continue;
        }
        // The registry endpoint is best effort. Some manifests only reveal
        // their platform after the pull, so the job also checks the local image.
        if let Ok(platforms) = rt.images.remote_platforms(&image).await
            && !platforms.is_empty()
            && !platforms.contains(&platform)
        {
            return Err(unsupported_image(&image, &platform));
        }
        checked.push(image);
    }
    Ok(())
}

pub(super) async fn check_downloaded_images(rt: &AppsRuntime, file: &ComposeFile) -> Result<(), DomainError> {
    let platform = format!("linux/{}", rt.defaults.arch);
    for (_, image) in file.images() {
        if let Some(found) = rt
            .images
            .local_image(&image)
            .await?
            .and_then(|local| local.platform)
            && found != platform
        {
            return Err(unsupported_image(&image, &platform));
        }
    }
    Ok(())
}

fn unsupported_image(image: &ImageRef, platform: &str) -> DomainError {
    DomainError::invalid(
        "app_image_platform_unsupported",
        format!("image {image} does not support {platform}"),
    )
    .with("image", image)
    .with("platform", platform)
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
            if matches!(record.source, AppSource::Store { .. }) {
                check_downloaded_images(&rt, &file).await?;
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
