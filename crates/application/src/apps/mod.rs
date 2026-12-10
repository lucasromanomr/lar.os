mod control_app;
mod control_container;
mod follow_container_logs;
mod get_container_logs;
mod get_install_status;
mod install_app;
mod list_containers;
mod list_installed_apps;
mod uninstall_app;
mod update_app;

#[cfg(test)]
mod fakes;

pub use control_app::ControlApp;
pub use control_container::ControlContainer;
pub use follow_container_logs::FollowContainerLogs;
pub use get_container_logs::GetContainerLogs;
pub use get_install_status::GetInstallStatus;
pub use install_app::{InstallApp, InstallPorts};
pub use list_containers::{ContainerUsage, ListContainers};
pub use list_installed_apps::ListInstalledApps;
pub use uninstall_app::UninstallApp;
pub use update_app::UpdateApp;

use std::path::PathBuf;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, ComposeRunner, InstallStatus};

/// Most log lines one request may ask for.
pub const MAX_LOG_TAIL: usize = 5000;

fn check_tail(tail: usize) -> Result<(), DomainError> {
    if (1..=MAX_LOG_TAIL).contains(&tail) {
        Ok(())
    } else {
        Err(DomainError::Invalid(format!(
            "tail must be between 1 and {MAX_LOG_TAIL}"
        )))
    }
}

/// Background part of install and update: pull images, then start, recording
/// each step so the client can follow along.
async fn deploy(
    repo: Arc<dyn AppRepository>,
    compose: Arc<dyn ComposeRunner>,
    app: AppId,
    files: Vec<PathBuf>,
) {
    let outcome = async {
        compose.pull(&app, &files).await?;
        repo.set_status(&app, &InstallStatus::Starting).await?;
        compose.up(&app, &files).await
    }
    .await;
    let status = match outcome {
        Ok(()) => InstallStatus::Ready,
        Err(e) => {
            tracing::warn!(app = %app, error = %e, "app deploy failed");
            InstallStatus::Failed(failure_message(&e))
        }
    };
    if let Err(e) = repo.set_status(&app, &status).await {
        tracing::error!(app = %app, error = %e, "could not record deploy outcome");
    }
}

/// What the user sees when a deploy fails. Compose output can be long; keep the end,
/// which names the cause.
fn failure_message(e: &DomainError) -> String {
    const MAX: usize = 600;
    let text = e.to_string();
    match text.char_indices().rev().nth(MAX - 1) {
        Some((start, _)) => format!("…{}", &text[start..]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_message_keeps_the_end_of_long_errors() {
        let short = DomainError::Invalid("bad".into());
        assert_eq!(failure_message(&short), "bad");
        let long = DomainError::Invalid(format!("{}tail", "x".repeat(1000)));
        let msg = failure_message(&long);
        assert!(msg.starts_with('…') && msg.ends_with("tail"));
        assert_eq!(msg.chars().count(), 601);
    }

    #[test]
    fn tail_is_bounded() {
        assert!(check_tail(1).is_ok() && check_tail(MAX_LOG_TAIL).is_ok());
        assert!(check_tail(0).is_err() && check_tail(MAX_LOG_TAIL + 1).is_err());
    }
}
