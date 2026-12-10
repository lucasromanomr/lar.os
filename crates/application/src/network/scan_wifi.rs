use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::NetworkControl;

/// Use case: ask the radio to look for networks again.
#[derive(Clone)]
pub struct ScanWifi {
    control: Arc<dyn NetworkControl>,
}

opaque_debug!(ScanWifi);

impl ScanWifi {
    pub fn new(control: Arc<dyn NetworkControl>) -> Self {
        Self { control }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        self.control.request_scan().await
    }
}
