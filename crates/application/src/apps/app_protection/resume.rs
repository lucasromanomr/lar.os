//! Restart only the exact containers that were running before an interrupted copy.

use lar_domain::DomainError;
use lar_domain::apps::{AppContainer, AppId, ContainerAction, ContainerState};

use super::capture::project;
use super::{AppProtection, AppsRuntime, unavailable};

pub(super) fn ids(containers: &[AppContainer]) -> Vec<String> {
    let mut ids: Vec<_> = containers.iter().map(|c| c.id.clone()).collect();
    ids.sort();
    ids
}

impl AppProtection {
    /// Called once before scheduling work. An interrupted restore has no marker.
    pub async fn resume_interrupted(&self, rt: &AppsRuntime) {
        let Ok(pending) = self.points.stopped_for_copy().await else {
            tracing::warn!("app protection: could not read interrupted copies");
            return;
        };
        for (id, original) in pending {
            let result = async {
                let _reservation = rt.board.reserve(&id)?;
                if rt.repo.get(&id).await?.is_none() {
                    return self.points.remember_running(&id, &[]).await;
                }
                self.resume(rt, &id, &original).await
            }
            .await;
            if let Err(error) = result {
                tracing::warn!(app = %id, %error, "could not resume app after an interrupted backup");
            }
        }
    }

    pub(super) async fn resume(
        &self,
        rt: &AppsRuntime,
        id: &AppId,
        original: &[String],
    ) -> Result<(), DomainError> {
        let containers = project(rt, id).await?;
        if original.is_empty() || ids(&containers) != original {
            self.points.remember_running(id, &[]).await?;
            return Err(unavailable().with("check", "container_identity"));
        }
        if containers.iter().any(|c| c.state == ContainerState::Exited) {
            rt.files.active_data(id).await?;
            rt.engine.control(&id.project(), ContainerAction::Start).await?;
        }
        let resumed = project(rt, id).await?;
        if ids(&resumed) != original || resumed.iter().any(|c| !c.state.is_running()) {
            return Err(unavailable().with("check", "resumed_state"));
        }
        self.points.remember_running(id, &[]).await
    }
}
