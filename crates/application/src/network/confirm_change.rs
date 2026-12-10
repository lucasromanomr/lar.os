use lar_domain::DomainError;
use lar_domain::network::ChangeToken;

use super::ChangeCoordinator;

/// Use case: the browser still reaches the server, so keep the pending change.
#[derive(Clone)]
pub struct ConfirmChange {
    changes: ChangeCoordinator,
}

opaque_debug!(ConfirmChange);

impl ConfirmChange {
    pub fn new(changes: ChangeCoordinator) -> Self {
        Self { changes }
    }

    pub async fn execute(&self, token: &str) -> Result<(), DomainError> {
        let token = ChangeToken::parse_hex(token)?;
        self.changes.confirm(&token).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::network::fakes::Fakes;
    use crate::network::{ROLLBACK_AFTER, SetWifiEnabled};

    async fn pending(f: &Fakes) -> String {
        SetWifiEnabled::new(f.net.clone(), f.changes.clone())
            .execute(true, lar_domain::network::RequestOrigin::default())
            .await
            .unwrap()
            .token
            .to_hex()
    }

    #[tokio::test]
    async fn confirm_keeps_change_and_frees_slot() {
        let f = Fakes::default();
        let token = pending(&f).await;
        let confirm = ConfirmChange::new(f.changes.clone());
        confirm.execute(&token).await.unwrap();
        assert_eq!(f.guard.log(), ["create wlan0 105", "confirm /cp/1"]);
        assert!(f.changes.pending().is_none());
        // A retry whose first answer was lost is told "kept" again.
        confirm.execute(&token).await.unwrap();
        assert_eq!(f.guard.log().len(), 2, "kept once only");
        // A new change may start.
        pending(&f).await;
    }

    #[tokio::test]
    async fn wrong_or_expired_token() {
        let f = Fakes::default();
        let token = pending(&f).await;
        let confirm = ConfirmChange::new(f.changes.clone());
        let wrong = "ff".repeat(32);
        assert!(matches!(
            confirm.execute(&wrong).await.unwrap_err(),
            DomainError::NotFound(_)
        ));
        assert!(matches!(
            confirm.execute("nope").await.unwrap_err(),
            DomainError::Invalid(_)
        ));
        // A wrong guess does not cancel the real change.
        f.clock.advance(ROLLBACK_AFTER - Duration::from_secs(1));
        assert!(confirm.execute(&token).await.is_ok());

        let token = pending(&f).await;
        f.clock.advance(ROLLBACK_AFTER);
        assert!(matches!(
            confirm.execute(&token).await.unwrap_err(),
            DomainError::NotFound(_)
        ));
    }

    #[tokio::test]
    async fn already_rolled_back_is_a_conflict() {
        let f = Fakes::default();
        let token = pending(&f).await;
        *f.guard.vanished.lock().unwrap() = true;
        let err = ConfirmChange::new(f.changes.clone())
            .execute(&token)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
        assert!(f.changes.pending().is_none());
    }

    #[tokio::test]
    async fn busy_slot_asks_for_a_retry() {
        let f = Fakes::default();
        let _running = f.changes.begin().await.unwrap();
        let err = ConfirmChange::new(f.changes.clone())
            .execute(&"ab".repeat(32))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)));
    }
}
