use async_trait::async_trait;

use crate::DomainError;
use crate::apps::CustomApp;

/// Port: installs an app in LarOS and waits until it is running or has failed.
#[async_trait]
pub trait AppInstaller: Send + Sync {
    async fn install(&self, app: CustomApp) -> Result<(), DomainError>;
}
