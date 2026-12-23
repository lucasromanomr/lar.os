use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::approvals::{Approval, ApprovalStore, HeldAction};
use lar_domain::auth::Clock;
use lar_domain::notifications::{Category, Level, NewNotification, Notifier};

/// Use case: hold a token's change until its owner answers, and tell the administrators
/// a request is waiting (once per request).
#[derive(Clone)]
pub struct HoldAction {
    store: Arc<dyn ApprovalStore>,
    clock: Arc<dyn Clock>,
    notifier: Option<Arc<dyn Notifier>>,
}

impl std::fmt::Debug for HoldAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HoldAction").finish_non_exhaustive()
    }
}

impl HoldAction {
    pub fn new(store: Arc<dyn ApprovalStore>, clock: Arc<dyn Clock>) -> Self {
        Self {
            store,
            clock,
            notifier: None,
        }
    }

    /// Also reports each new request to the notification center.
    #[must_use]
    pub fn with_notifier(mut self, notifier: Arc<dyn Notifier>) -> Self {
        self.notifier = Some(notifier);
        self
    }

    pub async fn execute(
        &self,
        user_id: i64,
        token_id: i64,
        action: &HeldAction,
    ) -> Result<Approval, DomainError> {
        let (approval, new) = self
            .store
            .hold(user_id, token_id, action, self.clock.now())
            .await?;
        if new && let Some(notifier) = &self.notifier {
            let n = NewNotification::new(
                Category::Security,
                Level::Warning,
                "agent_approval_requested",
                format!(
                    "{} asks to {} {}",
                    approval.token_name, action.method, action.path
                ),
            )
            .with("token", &approval.token_name)
            .with("method", &action.method)
            .with("path", &action.path);
            notifier.notify(n).await;
        }
        Ok(approval)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;
    use crate::approvals::fakes::MemoryApprovals;
    use crate::auth::fakes::FakeClock;

    #[derive(Default)]
    struct Told(Mutex<Vec<NewNotification>>);

    #[async_trait]
    impl Notifier for Told {
        async fn notify(&self, n: NewNotification) {
            self.0.lock().unwrap().push(n);
        }
    }

    #[tokio::test]
    async fn holds_once_and_tells_once() {
        let told = Arc::new(Told::default());
        let hold = HoldAction::new(
            Arc::new(MemoryApprovals::default()),
            Arc::new(FakeClock::default()),
        )
        .with_notifier(told.clone());
        let action = HeldAction::new(
            "DELETE",
            "/api/v1/apps/photos?deleteData=true&token=approval-notification-fixture",
            br#"{"password":"approval-notification-fixture"}"#,
        );
        let first = hold.execute(1, 7, &action).await.unwrap();
        let again = hold.execute(1, 7, &action).await.unwrap();
        assert_eq!(first.id, again.id);
        let told = told.0.lock().unwrap();
        assert_eq!(told.len(), 1);
        assert_eq!(
            told[0].param("path"),
            Some("/api/v1/apps/photos?deleteData=true&token=[hidden]")
        );
        assert!(!format!("{:?}", told[0]).contains("approval-notification-fixture"));
    }
}
