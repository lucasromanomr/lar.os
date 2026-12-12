use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::Username;
use lar_domain::migration::{
    Action, ItemKind, MigrationPlan, MigrationSource, Note, PlanItem, Snapshot, SourceShare, Target,
};
use lar_domain::shares::{ShareName, ShareSpec};

use super::adopt_app::note_unpinned;
use super::{AdoptApp, LarSide};
use crate::shares::CreateShare;

/// Use case: bring over everything the plan marks `Import`, and report what was done.
#[derive(Clone)]
pub struct RunMigration {
    source: Arc<dyn MigrationSource>,
    lar: LarSide,
    adopt: AdoptApp,
    create_share: CreateShare,
}

impl std::fmt::Debug for RunMigration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunMigration").finish_non_exhaustive()
    }
}

impl RunMigration {
    pub fn new(
        source: Arc<dyn MigrationSource>,
        lar: LarSide,
        adopt: AdoptApp,
        create_share: CreateShare,
    ) -> Self {
        Self {
            source,
            lar,
            adopt,
            create_share,
        }
    }

    pub async fn execute(&self) -> Result<MigrationPlan, DomainError> {
        let snapshot = self.source.read().await?;
        let target = self.lar.target().await?;
        let mut plan = MigrationPlan::build(self.source.kind(), &snapshot, target.clone());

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
            match self.lar.users.create_first(&username, hash).await {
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
                Ok(unpinned) => {
                    item.action = Action::Done;
                    note_unpinned(item, &unpinned);
                }
                Err(e) => {
                    item.action = Action::Manual;
                    item.note = Some(Note::AdoptionFailed);
                    item.reason = Some(e.to_string());
                }
            }
        }

        let owner = self.owner(&snapshot).await?;
        let share_items = plan.items.iter_mut().filter(|i| i.kind == ItemKind::Share);
        for (item, share) in share_items.zip(&snapshot.shares) {
            if item.action == Action::Import {
                let result = self.add_share(&target, share, owner.clone()).await;
                finish(item, result);
            }
        }
        Ok(plan)
    }

    /// The LarOS account that matches the old system's first one, if it exists:
    /// it can sign in to imported shares to write.
    async fn owner(&self, snapshot: &Snapshot) -> Result<Option<Username>, DomainError> {
        let Some(name) = snapshot
            .accounts
            .first()
            .and_then(|a| Username::parse(&a.username).ok())
        else {
            return Ok(None);
        };
        Ok(self
            .lar
            .users
            .find_credentials(&name)
            .await?
            .map(|c| c.user.username))
    }

    /// Shares the same folder under the same name. the previous installation lets anyone on the
    /// network in as a guest, so guests keep reading; the owner signs in to write.
    async fn add_share(
        &self,
        target: &Target,
        share: &SourceShare,
        owner: Option<Username>,
    ) -> Result<(), DomainError> {
        let path = target
            .share_path(&share.path)
            .ok_or_else(|| DomainError::Invalid("the folder is outside the Files root".into()))?;
        let spec = ShareSpec::new(
            ShareName::parse(&share.name)?,
            path,
            false,
            true,
            owner.into_iter().collect(),
        )?;
        self.create_share.execute(spec).await.map(drop)
    }
}

fn finish(item: &mut PlanItem, result: Result<(), DomainError>) {
    match result {
        Ok(()) => item.action = Action::Done,
        Err(e) => {
            item.action = Action::Manual;
            item.note = Some(Note::ImportFailed);
            item.reason = Some(e.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::AppId;
    use lar_domain::auth::UserRepository as _;
    use lar_domain::migration::SourceApp;
    use lar_domain::shares::ShareStore as _;

    use super::*;
    use crate::migration::fakes::{FixedSource, MemoryUsers, Recorder, lar_side, snapshot_with};
    use crate::shares::fakes::World;

    fn app(id: &str) -> SourceApp {
        SourceApp {
            id: AppId::parse(id).unwrap(),
            name: id.into(),
            icon: None,
            web_port: Some(8096),
            project: id.into(),
            compose: Some("services:\n  web:\n    image: jellyfin/jellyfin:10.9\n".into()),
        }
    }

    fn run(users: Arc<MemoryUsers>, world: Arc<Recorder>, apps: Vec<SourceApp>) -> RunMigration {
        let mut snapshot = snapshot_with("Lucas");
        snapshot.apps = apps;
        let shares = World::new();
        let mut lar = lar_side(users);
        lar.shares = shares.store.clone();
        RunMigration::new(
            Arc::new(FixedSource(snapshot)),
            lar,
            AdoptApp::new(world.clone(), world),
            CreateShare::new(shares.coordinator(), shares.users()),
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
        assert!(apps.iter().all(|i| i.action == Action::Done && i.note.is_none()));
        assert_eq!(world.calls.lock().unwrap().len(), 6);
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

    #[tokio::test]
    async fn shares_the_same_folders_with_guests_and_the_owner() {
        let shares = World::new();
        let mut snapshot = snapshot_with("lucas");
        snapshot.shares = vec![
            SourceShare {
                name: "torrents".into(),
                path: "/DATA/Media".into(),
            },
            SourceShare {
                name: "gone".into(),
                path: "/DATA/gone".into(),
            },
            SourceShare {
                name: "usb".into(),
                path: "/mnt/usb".into(),
            },
        ];
        let mut lar = lar_side(Arc::default());
        lar.shares = shares.store.clone();
        let world = Arc::new(Recorder::default());
        let plan = RunMigration::new(
            Arc::new(FixedSource(snapshot)),
            lar,
            AdoptApp::new(world.clone(), world),
            CreateShare::new(shares.coordinator(), shares.users()),
        )
        .execute()
        .await
        .unwrap();
        let items: Vec<_> = plan.items.iter().filter(|i| i.kind == ItemKind::Share).collect();
        assert_eq!(items[0].action, Action::Done, "{:?}", items[0].reason);
        assert_eq!(
            (items[1].action, items[1].note),
            (Action::Manual, Some(Note::ImportFailed))
        );
        assert!(items[1].reason.as_deref().unwrap().contains("gone"));
        assert_eq!(
            (items[2].action, items[2].note),
            (Action::Later, Some(Note::OutsideFilesRoot))
        );
        let saved = shares.store.list().await.unwrap();
        assert_eq!(saved.len(), 1);
        let spec = &saved[0].spec;
        assert_eq!(spec.path().as_str(), "Media");
        assert!(spec.guest_access() && !spec.read_only());
        assert_eq!(
            spec.users().iter().map(Username::as_str).collect::<Vec<_>>(),
            ["lucas"]
        );
    }
}
