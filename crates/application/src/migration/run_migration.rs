use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::auth::{UserRepository, Username};
use lar_domain::migration::{Action, ItemKind, MigrationPlan, MigrationSource, Note};

use super::{AdoptApp, current_target};

/// Use case: bring over everything the plan marks `Import`, and report what was done.
#[derive(Clone)]
pub struct RunMigration {
    source: Arc<dyn MigrationSource>,
    users: Arc<dyn UserRepository>,
    apps: Arc<dyn AppRepository>,
    adopt: AdoptApp,
}

impl std::fmt::Debug for RunMigration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunMigration").finish_non_exhaustive()
    }
}

impl RunMigration {
    pub fn new(
        source: Arc<dyn MigrationSource>,
        users: Arc<dyn UserRepository>,
        apps: Arc<dyn AppRepository>,
        adopt: AdoptApp,
    ) -> Self {
        Self {
            source,
            users,
            apps,
            adopt,
        }
    }

    pub async fn execute(&self) -> Result<MigrationPlan, DomainError> {
        let snapshot = self.source.read().await?;
        let target = current_target(&*self.users, &*self.apps).await?;
        let mut plan = MigrationPlan::build(self.source.kind(), &snapshot, target);

        // The plan marks at most the first account `Import`, and only with a readable hash.
        let item = plan
            .items
            .iter_mut()
            .find(|i| i.kind == ItemKind::Account && i.action == Action::Import);
        let account = snapshot.accounts.first();
        if let (Some(item), Some(account)) = (item, account)
            && let Some(hash) = &account.password_hash
        {
            let username = Username::parse(&account.username)?;
            match self.users.create_first(&username, hash).await {
                Ok(_) => (item.action, item.note) = (Action::Done, None),
                // Someone finished first-run setup in between: the account they made stays.
                Err(DomainError::Conflict(_)) => {
                    (item.action, item.note) = (Action::Skip, Some(Note::AccountExists));
                }
                Err(e) => return Err(e),
            }
        }

        // App items follow the snapshot's app order. One app failing does not stop the others.
        let app_items = plan.items.iter_mut().filter(|i| i.kind == ItemKind::App);
        for (item, app) in app_items.zip(&snapshot.apps) {
            if item.action != Action::Import {
                continue;
            }
            match self.adopt.execute(plan.source, app).await {
                Ok(()) => item.action = Action::Done,
                Err(e) => {
                    item.action = Action::Manual;
                    item.note = Some(Note::AdoptionFailed);
                    item.reason = Some(e.to_string());
                }
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::AppId;
    use lar_domain::migration::SourceApp;

    use super::*;
    use crate::migration::fakes::{Apps, FixedSource, MemoryUsers, Recorder, snapshot_with};

    fn app(id: &str) -> SourceApp {
        SourceApp {
            id: AppId::parse(id).unwrap(),
            name: id.into(),
            icon: None,
            web_port: Some(8096),
            project: id.into(),
            compose: Some("services: {}".into()),
        }
    }

    fn run(users: Arc<MemoryUsers>, world: Arc<Recorder>, apps: Vec<SourceApp>) -> RunMigration {
        let mut snapshot = snapshot_with("Lucas");
        snapshot.apps = apps;
        RunMigration::new(
            Arc::new(FixedSource(snapshot)),
            users,
            Arc::new(Apps::default()),
            AdoptApp::new(world.clone(), world),
        )
    }

    #[tokio::test]
    async fn creates_the_account_with_the_old_password_hash() {
        let users = Arc::new(MemoryUsers::default());
        let plan = run(users.clone(), Arc::default(), vec![])
            .execute()
            .await
            .unwrap();
        let item = plan.items.iter().find(|i| i.kind == ItemKind::Account).unwrap();
        assert_eq!(item.action, Action::Done);
        let stored = users
            .find_credentials(&Username::parse("lucas").unwrap())
            .await
            .unwrap()
            .unwrap();
        assert!(stored.password_hash.starts_with("$scrypt$"));
    }

    #[tokio::test]
    async fn running_twice_does_not_duplicate() {
        let users = Arc::new(MemoryUsers::default());
        run(users.clone(), Arc::default(), vec![])
            .execute()
            .await
            .unwrap();
        let plan = run(users.clone(), Arc::default(), vec![])
            .execute()
            .await
            .unwrap();
        let item = plan.items.iter().find(|i| i.kind == ItemKind::Account).unwrap();
        assert_eq!(item.note, Some(Note::AccountExists));
        assert_eq!(users.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn takes_every_app_over() {
        let world = Arc::new(Recorder::default());
        let plan = run(
            Arc::default(),
            world.clone(),
            vec![app("jellyfin"), app("immich")],
        )
        .execute()
        .await
        .unwrap();
        let apps: Vec<_> = plan.items.iter().filter(|i| i.kind == ItemKind::App).collect();
        assert!(apps.iter().all(|i| i.action == Action::Done));
        assert_eq!(world.calls.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn a_failed_app_is_reported_and_the_rest_continue() {
        let world = Arc::new(Recorder {
            fail_install: true,
            ..Recorder::default()
        });
        let plan = run(
            Arc::default(),
            world.clone(),
            vec![app("jellyfin"), app("immich")],
        )
        .execute()
        .await
        .unwrap();
        let apps: Vec<_> = plan.items.iter().filter(|i| i.kind == ItemKind::App).collect();
        assert!(
            apps.iter()
                .all(|i| i.action == Action::Manual && i.note == Some(Note::AdoptionFailed))
        );
        assert!(apps[0].reason.as_deref().unwrap().contains("8096"));
        assert_eq!(
            world
                .calls
                .lock()
                .unwrap()
                .iter()
                .filter(|c| c.starts_with("restore"))
                .count(),
            2
        );
    }
}
