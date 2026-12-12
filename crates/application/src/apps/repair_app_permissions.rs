//! Hands an app's data folders back to the user it runs as.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile, OwnershipReport};

use super::AppsRuntime;

/// Use case: "Repair permissions". Creates the app's missing data folders and
/// gives everything below them that root owns to the app's user, for apps
/// whose folders Docker or an older LarOS created as root.
#[derive(Clone, Debug)]
pub struct RepairAppPermissions {
    rt: AppsRuntime,
}

impl RepairAppPermissions {
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// Works from the compose file the app runs from, so folders the user
    /// added in its settings are included.
    pub async fn execute(&self, id: &AppId) -> Result<OwnershipReport, DomainError> {
        let _reservation = self.rt.board.reserve(id)?;
        super::require(self.rt.repo.as_ref(), id).await?;
        let text = self
            .rt
            .files
            .read_compose(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("compose file of {id}")))?;
        let folders = self.rt.data_folders(id, &ComposeFile::parse(&text)?).await?;
        let report = self.rt.files.own_data_folders(id, &folders, true).await?;
        tracing::info!(app = %id, created = report.created, fixed = report.fixed, "repaired app permissions");
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use lar_domain::apps::{DataFolder, FolderOwner};

    use super::super::fakes::{World, installed_store_app};
    use super::*;

    const FILE: &str = "services:
  web:
    image: openlist:4
    user: '1001:1001'
    volumes: ['/files/AppData/web/data:/opt/data', '/files/Media:/media']
  db:
    image: postgres:17
    volumes: ['/files/AppData/web/db:/var/lib/postgresql']
  named:
    image: node:22
    volumes: ['/files/AppData/web/node:/n']
";

    fn id() -> AppId {
        AppId::parse("web").unwrap()
    }

    #[tokio::test]
    async fn repairs_the_folders_of_non_root_services() {
        let world = World::new(vec![]);
        world.install(installed_store_app("web"), FILE);
        world.image_user("node:22", "node");
        world.image_user("postgres:17", "");
        let report = RepairAppPermissions::new(world.runtime())
            .execute(&id())
            .await
            .unwrap();
        assert_eq!(report, OwnershipReport { created: 0, fixed: 2 });
        let owner = |uid, gid| FolderOwner { uid, gid };
        assert_eq!(
            world.owned(),
            vec![(
                vec![
                    DataFolder {
                        folder: "data".into(),
                        owner: owner(1001, 1001)
                    },
                    DataFolder {
                        folder: "node".into(),
                        owner: owner(1000, 1000)
                    },
                ],
                true
            )]
        );
    }

    #[tokio::test]
    async fn repair_honors_app_reservations_even_without_a_visible_job() {
        let world = World::new(vec![]);
        world.install(installed_store_app("web"), FILE);
        let rt = world.runtime();
        let repair = RepairAppPermissions::new(rt.clone());
        let reservation = rt.board.reserve(&id()).unwrap();
        assert_eq!(repair.execute(&id()).await.unwrap_err().code(), Some("app_busy"));
        assert!(world.owned().is_empty());
        drop(reservation);
        repair.execute(&id()).await.unwrap();
        assert!(rt.board.reserve(&id()).is_ok());
    }

    #[tokio::test]
    async fn repair_holds_the_reservation_until_cancelled() {
        let world = World::new(vec![]);
        world.install(installed_store_app("web"), FILE);
        let rt = world.runtime();
        let repair = RepairAppPermissions::new(rt.clone());
        let app = id();
        let mut pending = Box::pin(repair.execute(&app));
        assert!(pending.as_mut().now_or_never().is_none());
        assert_eq!(world.owned().len(), 1);
        assert!(rt.board.reserve(&app).is_err());
        drop(pending);
        assert!(rt.board.reserve(&app).is_ok());
    }

    #[tokio::test]
    async fn unknown_apps_are_not_found() {
        let world = World::new(vec![]);
        let err = RepairAppPermissions::new(world.runtime())
            .execute(&id())
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}
