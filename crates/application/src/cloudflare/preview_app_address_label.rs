//! Preview a custom name using the same preflight as saving it.

use super::EditAppAddress;
use super::edit_app_address::scope_changed;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::cloudflare::AppAddressChange;
use lar_domain::gateway::Hostname;

/// Checks a proposed custom name without writing to either store.
#[derive(Clone, Debug)]
pub struct PreviewAppAddressLabel(EditAppAddress);

impl PreviewAppAddressLabel {
    /// Reuses the name editor's local and remote checks.
    pub fn new(editor: EditAppAddress) -> Self {
        Self(editor)
    }

    /// Returns the normalized hostname after checking it is still locally available.
    pub async fn execute(&self, app: &AppId, label: String) -> Result<Hostname, DomainError> {
        let change = AppAddressChange::Label(Some(label));
        let (settings, host) = self.0.check_custom(app, &change).await?;
        let now = self.0.names.snapshot().await?;
        if now.settings.as_ref() != Some(&settings) {
            return Err(scope_changed());
        }
        now.validate(app, &change, self.0.remote.http_port())?;
        Ok(host)
    }
}
