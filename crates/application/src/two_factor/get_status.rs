//! Whether the signed-in user has two-factor on.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::two_factor::TwoFactorStore;

/// What the account page shows about two-factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoFactorStatus {
    /// Whether sign-in asks for a code.
    pub enabled: bool,
    /// Unused recovery codes left.
    pub recovery_codes_left: u32,
}

/// Use case: read one's own two-factor status.
#[derive(Clone)]
pub struct GetTwoFactor {
    store: Arc<dyn TwoFactorStore>,
}

impl std::fmt::Debug for GetTwoFactor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetTwoFactor").finish_non_exhaustive()
    }
}

impl GetTwoFactor {
    pub fn new(store: Arc<dyn TwoFactorStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64) -> Result<TwoFactorStatus, DomainError> {
        let enabled = self.store.record(user_id).await?.is_some_and(|r| r.enabled);
        let recovery_codes_left = if enabled {
            self.store.recovery_codes_left(user_id).await?
        } else {
            0
        };
        Ok(TwoFactorStatus {
            enabled,
            recovery_codes_left,
        })
    }
}
