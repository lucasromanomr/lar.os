use lar_domain::DomainError;
use lar_domain::shares::TimeMachine;

use super::SharesCoordinator;

/// Use case: read the Time Machine destination.
#[derive(Debug, Clone)]
pub struct GetTimeMachine {
    shares: SharesCoordinator,
}

impl GetTimeMachine {
    pub fn new(shares: SharesCoordinator) -> Self {
        Self { shares }
    }

    pub async fn execute(&self) -> Result<TimeMachine, DomainError> {
        self.shares.store().time_machine().await
    }
}
