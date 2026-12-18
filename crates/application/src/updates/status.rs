//! The updater's status as every updates use case answers it.

use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::settings::UpdateChannel;
use lar_domain::updates::{InstallOutcome, InstallStep, Release, UpdateState, Version};

use super::UpdatesDeps;

/// Interface revisions compatible with this server.
#[derive(Debug, Clone, PartialEq)]
pub struct WebStatus {
    /// Zero denotes the bundled interface.
    pub current: u32,
    /// Highest newer revision on this channel.
    pub available: Option<u32>,
}

/// What the Software update screen shows.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateStatus {
    /// False when `LAR_UPDATE_REPO` is empty.
    pub enabled: bool,
    pub current: Version,
    pub channel: UpdateChannel,
    /// The newest release of the channel, from the last check.
    pub latest: Option<Release>,
    /// `latest` is newer than `current`.
    pub update_available: bool,
    /// Present if an interface can be installed or restored.
    pub web: Option<WebStatus>,
    pub auto_install: bool,
    pub last_checked: Option<SystemTime>,
    pub state: UpdateState,
    pub progress: Option<f64>,
    pub error_code: Option<&'static str>,
    /// RFC 3339 UTC if GitHub is limiting checks.
    pub retry_at: Option<String>,
}

/// Reads the settings and the tracker into one status.
pub(super) async fn read(deps: &UpdatesDeps) -> Result<UpdateStatus, DomainError> {
    let settings = deps.settings.load().await?;
    let install = super::get_install_progress::snapshot(deps).await?;
    let activity = deps.tracker.snapshot();
    let (state, progress, error_code) = match install {
        Some(s) if s.outcome == InstallOutcome::Running && s.step == InstallStep::Download => (
            UpdateState::Downloading,
            Some(f64::from(s.download_percent) / 100.0),
            None,
        ),
        Some(s) if s.outcome == InstallOutcome::Running => (UpdateState::Installing, None, None),
        Some(s) if s.outcome == InstallOutcome::Failed && activity.state == UpdateState::Idle => {
            (UpdateState::Failed, None, Some("update_install_failed"))
        }
        _ => (activity.state, None, activity.error_code),
    };
    let latest = activity.latest.for_channel(settings.update_channel).cloned();
    let update_available = latest.as_ref().is_some_and(|r| r.version > deps.current);
    // A missing marker must never block normal server upgrades.
    let mut web = None;
    if deps.feed.is_some()
        && let Some(installer) = &deps.web
        && let Ok(current) = installer.revision().await
    {
        let available = latest
            .as_ref()
            .and_then(|r| lar_domain::updates::web_offer(r, &deps.current, current))
            .map(|(number, _)| number);
        if current > 0 || available.is_some() {
            web = Some(WebStatus { current, available });
        }
    }
    Ok(UpdateStatus {
        web,
        enabled: deps.feed.is_some(),
        current: deps.current.clone(),
        channel: settings.update_channel,
        latest,
        update_available,
        auto_install: settings.auto_install_updates,
        last_checked: activity.last_checked,
        state,
        progress,
        error_code,
        retry_at: activity
            .retry_at
            .filter(|_| error_code == Some("update_rate_limited")),
    })
}
