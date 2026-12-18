//! Changes an app's settings. Anything that changes its containers runs as a
//! `reconfigure` job that goes back to the old settings when the app does not start.
//! The name, icon and automatic updates are saved without touching the containers.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppSettings, ComposeFile, ImagePolicy, JobKind, JobPhase};

use super::image_versions::{pins_for, prepare_tags};
use super::settings_check::{check_settings, ensure_free_ports};
use super::update_app::current_file;
use super::{AppsRuntime, JobTicket};

/// Use case: save an app's settings and apply them.
#[derive(Clone, Debug)]
pub struct UpdateAppSettings {
    rt: AppsRuntime,
}

impl UpdateAppSettings {
    /// Builds the use case.
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// Saves `next`. Returns the job applying it, or `None` when only fields
    /// that leave the containers as they are changed.
    pub async fn execute(&self, id: &AppId, next: AppSettings) -> Result<Option<JobTicket>, DomainError> {
        let record = super::require(self.rt.repo.as_ref(), id).await?;
        let base = current_file(&self.rt, id).await?;
        let previous = self.rt.settings.get(id).await?;
        let mut next = next;
        if record.selection_endpoint().is_some() {
            super::settings_check::retain_recipe_fields(&base, &previous, &mut next)?;
        }
        check_settings(&self.rt, id, &next, &base)?;
        let tags_changed = next.overrides.image_tags != previous.overrides.image_tags;
        if tags_changed && (previous.image_policy.is_pinned() || next.image_policy.is_pinned()) {
            return Err(DomainError::invalid(
                "app_image_tag_pinned",
                "unpin the current builds before changing image tags",
            ));
        }
        let next = AppSettings {
            image_policy: self.pins(&base, &previous.image_policy, &next).await?,
            ..next
        };
        if next.same_containers(&previous) {
            let _reservation = self.rt.board.reserve(id)?;
            self.rt.settings.save(id, &next).await?;
            return Ok(None);
        }
        ensure_free_ports(&self.rt, id, &base, &next).await?;
        let label = self.rt.label_of(&record).await?;
        let job = self.rt.board.start(id, JobKind::Reconfigure, label)?;
        let ticket = JobTicket {
            job_id: job.id(),
            app_id: id.clone(),
        };
        // A protected tag change must keep the old settings until the copy commits.
        let plan = if tags_changed {
            self.rt.protection_plan(id).await?
        } else {
            None
        };
        if plan.is_none() {
            self.rt.settings.save(id, &next).await?;
        }
        self.rt.run(job, move |rt, job| async move {
            let id = job.app().clone();
            let _protected = rt.protect(&job, plan).await?;
            if plan.is_some() {
                rt.settings.save(&id, &next).await?;
            }
            if tags_changed {
                let tagged = base.with_image_tags(&next.overrides.image_tags);
                if let Err(error) = prepare_tags(&rt, &job, &tagged, &record.source).await {
                    job.phase(
                        JobPhase::RollingBack,
                        "restoring settings after image preparation failed",
                    );
                    rt.settings.save(&id, &previous).await?;
                    return Err(error);
                }
            }
            let applied = async {
                // Apps installed before settings existed get their original file now.
                rt.files.write_base(&id, &base.to_yaml()?).await?;
                rt.launch(&job, &base, &next).await
            };
            let Err(e) = applied.await else {
                return Ok(());
            };
            job.phase(JobPhase::RollingBack, "going back to the previous settings");
            rt.settings.save(&id, &previous).await?;
            rt.launch(&job, &base, &previous)
                .await
                .map_err(|back| DomainError::External {
                    what: "settings and rollback",
                    reason: format!("{e}; rollback: {back}"),
                })?;
            let message =
                format!("the app did not start with the new settings, so the previous ones are back: {e}");
            Err(DomainError::conflict("app_settings_rolled_back", message))
        });
        Ok(Some(ticket))
    }

