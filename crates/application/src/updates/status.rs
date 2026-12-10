//! The updater's status as every updates use case answers it.

use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::settings::UpdateChannel;
use lar_domain::updates::{Release, UpdateState, Version};

use super::UpdatesDeps;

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
    pub auto_install: bool,
    pub last_checked: Option<SystemTime>,
    pub state: UpdateState,
    pub progress: Option<f64>,
    pub error_code: Option<&'static str>,
}

/// Reads the settings and the tracker into one status.
pub(super) async fn read(deps: &UpdatesDeps) -> Result<UpdateStatus, DomainError> {
    let settings = deps.settings.load().await?;
    let activity = deps.tracker.snapshot(deps.clock.now());
    let latest = activity.latest.for_channel(settings.update_channel).cloned();
    let update_available = latest.as_ref().is_some_and(|r| r.version > deps.current);
    Ok(UpdateStatus {
        enabled: deps.feed.is_some(),
        current: deps.current.clone(),
        channel: settings.update_channel,
        latest,
        update_available,
        auto_install: settings.auto_install_updates,
        last_checked: activity.last_checked,
        state: activity.state,
        progress: activity.progress,
        error_code: activity.error_code,
    })
}
