use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::migration::{Action, ItemKind, LegacyStacks, MigrationPlan, MigrationSource};

use super::LarSide;
use super::adopt_app::{note_unpinned, pin};

/// Use case: show what a migration would do, without changing anything. Apps
/// whose images cannot all be pinned to the exact build they run are marked.
#[derive(Clone)]
pub struct PreviewMigration {
    source: Arc<dyn MigrationSource>,
    lar: LarSide,
    legacy: Arc<dyn LegacyStacks>,
}

impl std::fmt::Debug for PreviewMigration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewMigration").finish_non_exhaustive()
    }
}

impl PreviewMigration {
    pub fn new(source: Arc<dyn MigrationSource>, lar: LarSide, legacy: Arc<dyn LegacyStacks>) -> Self {
        Self { source, lar, legacy }
    }

    pub async fn execute(&self) -> Result<MigrationPlan, DomainError> {
        let snapshot = self.source.read().await?;
        let target = self.lar.target().await?;
        let mut plan = MigrationPlan::build(self.source.kind(), &snapshot, target);
        // App items follow the snapshot's app order.
        let app_items = plan.items.iter_mut().filter(|i| i.kind == ItemKind::App);
        for (item, app) in app_items.zip(&snapshot.apps) {
            if item.action != Action::Import {
                continue;
            }
            match pin(self.legacy.as_ref(), app).await {
                Ok((_, unpinned)) => note_unpinned(item, &unpinned),
                // Taking it over will fail the same way and say so.
                Err(e) => tracing::warn!(app = %app.id, error = %e, "images of the old app not read"),
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::AppId;
    use lar_domain::auth::UserRepository as _;
    use lar_domain::migration::{Note, SourceApp};

    use super::*;
    use crate::migration::fakes::{FixedSource, MemoryUsers, Recorder, lar_side, snapshot_with};

    #[tokio::test]
    async fn plans_without_writing() {
        let users = Arc::new(MemoryUsers::default());
        let mut snapshot = snapshot_with("lucas");
        snapshot.apps = vec![SourceApp {
            id: AppId::parse("tools").unwrap(),
            name: "Tools".into(),
            icon: None,
            web_port: None,
            project: "tools".into(),
            compose: Some(
                "services:\n  web:\n    image: jellyfin/jellyfin:10.9\n  tool:\n    image: local/tool\n"
                    .into(),
            ),
        }];
        let legacy = Arc::new(Recorder::default());
        let plan = PreviewMigration::new(
            Arc::new(FixedSource(snapshot)),
            lar_side(users.clone()),
            legacy.clone(),
        )
        .execute()
        .await
        .unwrap();
        let account = plan.items.iter().find(|i| i.kind == ItemKind::Account).unwrap();
        assert_eq!(account.action, Action::Import);
        assert!(!users.any_exists().await.unwrap());
        let app = plan.items.iter().find(|i| i.kind == ItemKind::App).unwrap();
        assert_eq!(
            (app.action, app.note),
            (Action::Import, Some(Note::ImageNotPinned))
        );
        assert_eq!(app.reason.as_deref(), Some("tool (local/tool)"));
        assert_eq!(*legacy.calls.lock().unwrap(), ["images tools"], "nothing parked");
    }
}
