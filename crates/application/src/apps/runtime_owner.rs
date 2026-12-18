//! Data folders of app jobs: created owned by the user the container runs
//! as, before Docker would create them owned by root.

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, ComposeFile, ContainerUser, DataFolder, FolderOwner, JobLogLevel, folder_owner,
};

use super::{AppsRuntime, JobHandle};

impl AppsRuntime {
    /// The folders inside the app's data folder that `file` bind-mounts and
    /// that belong to someone other than root, with that owner (see
    /// [`folder_owner`]). The image's user is read only when the service
    /// states none.
    pub(super) async fn data_folders(
        &self,
        id: &AppId,
        file: &ComposeFile,
    ) -> Result<Vec<DataFolder>, DomainError> {
        let fallback = FolderOwner {
            uid: self.defaults.puid,
            gid: self.defaults.pgid,
        };
        let mut folders = Vec::new();
        let data = self
            .files
            .active_data(id)
            .await?
            .unwrap_or_else(|| self.files.data_dir(id));
        for mount in file.data_mounts(&data) {
            let compose = ContainerUser::parse(mount.user.as_deref());
            let image = match (&compose, &mount.image) {
                (ContainerUser::Unset, Some(image)) => {
                    let local = self.images.local_image(image).await?;
                    ContainerUser::parse(local.and_then(|l| l.user).as_deref())
                }
                _ => ContainerUser::Unset,
            };
            if let Some(owner) = folder_owner(compose, image, fallback) {
                folders.push(DataFolder {
                    folder: mount.folder,
                    owner,
                });
            }
        }
        Ok(folders)
    }

    /// Prepares the data folders `file` mounts before its containers are
    /// created. A failure is a warning in the job log, not a failed job: the
    /// app may still run (it did before LarOS prepared its folders), and the
    /// user can repair permissions from its settings.
    pub(super) async fn prepare_data(&self, job: &JobHandle, file: &ComposeFile, repair: bool) {
        let id = job.app();
        let outcome = async {
            let folders = self.data_folders(id, file).await?;
            self.files.own_data_folders(id, &folders, repair).await
        }
        .await;
        match outcome {
            Ok(report) if report.created + report.fixed > 0 => job.log(
                JobLogLevel::Info,
                &format!(
                    "Data folders: {} created, {} handed to the app's user",
                    report.created, report.fixed
                ),
            ),
            Ok(_) => {}
            Err(e) => {
                tracing::warn!(app = %id, error = %e, "preparing the app's data folders");
                job.log(
                    JobLogLevel::Warn,
                    &format!("Could not prepare the data folders: {e}"),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use lar_domain::apps::{AppSettings, JobPhase, RestartPolicy};

    use super::super::fakes::{World, installed_store_app, store_app};
    use super::super::{InstallStoreApp, UpdateAppSettings};
    use super::*;

    const FILE: &str = "services:
  web:
    image: openlist:4
    user: '1001'
    volumes: ['/DATA/AppData/$AppID/data:/opt/data', '/DATA/Media:/media']
";

    fn data() -> Vec<DataFolder> {
        vec![DataFolder {
            folder: "data".into(),
            owner: FolderOwner { uid: 1001, gid: 1001 },
        }]
    }

    #[tokio::test]
    async fn installs_repair_and_settings_changes_only_create() {
        let world = World::new(vec![store_app("web", FILE)]);
        let id = AppId::parse("web").unwrap();
        InstallStoreApp::new(world.runtime())
            .execute(&id, &BTreeMap::new(), Vec::new(), None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        assert_eq!(world.owned(), vec![(data(), true)]);
        assert!(
            world
                .last_log()
                .contains(&"Data folders: 0 created, 1 handed to the app's user".to_owned())
        );

        let next = AppSettings {
            restart: Some(RestartPolicy::Always),
            ..AppSettings::default()
        };
        UpdateAppSettings::new(world.runtime())
            .execute(&id, next)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.owned(), vec![(data(), true), (data(), false)]);
    }

    #[tokio::test]
    async fn root_images_keep_their_folders_as_they_are() {
        let world = World::new(vec![]);
        world.install(
            installed_store_app("web"),
            "services:\n  web:\n    image: nginx:1\n    volumes: ['/files/AppData/web:/d']\n",
        );
        world.image_user("nginx:1", "0");
        let file = ComposeFile::parse(&world.compose_of("web").unwrap()).unwrap();
        let rt = world.runtime();
        assert_eq!(
            rt.data_folders(&AppId::parse("web").unwrap(), &file)
                .await
                .unwrap(),
            vec![]
        );
    }
}
