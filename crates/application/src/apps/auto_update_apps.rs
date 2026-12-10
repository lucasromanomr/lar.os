//! The daily update round: look for updates, then install them for apps the
//! user set to update themselves, unless an update needs the user's approval
//! (host-level power in a new file, or more than the user accepted).

use std::sync::Arc;

use lar_domain::DomainError;

use super::{AppUpdate, AppsRuntime, CheckUpdates, JobTicket, UpdateApp};

/// What one round found and started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoUpdateRound {
    /// Every app with an update.
    pub found: Vec<AppUpdate>,
    /// Updates started on their own.
    pub started: Vec<JobTicket>,
    /// Apps set to update themselves whose update needs the user's approval.
    pub held: Vec<lar_domain::apps::AppId>,
}

/// Use case: check for updates and apply the automatic ones.
#[derive(Debug, Clone)]
pub struct AutoUpdateApps {
    rt: AppsRuntime,
    check: Arc<CheckUpdates>,
    update: UpdateApp,
}

impl AutoUpdateApps {
    /// Builds the use case from the shared update check.
    pub fn new(rt: AppsRuntime, check: Arc<CheckUpdates>, update: UpdateApp) -> Self {
        Self { rt, check, update }
    }

    /// Runs one round. An app that cannot be updated now (a job already
    /// running) is skipped and tried again next round.
    pub async fn execute(&self) -> Result<AutoUpdateRound, DomainError> {
        let found = self.check.execute().await?;
        let mut round = AutoUpdateRound::default();
        for app in &found {
            if !self.rt.settings.get(&app.app_id).await?.auto_update {
                continue;
            }
            if app.consent.needed {
                tracing::info!(app = %app.app_id, "automatic update held: it needs the user's approval");
                round.held.push(app.app_id.clone());
                continue;
            }
            match self.update.execute(&app.app_id, None).await {
                Ok(ticket) => round.started.push(ticket),
                Err(e) => tracing::warn!(app = %app.app_id, error = %e, "automatic update not started"),
            }
        }
        round.found = found;
        Ok(round)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppSettings, JobPhase};

    use super::super::fakes::{World, installed_store_app, store_app};
    use super::*;

    const V1: &str = "services:\n  web:\n    image: nginx:1\n";

    fn round(world: &World) -> AutoUpdateApps {
        let rt = world.runtime();
        AutoUpdateApps::new(
            rt.clone(),
            Arc::new(CheckUpdates::new(rt.clone())),
            UpdateApp::new(rt),
        )
    }

    #[tokio::test]
    async fn updates_only_opted_in_apps_without_new_permissions() {
        let world = World::new(vec![
            store_app("web", "services:\n  web:\n    image: nginx:2\n"),
            store_app(
                "vpn",
                "services:\n  vpn:\n    image: wg:2\n    cap_add: [NET_ADMIN]\n",
            ),
            store_app("blog", "services:\n  blog:\n    image: ghost:2\n"),
        ]);
        world.install(installed_store_app("web"), V1);
        world.install(installed_store_app("vpn"), "services:\n  vpn:\n    image: wg:1\n");
        world.install(
            installed_store_app("blog"),
            "services:\n  blog:\n    image: ghost:1\n",
        );
        let on = AppSettings {
            auto_update: true,
            ..AppSettings::default()
        };
        world.set_settings("web", on.clone());
        world.set_settings("vpn", on);
        let r = round(&world).execute().await.unwrap();
        assert_eq!(r.found.len(), 3);
        assert_eq!(
            r.started.iter().map(|t| t.app_id.as_str()).collect::<Vec<_>>(),
            ["web"]
        );
        assert_eq!(r.held.iter().map(|id| id.as_str()).collect::<Vec<_>>(), ["vpn"]);
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        assert!(world.compose_of("web").unwrap().contains("nginx:2"));
        assert!(world.compose_of("blog").unwrap().contains("ghost:1"));
    }

    #[tokio::test]
    async fn pulls_new_builds_of_moving_tags() {
        const LATEST: &str = "services:\n  web:\n    image: nginx:latest\n";
        let world = World::new(vec![store_app("web", LATEST)]);
        world.install(installed_store_app("web"), LATEST);
        world.set_version("web", "2.0");
        world.digests("nginx:latest", "nginx@sha256:old", "sha256:new");
        world.set_settings(
            "web",
            AppSettings {
                auto_update: true,
                ..AppSettings::default()
            },
        );
        let r = round(&world).execute().await.unwrap();
        assert_eq!(r.started.len(), 1);
        world.settle().await;
        assert!(world.calls().contains(&"pull nginx:latest".to_owned()));
        assert!(
            round(&world).execute().await.unwrap().found.is_empty(),
            "the new build is in use"
        );
    }

    #[tokio::test]
    async fn holds_a_new_file_of_an_elevated_app() {
        let world = World::new(vec![store_app(
            "cam",
            "services:\n  cam:\n    image: cam:2\n    network_mode: host\n",
        )]);
        world.install(
            installed_store_app("cam"),
            "services:\n  cam:\n    image: cam:1\n    network_mode: host\n",
        );
        world.set_settings(
            "cam",
            AppSettings {
                auto_update: true,
                ..AppSettings::default()
            },
        );
        let r = round(&world).execute().await.unwrap();
        assert!(r.started.is_empty());
        assert_eq!(r.held.iter().map(|id| id.as_str()).collect::<Vec<_>>(), ["cam"]);
        assert!(r.found[0].consent.needed);
    }
}
