//! Remove an installed app and its local public routes.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppPublicNames, JobKind, JobLogLevel, JobPhase};

use super::{AppsRuntime, JobTicket};

/// Use case: remove an app's containers, files and record; its data only when asked.
#[derive(Clone)]
pub struct RemoveApp {
    rt: AppsRuntime,
    public_names: Option<Arc<dyn AppPublicNames>>,
}

impl std::fmt::Debug for RemoveApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveApp").finish_non_exhaustive()
    }
}

impl RemoveApp {
    /// Uses the installed app and container ports from the app runtime.
    pub fn new(rt: AppsRuntime) -> Self {
        Self {
            rt,
            public_names: None,
        }
    }

    /// Connects the public name cleanup once the gateway and tunnel stores are ready.
    pub fn with_public_names(mut self, names: Arc<dyn AppPublicNames>) -> Self {
        self.public_names = Some(names);
        self
    }

    /// With `delete_data`, the app's data folder and named volumes go too.
    pub async fn execute(&self, id: &AppId, delete_data: bool) -> Result<JobTicket, DomainError> {
        let record = super::require(self.rt.repo.as_ref(), id).await?;
        if delete_data && self.rt.files.active_data(id).await?.is_some() {
            return Err(DomainError::conflict(
                "app_data_moved",
                "uninstall while keeping the external data",
            ));
        }
        let label = self.rt.label_of(&record).await?;
        let job = self.rt.board.start(id, JobKind::Remove, label)?;
        tracing::info!(app = %id, delete_data, "removing app at the user's request");
        let ticket = JobTicket {
            job_id: job.id(),
            app_id: id.clone(),
        };
        let names = self.public_names.clone();
        self.rt.run(job, move |rt, job| async move {
            let id = job.app().clone();
            job.phase(JobPhase::Removing, "stopping containers");
            let file = rt
                .files
                .read_compose(&id)
                .await?
                .map(|_| rt.files.compose_path(&id));
            rt.compose
                .down(&id.project(), file.as_deref(), delete_data)
                .await?;
            if let Some(names) = names {
                for host in names.remove(&id).await? {
                    job.log(JobLogLevel::Warn, &format!(
                        "Cloudflare cleanup for {host} is pending. Try removing it again in Settings, Remote access, Public names."
                    ));
                }
            }
            job.phase(JobPhase::Removing, "deleting files");
            rt.files.remove_app(&id).await?;
            if delete_data {
                job.log(JobLogLevel::Info, "Moving the app's data to the trash");
                rt.files.remove_data(&id).await?;
            }
            rt.settings.delete(&id).await?;
            rt.repo.delete(&id).await?;
            tracing::info!(app = %id, delete_data, "app removed");
            Ok(())
        });
        Ok(ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{World, installed_store_app};
    use super::*;

    #[tokio::test]
    async fn removes_with_or_without_data() {
        for (delete_data, expected) in [
            (false, vec!["down lar-web", "remove-app web"]),
            (
                true,
                vec!["down lar-web volumes", "remove-app web", "remove-data web"],
            ),
        ] {
            let world = World::new(vec![]);
            world.install(
                installed_store_app("web"),
                "services:\n  web:\n    image: nginx:1\n",
            );
            RemoveApp::new(world.runtime())
                .execute(&AppId::parse("web").unwrap(), delete_data)
                .await
                .unwrap();
            world.settle().await;
            assert_eq!(world.last_job().phase, JobPhase::Done);
            assert!(world.saved("web").is_none());
            assert_eq!(world.calls(), expected);
        }
    }
}
