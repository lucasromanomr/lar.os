use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppStatus, ContainerAction};
use lar_domain::automations::AppControl;

use crate::apps::{ControlApp, ListApps};

/// Automations reach apps through the apps feature's public use cases.
#[derive(Debug, Clone)]
pub struct AppsBridge {
    list: ListApps,
    control: ControlApp,
}

impl AppsBridge {
    pub fn new(list: ListApps, control: ControlApp) -> Self {
        Self { list, control }
    }
}

#[async_trait]
impl AppControl for AppsBridge {
    async fn statuses(&self) -> Result<Vec<(AppId, AppStatus)>, DomainError> {
        let overview = self.list.execute().await?;
        Ok(overview.apps.into_iter().map(|v| (v.app.id, v.status)).collect())
    }

    async fn control(&self, app: &AppId, action: ContainerAction) -> Result<(), DomainError> {
        self.control.execute(app, action).await
    }
}
