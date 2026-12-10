//! Reads the compose file the user can edit: the app's original file, on top
//! of which its settings still apply.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile};

use super::AppsRuntime;
use super::update_app::current_file;

/// The editable compose file of an app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppCompose {
    pub yaml: String,
    /// Whether it differs from the file the app came with.
    pub edited: bool,
}

/// Use case: an app's editable compose file.
#[derive(Clone, Debug)]
pub struct GetAppCompose {
    rt: AppsRuntime,
}

impl GetAppCompose {
    /// Builds the use case.
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// `NotFound` when the app is not installed.
    pub async fn execute(&self, id: &AppId) -> Result<AppCompose, DomainError> {
        super::require(self.rt.repo.as_ref(), id).await?;
        let file = current_file(&self.rt, id).await?;
        let yaml = match self.rt.files.read_base(id).await? {
            Some(text) => text,
            None => file.to_yaml()?,
        };
        Ok(AppCompose {
            yaml,
            edited: is_edited(&self.rt, id, &file).await?,
        })
    }
}

/// Whether the user's edit of the file (`base`) differs from the one kept aside.
pub(super) async fn is_edited(rt: &AppsRuntime, id: &AppId, base: &ComposeFile) -> Result<bool, DomainError> {
    Ok(match rt.files.read_original(id).await? {
        // A kept copy that no longer parses still means the user changed something.
        Some(original) => ComposeFile::parse(&original).map_or(true, |o| &o != base),
        None => false,
    })
}