    /// The policy to save. Asking to pin keeps the pins already made, or pins
    /// the builds running now; following the tags drops them.
    async fn pins(
        &self,
        base: &ComposeFile,
        previous: &ImagePolicy,
        next: &AppSettings,
    ) -> Result<ImagePolicy, DomainError> {
        match (&next.image_policy, previous) {
            (ImagePolicy::Follow, _) => Ok(ImagePolicy::Follow),
            (ImagePolicy::Pinned(_), ImagePolicy::Pinned(_)) => Ok(previous.clone()),
            (ImagePolicy::Pinned(_), ImagePolicy::Follow) => {
                let tagged = base.with_image_tags(&next.overrides.image_tags);
                let pins = pins_for(&self.rt, &tagged).await?;
                if pins.is_empty() {
                    return Err(DomainError::invalid(
                        "app_nothing_to_pin",
                        "no image of this app has a registry digest to pin",
                    ));
                }
                Ok(ImagePolicy::Pinned(pins))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppNetwork, GpuMode, ImageRef, RestartPolicy};

    use super::super::fakes::{World, installed_store_app};
    use super::*;

    const FILE: &str = "services:\n  web:\n    image: nginx:1\n    volumes: ['/files/Media:/media']\n";

    fn world() -> (World, AppId) {
        let world = World::new(vec![]);
        world.install(installed_store_app("web"), FILE);
        (world, AppId::parse("web").unwrap())
    }

    #[tokio::test]
    async fn applies_settings_and_keeps_the_original() {
        let (world, id) = world();
        let next = AppSettings {
            restart: Some(RestartPolicy::Always),
            memory_mib: Some(256),
            read_only: vec!["/files/Media".into()],
            network: AppNetwork::Shared,
            gpu: GpuMode::Auto,
            ..AppSettings::default()
        };
        let ticket = UpdateAppSettings::new(world.runtime())
            .execute(&id, next.clone())
            .await
            .unwrap();
        assert!(ticket.is_some());
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        let running = world.compose_of("web").unwrap();
        assert!(
            running.contains("/dev/dri/renderD128") && running.contains("\"993\""),
            "{running}"
        );
        assert!(running.contains("mem_limit: 256m") && running.contains("/files/Media:/media:ro"));
        assert_eq!(world.networks(), ["lar-shared"]);
        let plain = UpdateAppSettings::new(world.runtime());
        plain.execute(&id, AppSettings::default()).await.unwrap();
        world.settle().await;
        assert!(!world.compose_of("web").unwrap().contains("mem_limit"));
    }

    #[tokio::test]
    async fn auto_update_alone_needs_no_job() {
        let (world, id) = world();
        let next = AppSettings {
            auto_update: true,
            ..AppSettings::default()
        };
        assert_eq!(
            UpdateAppSettings::new(world.runtime())
                .execute(&id, next)
                .await
                .unwrap(),
            None
        );
        assert!(world.calls().contains(&"save-settings web".to_owned()));
    }

    #[tokio::test]
    async fn goes_back_when_the_app_does_not_start() {
        let (world, id) = world();
        world.fail_up();
        let next = AppSettings {
            memory_mib: Some(64),
            ..AppSettings::default()
        };
        UpdateAppSettings::new(world.runtime())
            .execute(&id, next)
            .await
            .unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Failed);
        assert_eq!(
            world.runtime().settings.get(&id).await.unwrap(),
            AppSettings::default()
        );
        assert!(
            !world.compose_of("web").unwrap().contains("mem_limit"),
            "the old settings run again"
        );
    }

    #[tokio::test]
    async fn rejects_bad_settings_and_unknown_apps() {
        let (world, id) = world();
        let update = UpdateAppSettings::new(world.runtime());
        let bad = AppSettings {
            read_only: vec!["/etc".into()],
            ..AppSettings::default()
        };
        assert!(matches!(
            update.execute(&id, bad).await,
            Err(DomainError::Rule {
                code: "app_folder_not_mounted",
                ..
            })
        ));
        let ghost = AppId::parse("ghost").unwrap();
        assert!(matches!(
            update.execute(&ghost, AppSettings::default()).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn pins_the_running_build_and_unpins_back_to_the_tag() {
        let (world, id) = world();
        world.digests("nginx:1", "nginx@sha256:aa", "sha256:aa");
        let update = UpdateAppSettings::new(world.runtime());
        let pin = AppSettings {
            image_policy: ImagePolicy::Pinned(Default::default()),
            ..AppSettings::default()
        };
        update.execute(&id, pin.clone()).await.unwrap();
        world.settle().await;
        assert!(
            world
                .compose_of("web")
                .unwrap()
                .contains("image: nginx@sha256:aa")
        );
        let saved = world.runtime().settings.get(&id).await.unwrap().image_policy;
        assert_eq!(
            saved,
            ImagePolicy::Pinned([("web".to_owned(), ImageRef::parse("nginx:1@sha256:aa"))].into())
        );
        // Asking again keeps the pin made first, so nothing restarts.
        world.digests("nginx:1", "nginx@sha256:bb", "sha256:bb");
        assert_eq!(update.execute(&id, pin).await.unwrap(), None);
        update.execute(&id, AppSettings::default()).await.unwrap();
        world.settle().await;
        assert!(world.compose_of("web").unwrap().contains("image: nginx:1"));
    }

    #[tokio::test]
    async fn refuses_to_pin_images_built_here() {
        let (world, id) = world();
        let pin = AppSettings {
            image_policy: ImagePolicy::Pinned(Default::default()),
            ..AppSettings::default()
        };
        let refused = UpdateAppSettings::new(world.runtime()).execute(&id, pin).await;
        assert!(matches!(
            refused,
            Err(DomainError::Rule {
                code: "app_nothing_to_pin",
                ..
            })
        ));
    }
}
