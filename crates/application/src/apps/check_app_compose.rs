//! Checks an edited compose file without changing anything: it must parse,
//! keep the services the app's settings refer to and publish free ports.

use std::collections::BTreeMap;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppSource, ComposeFile, GpuDevices, InstalledApp, Permissions, RenderSettings,
};

use super::AppsRuntime;
use super::settings_check::{check_settings, ensure_free_ports};

/// What an edited compose file would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeCheck {
    /// Why the file cannot be saved; empty when it can.
    pub errors: Vec<ComposeProblem>,
    /// Powers the file asks for, with the app's settings applied.
    pub permissions: Permissions,
}

/// A rule the file breaks, with what the UI needs to word it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeProblem {
    /// The rule's code (`app_port_in_use`), or `invalid`/`conflict` for a
    /// rule without its own code.
    pub code: &'static str,
    /// Values for the translated text.
    pub params: Vec<(&'static str, String)>,
    /// English text, for logs and developers.
    pub message: String,
}

/// Use case: check an edited compose file.
#[derive(Clone, Debug)]
pub struct CheckAppCompose {
    rt: AppsRuntime,
}

impl CheckAppCompose {
    /// Builds the use case.
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// `NotFound` when the app is not installed; problems with the file are
    /// answered in `errors`.
    pub async fn execute(&self, id: &AppId, yaml: &str) -> Result<ComposeCheck, DomainError> {
        let record = super::require(self.rt.repo.as_ref(), id).await?;
        let file = match render(&self.rt, &record, yaml) {
            Ok(file) => file,
            Err(e) => return refusal(e, Permissions::default()),
        };
        let settings = self.rt.settings.get(id).await?;
        let running = file.with_settings(&settings, &GpuDevices::default());
        let permissions = Permissions::of(
            &running,
            &self.rt.files.data_dir(id),
            &self.rt.defaults.files_root,
        );
        if let Err(e) = check_settings(&self.rt, id, &settings, &file) {
            return refusal(e, permissions);
        }
        if let Err(e) = ensure_free_ports(&self.rt, id, &file, &settings).await {
            return refusal(e, permissions);
        }
        Ok(ComposeCheck {
            errors: vec![],
            permissions,
        })
    }
}

/// A rule the file breaks becomes an answer; anything else stays an error.
fn refusal(e: DomainError, permissions: Permissions) -> Result<ComposeCheck, DomainError> {
    let problem = match e {
        DomainError::Rule {
            code,
            params,
            message,
            ..
        } => ComposeProblem {
            code,
            params,
            message,
        },
        DomainError::Invalid(message) => ComposeProblem {
            code: "invalid",
            params: vec![],
            message,
        },
        DomainError::Conflict(message) => ComposeProblem {
            code: "conflict",
            params: vec![],
            message,
        },
        other => return Err(other),
    };
    Ok(ComposeCheck {
        errors: vec![problem],
        permissions,
    })
}

/// `yaml` as the app's new original file: the LarOS's variables filled in and
/// `/DATA` moved like at install (imported apps keep their host folders).
pub(super) fn render(
    rt: &AppsRuntime,
    record: &InstalledApp,
    yaml: &str,
) -> Result<ComposeFile, DomainError> {
    let imported = matches!(record.source, AppSource::Imported { .. });
    let settings = RenderSettings {
        vars: rt.defaults.vars(&record.id),
        data_root: (!imported).then(|| rt.defaults.files_root.clone()),
        port_moves: BTreeMap::new(),
        fill_empty: Vec::new(),
    };
    ComposeFile::render(yaml, &settings)
}

/// `yaml` rendered, checked against the app's settings and free ports.
pub(super) async fn prepare(rt: &AppsRuntime, id: &AppId, yaml: &str) -> Result<ComposeFile, DomainError> {
    let record = super::require(rt.repo.as_ref(), id).await?;
    let file = render(rt, &record, yaml)?;
    let settings = rt.settings.get(id).await?;
    check_settings(rt, id, &settings, &file)?;
    ensure_free_ports(rt, id, &file, &settings).await?;
    Ok(file)
}
