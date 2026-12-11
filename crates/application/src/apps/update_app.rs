//! Updates an app to the store's current file or to the newest builds of its tags.

use std::collections::BTreeMap;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppSettings, AppSource, ComposeFile, ImageRef, InstalledApp, JobKind, JobLogLevel, JobPhase,
    Permissions, carry_ports, require_consent,
};

use super::consent::{ConsentCheck, check_change};
use super::get_app_compose::is_edited;
use super::image_versions::repin;
use super::{AppsRuntime, JobHandle, JobTicket};

/// Use case: update an app, going back on its own when the new version does not start.
///
/// Store apps move to the catalog's current file, keeping the ports the user
/// chose; other apps, and store apps whose file the user edited, pull their
/// images again (moving tags such as `latest`). A new file that asks for
/// host-level power, or for more than the user accepted, needs their approval.
#[derive(Clone, Debug)]
pub struct UpdateApp {
    rt: AppsRuntime,
}

impl UpdateApp {
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// Starts the update. `approved` is what the user allowed after seeing
    /// [`Self::consent`]; without it, an update that needs consent is refused
    /// with `app_permissions_unapproved`.
    pub async fn execute(
        &self,
        id: &AppId,
        approved: Option<&Permissions>,
    ) -> Result<JobTicket, DomainError> {
        let mut record = super::require(self.rt.repo.as_ref(), id).await?;
        let current = current_file(&self.rt, id).await?;
        let edited = is_edited(&self.rt, id, &current).await?;
        let next = self.next_file(&mut record, &current, edited)?;
        let consent = check_change(&self.rt, id, &next).await?;
        require_consent(consent.needed, &consent.permissions, approved)?;
        let label = self.rt.label_of(&record).await?;
        let job = self.rt.board.start(id, JobKind::Update, label)?;
        let ticket = JobTicket {
            job_id: job.id(),
            app_id: id.clone(),
        };
        self.rt.run(job, move |rt, job| async move {
            keep_current_images(&rt, &record.id, &current).await?;
            rt.files.save_previous(&record.id).await?;
            let settings = rt.settings.get(&record.id).await?;
            let outcome = async {
                rt.pull_all(&job, &next).await?;
                // A pinned app moves its pins to the builds just pulled.
                if settings.image_policy.is_pinned() {
                    let image_policy = repin(&rt, &next, &settings.image_policy).await?;
                    let pinned = AppSettings {
                        image_policy,
                        ..settings.clone()
                    };
                    rt.settings.save(&record.id, &pinned).await?;
                }
                rt.start(&job, &next).await
            }
            .await;
            match outcome {
                Ok(()) => rt.repo.save(&record).await,
                Err(e) => {
                    job.phase(JobPhase::RollingBack, "going back to the previous version");
                    if settings.image_policy.is_pinned() {
                        rt.settings.save(&record.id, &settings).await?;
                    }
                    restore(&rt, &job, &current)
                        .await
                        .map_err(|back| DomainError::External {
                            what: "update and rollback",
                            reason: format!("{e}; rollback: {back}"),
                        })?;
                    let message = format!("the update failed and the previous version is back: {e}");
                    Err(DomainError::conflict("app_update_rolled_back", message))
                }
            }
        });
        Ok(ticket)
    }

    /// What the update would ask for, and whether the user must allow it
    /// first (automatic updates hold when they must).
    pub async fn consent(&self, id: &AppId) -> Result<ConsentCheck, DomainError> {
        let mut record = super::require(self.rt.repo.as_ref(), id).await?;
        let current = current_file(&self.rt, id).await?;
        let edited = is_edited(&self.rt, id, &current).await?;
        let next = self.next_file(&mut record, &current, edited)?;
        check_change(&self.rt, id, &next).await
    }

    /// The file to update to; sets the record's new version. An app whose
    /// file the user edited keeps that file and only pulls its images again.
    fn next_file(
        &self,
        record: &mut InstalledApp,
        current: &ComposeFile,
        edited: bool,
    ) -> Result<ComposeFile, DomainError> {
        let AppSource::Store { store_id } = &record.source else {
            return Ok(current.clone());
        };
        if edited {
            return Ok(current.clone());
        }
        let app = self.rt.store_app(&AppId::parse(store_id)?)?;
        let defaults = &self.rt.defaults;
        let fresh = ComposeFile::render(&app.compose, &defaults.store_render(&record.id, BTreeMap::new()))?;
        let moves = carry_ports(&current.published_ports(), &fresh.published_ports());
        record.version = Some(app.version.clone());
        record.web_scheme = app.web_scheme;
        record.notes = app.notes.clone();
        ComposeFile::render(&app.compose, &defaults.store_render(&record.id, moves))
    }
}

/// The app's original compose file (before its settings), or the one it runs
/// from for apps installed before settings existed; `NotFound` without either.
pub(super) async fn current_file(rt: &AppsRuntime, id: &AppId) -> Result<ComposeFile, DomainError> {
    let text = match rt.files.read_base(id).await? {
        Some(base) => base,
        None => rt
            .files
            .read_compose(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("compose file of {id}")))?,
    };
    ComposeFile::parse(&text)
}

