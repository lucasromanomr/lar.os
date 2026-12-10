use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppSource, ComposeFile, CustomApp};
use lar_domain::migration::{
    AppInstaller, LegacyStacks, Note, PlanItem, SourceApp, SourceKind, pin_running_images,
};

/// Use case: take one app over from the old system. Its containers are parked
/// (stopped and renamed, never deleted), LarOS installs the adapted compose file
/// under its own project, and if that fails the old containers are put back.
/// The file is first pinned to the exact images the old containers run, so a
/// tag pulled again since then is not started on the old data.
#[derive(Clone)]
pub struct AdoptApp {
    legacy: Arc<dyn LegacyStacks>,
    installer: Arc<dyn AppInstaller>,
}

impl std::fmt::Debug for AdoptApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdoptApp").finish_non_exhaustive()
    }
}

impl AdoptApp {
    pub fn new(legacy: Arc<dyn LegacyStacks>, installer: Arc<dyn AppInstaller>) -> Self {
        Self { legacy, installer }
    }

    /// Takes `app` over. Answers the services left on their tag (see
    /// [`pin_running_images`]), for the report.
    pub async fn execute(&self, source: SourceKind, app: &SourceApp) -> Result<Vec<String>, DomainError> {
        let mut custom = CustomApp {
            id: app.id.clone(),
            name: app.name.clone(),
            icon: app.icon.clone(),
            web_port: app.web_port,
            web_path: "/".into(),
            compose: String::new(),
            source: AppSource::Imported {
                from: source_name(source).into(),
            },
        };
        // Checked first so a bad name or icon never stops the old app.
        custom.check()?;
        let (compose, unpinned) = pin(self.legacy.as_ref(), app).await?;
        custom.compose = compose;
        // Parking stops at the first container it cannot set aside; the ones
        // already parked are put back so a failed takeover leaves the old app running.
        if let Err(e) = self.legacy.park(&app.project).await {
            if let Err(back) = self.legacy.restore(&app.project).await {
                tracing::warn!(project = %app.project, error = %back, "old app not put back after parking failed");
            }
            return Err(e);
        }
        let installed = self.installer.install(custom).await;
        if installed.is_err()
            && let Err(e) = self.legacy.restore(&app.project).await
        {
            return Err(DomainError::External {
                what: "putting the old app back",
                reason: e.to_string(),
            });
        }
        installed.map(|()| unpinned)
    }
}

/// Marks an app's plan line when some of its images stay on their tag.
pub(super) fn note_unpinned(item: &mut PlanItem, unpinned: &[String]) {
    if !unpinned.is_empty() {
        item.note = Some(Note::ImageNotPinned);
        item.reason = Some(unpinned.join(", "));
    }
}

/// `app`'s compose file pinned to the images its old containers run, and the
/// services left on their tag. Reads Docker; changes nothing.
pub(super) async fn pin(
    legacy: &dyn LegacyStacks,
    app: &SourceApp,
) -> Result<(String, Vec<String>), DomainError> {
    let Some(compose) = &app.compose else {
        return Err(DomainError::Invalid(format!("{} has no compose file", app.name)));
    };
    let mut file = ComposeFile::parse(compose)?;
    let running = legacy.images(&app.project).await?;
    let unpinned = pin_running_images(&mut file, &running);
    Ok((file.to_yaml()?, unpinned))
}

fn source_name(source: SourceKind) -> &'static str {
    match source {
        SourceKind::Homeio => "homeio",
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::apps::AppId;

    use super::*;
    use crate::migration::fakes::Recorder;

    fn jellyfin(icon: Option<&str>) -> SourceApp {
        SourceApp {
            id: AppId::parse("jellyfin").unwrap(),
            name: "Jellyfin".into(),
            icon: icon.map(Into::into),
            web_port: Some(8096),
            project: "jellyfin".into(),
            compose: Some(
                "services:\n  web:\n    image: jellyfin/jellyfin:10.9\n  tool:\n    image: local/tool\n"
                    .into(),
            ),
        }
    }

    fn adopt(world: &Arc<Recorder>) -> AdoptApp {
        AdoptApp::new(world.clone(), world.clone())
    }

    #[tokio::test]
    async fn parks_the_old_app_then_installs_it_in_lar() {
        let world = Arc::new(Recorder::default());
        let unpinned = adopt(&world)
            .execute(SourceKind::Homeio, &jellyfin(None))
            .await
            .unwrap();
        assert_eq!(
            *world.calls.lock().unwrap(),
            [
                "images jellyfin",
                "park jellyfin",
                "install jellyfin from Imported { from: \"homeio\" }"
            ]
        );
        assert_eq!(unpinned, ["tool (local/tool)"]);
        let compose = world.installed.lock().unwrap().clone().unwrap();
        assert!(
            compose.contains("jellyfin/jellyfin:10.9@sha256:running"),
            "{compose}"
        );
        assert!(compose.contains("image: local/tool\n"), "{compose}");
    }

    #[tokio::test]
    async fn puts_the_old_app_back_when_lar_cannot_run_it() {
        let world = Arc::new(Recorder {
            fail_install: true,
            ..Recorder::default()
        });
        let result = adopt(&world).execute(SourceKind::Homeio, &jellyfin(None)).await;
        assert!(matches!(result, Err(DomainError::Conflict(_))));
        assert_eq!(world.calls.lock().unwrap().last().unwrap(), "restore jellyfin");
    }

    #[tokio::test]
    async fn puts_the_old_app_back_when_parking_fails_half_way() {
        let world = Arc::new(Recorder {
            fail_park: true,
            ..Recorder::default()
        });
        let result = adopt(&world).execute(SourceKind::Homeio, &jellyfin(None)).await;
        assert!(matches!(result, Err(DomainError::Conflict(_))));
        assert_eq!(
            *world.calls.lock().unwrap(),
            ["images jellyfin", "park jellyfin", "restore jellyfin"]
        );
    }

    #[tokio::test]
    async fn invalid_details_never_stop_the_old_app() {
        let world = Arc::new(Recorder::default());
        let result = adopt(&world)
            .execute(SourceKind::Homeio, &jellyfin(Some("/relative/icon.png")))
            .await;
        assert_eq!(result.unwrap_err().code(), Some("app_icon_not_link"));
        assert!(world.calls.lock().unwrap().is_empty());
    }
}
