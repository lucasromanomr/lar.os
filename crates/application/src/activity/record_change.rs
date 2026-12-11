use std::sync::Arc;

use lar_domain::activity::{ActivityStore, NewChange};
use lar_domain::auth::Clock;

/// Paths that change only the look or the reading state of one screen; recording them would
/// bury real changes (moving a desktop icon, marking a notification read, a terminal session).
const QUIET_PREFIXES: [&str; 4] = [
    "/api/v1/desktop",
    "/api/v1/notifications",
    "/api/v1/terminal",
    "/api/v1/search",
];

/// Use case: put a finished change on the timeline. Never fails the request it describes:
/// a failed write is logged.
#[derive(Clone)]
pub struct RecordChange {
    store: Arc<dyn ActivityStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for RecordChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordChange").finish_non_exhaustive()
    }
}

impl RecordChange {
    pub fn new(store: Arc<dyn ActivityStore>, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    /// Whether a request is worth recording: a write that is not on the quiet list.
    pub fn wants(method: &str, path: &str) -> bool {
        NewChange::is_change(method) && !QUIET_PREFIXES.iter().any(|p| path.starts_with(p))
    }

    pub async fn execute(&self, change: NewChange) {
        if let Err(e) = self.store.add(&change, self.clock.now()).await {
            tracing::warn!(error = %e, path = %change.path, "could not record a change");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::SystemTime;

    use async_trait::async_trait;
    use lar_domain::DomainError;
    use lar_domain::activity::Change;

    use super::*;

    #[test]
    fn records_writes_but_not_screen_state() {
        assert!(RecordChange::wants("POST", "/api/v1/apps/immich/restart"));
        assert!(!RecordChange::wants("GET", "/api/v1/apps"));
        assert!(!RecordChange::wants("PUT", "/api/v1/desktop/icons"));
        assert!(!RecordChange::wants("POST", "/api/v1/notifications/read"));
    }

    #[derive(Default)]
    struct Store(Mutex<Vec<NewChange>>);

    #[async_trait]
    impl ActivityStore for Store {
        async fn add(&self, change: &NewChange, _: SystemTime) -> Result<(), DomainError> {
            self.0.lock().unwrap().push(change.clone());
            Ok(())
        }
        async fn list(&self, _: Option<i64>, _: u32) -> Result<Vec<Change>, DomainError> {
            Ok(vec![])
        }
    }

    struct Now;

    impl Clock for Now {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH
        }
    }

    #[tokio::test]
    async fn stores_the_change() {
        let store = Arc::new(Store::default());
        RecordChange::new(store.clone(), Arc::new(Now))
            .execute(NewChange::new("lucas", "DELETE", "/api/v1/links/3", 204, None))
            .await;
        assert_eq!(store.0.lock().unwrap()[0].path, "/api/v1/links/3");
    }
}
