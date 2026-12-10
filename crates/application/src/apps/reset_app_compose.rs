//! Puts back the compose file an app came with, dropping the user's edit.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile};

use super::edit_app_compose::replace_base;
use super::settings_check::{check_settings, ensure_free_ports};
use super::{AppsRuntime, JobTicket};

/// Use case: go back to the original compose file.
#[derive(Clone, Debug)]
pub struct ResetAppCompose {
    rt: AppsRuntime,
}

impl ResetAppCompose {
    /// Builds the use case.
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// `Invalid` when the file was never edited, or when the app's settings
    /// refer to something only the edit had; otherwise a `reconfigure` job.
    pub async fn execute(&self, id: &AppId) -> Result<JobTicket, DomainError> {
        super::require(self.rt.repo.as_ref(), id).await?;
        let Some(original) = self.rt.files.read_original(id).await? else {
            return Err(DomainError::invalid(
                "app_compose_not_edited",
                "the compose file was not edited",
            ));
        };
        let file = ComposeFile::parse(&original)?;
        let settings = self.rt.settings.get(id).await?;
        check_settings(&self.rt, id, &settings, &file)?;
        ensure_free_ports(&self.rt, id, &file, &settings).await?;
        replace_base(&self.rt, id, file, None).await
    }
}
