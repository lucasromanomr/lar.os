//! Background operations on apps (install, update, roll back, remove) and the
//! events the UI follows them by.

use std::fmt;

use super::AppId;

/// The name and icon a job shows its app with, taken when the job starts, so
/// an app that is not installed yet can already have an icon on the desktop.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppLabel {
    pub name: String,
    /// Icon URL, when the app has one.
    pub icon: Option<String>,
}

/// Identifier of a job, unique while the server runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(pub u64);

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// What a job does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Install,
    Update,
    Rollback,
    /// Applies changed settings, going back to the old ones if the app does not start.
    Reconfigure,
    Remove,
}

/// Where a job is. `Done` and `Failed` are final.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobPhase {
    Queued,
    /// Downloading images.
    Pulling,
    /// Creating and starting containers, waiting for them to be healthy.
    Starting,
    /// Compose started. The app is preparing its web page.
    Preparing,
    /// Going back to the previous version after a failed update.
    RollingBack,
    /// Stopping containers and deleting files.
    Removing,
    Done,
    Failed,
}

impl JobPhase {
    pub fn is_final(self) -> bool {
        matches!(self, Self::Done | Self::Failed)
    }
}

/// A snapshot of one job.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: JobId,
    pub app_id: AppId,
    /// The app's name and icon as the job started.
    pub label: AppLabel,
    pub kind: JobKind,
    pub phase: JobPhase,
    /// From 0 to 1, for a progress bar.
    pub progress: f32,
    /// Image bytes downloaded so far, and the total known so far.
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// What is happening, for people (e.g. the image being pulled).
    pub message: String,
    /// Why the job failed, in English for logs and developers.
    pub error: Option<String>,
    /// The broken rule's code when the failure has one, so the UI can word
    /// it in the user's language with `error_params`.
    pub error_code: Option<&'static str>,
    /// Values for the translated failure text.
    pub error_params: Vec<(&'static str, String)>,
}

/// Something the UI should know about right away.
#[derive(Debug, Clone, PartialEq)]
pub enum AppEvent {
    /// A job moved.
    Job(Job),
    /// A container of an app started, stopped, died or changed health.
    Container { app_id: AppId, action: String },
}
