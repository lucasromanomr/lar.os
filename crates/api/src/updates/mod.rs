//! Routes under `/api/v1/updates`: LarOS's own updates
//! (`docs/features/updates.md`).

mod check;
mod get;
mod install;
mod progress;
mod web;

use axum::Router;
use axum::routing::{get, post};
use lar_application::updates::{
    CheckForUpdates, GetInstallProgress, GetUpdateStatus, InstallUpdate, UpdateStatus,
};
use lar_domain::updates::Release;
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use crate::settings::UpdateChannelDto;

/// Use cases of the updates feature.
#[derive(Debug, Clone)]
pub struct UpdatesState {
    pub status: GetUpdateStatus,
    pub check: CheckForUpdates,
    /// Last attempt and its persisted log.
    pub progress: GetInstallProgress,
    pub install: InstallUpdate,
    /// Manual web-only switch.
    pub web: lar_application::updates::InstallWeb,
}

/// Routes under `/api/v1/updates`.
pub fn routes(state: UpdatesState) -> Router {
    Router::new()
        .route("/", get(get::handle))
        .route("/progress", get(progress::handle))
        .route("/check", post(check::handle))
        .route("/install", post(install::handle))
        .route("/web/{revision}", post(web::handle))
        .with_state(state)
}

/// The updater's activity.
#[derive(Debug, TS)]
#[ts(
    export,
    type = "\"idle\" | \"checking\" | \"downloading\" | \"installing\" | \"failed\""
)]
pub struct UpdateStateDto;

/// The newest release of the channel.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LatestReleaseDto {
    pub version: String,
    /// RFC 3339 UTC.
    pub published_at: Option<String>,
    /// The release's page.
    pub notes_url: String,
    /// Markdown, at most 20 000 characters.
    pub notes: String,
}

impl From<Release> for LatestReleaseDto {
    fn from(r: Release) -> Self {
        Self {
            version: r.version.to_string(),
            published_at: r.published_at,
            notes_url: r.notes_url,
            notes: r.notes,
        }
    }
}

/// The bundled web interface is revision zero.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct WebRevisionDto {
    /// Revision currently served.
    pub current: u32,
    /// Newest compatible revision, if any.
    pub available: Option<u32>,
}

/// Summary returned by status, check and install.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateStatusDto {
    /// False when the server has no update repository configured.
    pub enabled: bool,
    pub current_version: String,
    #[ts(as = "UpdateChannelDto")]
    pub channel: String,
    pub latest: Option<LatestReleaseDto>,
    pub update_available: bool,
    /// Only present when there is a revision to install or restore.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub web: Option<WebRevisionDto>,
    pub auto_install: bool,
    /// RFC 3339 UTC of the last successful check.
    pub last_checked_at: Option<String>,
    #[ts(as = "UpdateStateDto")]
    pub state: String,
    /// 0 to 1 while downloading.
    pub progress: Option<f64>,
    /// Why `state` is `failed` (`update_checksum_mismatch`…).
    pub error_code: Option<String>,
    /// RFC 3339 UTC when checks are rate limited.
    pub retry_at: Option<String>,
}

impl From<UpdateStatus> for UpdateStatusDto {
    fn from(s: UpdateStatus) -> Self {
        Self {
            enabled: s.enabled,
            current_version: s.current.to_string(),
            channel: s.channel.as_str().to_owned(),
            latest: s.latest.map(Into::into),
            update_available: s.update_available,
            web: s.web.map(|w| WebRevisionDto {
                current: w.current,
                available: w.available,
            }),
            auto_install: s.auto_install,
            last_checked_at: s
                .last_checked
                .and_then(|t| OffsetDateTime::from(t).format(&Rfc3339).ok()),
            state: s.state.as_str().to_owned(),
            progress: s.progress,
            error_code: s.error_code.map(str::to_owned),
            retry_at: s.retry_at,
        }
    }
}