/// Names every image `file` runs `lar-rollback/<app>-<service>:prev`, so an
/// update that moves a tag cannot lose the image it replaced.
async fn keep_current_images(rt: &AppsRuntime, id: &AppId, file: &ComposeFile) -> Result<(), DomainError> {
    for (service, image) in file.images() {
        if rt.images.exists(&image).await? {
            rt.images.tag(&image, &ImageRef::rollback(id, &service)).await?;
        }
    }
    Ok(())
}

/// Brings back `previous`: its images get their names back from the rollback
/// tags, then the app starts from that file again.
pub(super) async fn restore(
    rt: &AppsRuntime,
    job: &JobHandle,
    previous: &ComposeFile,
) -> Result<(), DomainError> {
    let id = job.app();
    for (service, image) in previous.images() {
        let kept = ImageRef::rollback(id, &service);
        if rt.images.exists(&kept).await? {
            job.log(JobLogLevel::Info, &format!("Bringing back {image}"));
            rt.images.tag(&kept, &image).await?;
        }
    }
    rt.start(job, previous).await
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{World, installed_store_app, store_app};
    use super::*;

    const V1: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n";
    const V2: &str = "services:\n  web:\n    image: nginx:2\n    ports: ['8080:80']\n";

    fn id() -> AppId {
        AppId::parse("web").unwrap()
    }

    fn world() -> World {
        let world = World::new(vec![store_app("web", V2)]);
        world.install(installed_store_app("web"), &V1.replace("8080:80", "9090:80"));
        world
    }

    #[tokio::test]
    async fn moves_to_the_store_version_keeping_chosen_ports() {
        let world = world();
        UpdateApp::new(world.runtime())
            .execute(&id(), None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        let yaml = world.compose_of("web").unwrap();
        assert!(yaml.contains("nginx:2") && yaml.contains("9090:80"), "{yaml}");
        assert_eq!(world.saved("web").unwrap().version.as_deref(), Some("2.0"));
        assert_eq!(
            world.calls(),
            [
                "tag nginx:1 lar-rollback/web-web:prev",
                "save-previous web",
                "pull nginx:2",
                "up lar-web"
            ]
        );
    }

    #[tokio::test]
    async fn a_failed_update_rolls_back_on_its_own() {
        let world = world();
        world.fail_pull("nginx:2");
        UpdateApp::new(world.runtime())
            .execute(&id(), None)
            .await
            .unwrap();
        world.settle().await;
        let job = world.last_job();
        assert_eq!(job.phase, JobPhase::Failed);
        assert!(job.error.unwrap().contains("previous version is back"));
        assert!(world.compose_of("web").unwrap().contains("nginx:1"));
        assert_eq!(
            world.calls(),
            [
                "tag nginx:1 lar-rollback/web-web:prev",
                "save-previous web",
                "pull nginx:2",
                "tag lar-rollback/web-web:prev nginx:1",
                "up lar-web"
            ]
        );
    }

    #[tokio::test]
    async fn unknown_apps_and_busy_apps_are_refused() {
        let world = world();
        let update = UpdateApp::new(world.runtime());
        let missing = update.execute(&AppId::parse("nope").unwrap(), None).await;
        assert!(matches!(missing, Err(DomainError::NotFound(_))));
        let label = lar_domain::apps::AppLabel::default();
        let _busy = world
            .runtime()
            .board
            .start(&id(), JobKind::Remove, label)
            .unwrap();
        assert!(matches!(
            update.execute(&id(), None).await,
            Err(DomainError::Rule { code: "app_busy", .. })
        ));
    }

    #[tokio::test]
    async fn a_pinned_app_moves_its_pin_to_the_new_build() {
        const LATEST: &str = "services:\n  web:\n    image: nginx:latest\n";
        let world = World::new(vec![store_app("web", LATEST)]);
        world.install(installed_store_app("web"), LATEST);
        world.digests("nginx:latest", "nginx@sha256:old", "sha256:new");
        let pin = |d: &str| {
            lar_domain::apps::ImagePolicy::Pinned(
                [("web".to_owned(), ImageRef::parse(&format!("nginx:latest@{d}")))].into(),
            )
        };
        world.set_settings(
            "web",
            AppSettings {
                image_policy: pin("sha256:old"),
                ..AppSettings::default()
            },
        );
        UpdateApp::new(world.runtime())
            .execute(&id(), None)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        assert_eq!(
            world.runtime().settings.get(&id()).await.unwrap().image_policy,
            pin("sha256:new")
        );
        assert!(world.compose_of("web").unwrap().contains("nginx@sha256:new"));
    }

    #[tokio::test]
    async fn a_new_elevated_file_needs_approval_but_the_accepted_one_does_not() {
        const CAM1: &str = "services:\n  web:\n    image: cam:1\n    privileged: true\n";
        const CAM2: &str = "services:\n  web:\n    image: cam:2\n    privileged: true\n";
        let world = World::new(vec![store_app("web", CAM2)]);
        world.install(installed_store_app("web"), CAM1);
        let update = UpdateApp::new(world.runtime());
        let consent = update.consent(&id()).await.unwrap();
        assert!(consent.needed && consent.permissions.privileged);
        let err = update.execute(&id(), None).await.unwrap_err();
        assert_eq!(err.code(), Some("app_permissions_unapproved"));
        update.execute(&id(), Some(&consent.permissions)).await.unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        assert!(world.approval_of("web").is_some());
        // The file just approved is the accepted one: pulling it again asks nothing.
        assert!(!update.consent(&id()).await.unwrap().needed);
    }
}
