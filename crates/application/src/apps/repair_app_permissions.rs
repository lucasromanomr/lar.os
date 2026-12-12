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
        super::require(self.rt.repo.as_ref(), id).await?;
        if self.rt.board.latest(id).is_some_and(|j| !j.phase.is_final()) {
            return Err(DomainError::conflict("app_busy", "the app is busy").with("app", id));
        }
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
    async fn unknown_apps_are_not_found() {
        let world = World::new(vec![]);
        let err = RepairAppPermissions::new(world.runtime())
            .execute(&id())
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}
