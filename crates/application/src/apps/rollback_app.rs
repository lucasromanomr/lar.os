use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile, JobKind, JobPhase};

use super::rollback_images::restore;
use super::{AppsRuntime, JobTicket};

/// Use case: go back to the version an app ran before its last update.
#[derive(Clone, Debug)]
pub struct RollbackApp {
    rt: AppsRuntime,
}

impl RollbackApp {
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    pub async fn execute(&self, id: &AppId) -> Result<JobTicket, DomainError> {
        let mut record = super::require(self.rt.repo.as_ref(), id).await?;
        let text = self
            .rt
            .files
            .read_previous(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("previous version of {id}")))?;
        let (previous, backed_up) = ComposeFile::parse_rollback(&text)?;
        let label = self.rt.label_of(&record).await?;
        let job = self.rt.board.start(id, JobKind::Rollback, label)?;
        let ticket = JobTicket {
            job_id: job.id(),
            app_id: id.clone(),
        };
        self.rt.run(job, move |rt, job| async move {
            job.phase(JobPhase::RollingBack, "going back to the previous version");
            restore(&rt, &job, &previous, &backed_up).await?;
            record.version = previous.version_of(None);
            rt.repo.save(&record).await
        });
        Ok(ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{World, installed_store_app};
    use super::*;

    #[tokio::test]
    async fn restores_the_previous_file_and_images() {
        let world = World::new(vec![]);
        world.install(
            installed_store_app("web"),
            "services:\n  web:\n    image: nginx:2\n",
        );
        let rollback = RollbackApp::new(world.runtime());
        let id = AppId::parse("web").unwrap();
        assert!(matches!(
            rollback.execute(&id).await,
            Err(DomainError::NotFound(_))
        ));

        world.previous("web", "services:\n  web:\n    image: nginx:1\n");
        world.image("lar-rollback/web-web:prev");
        rollback.execute(&id).await.unwrap();
        world.settle().await;
        assert_eq!(world.last_job().phase, JobPhase::Done);
        assert!(world.compose_of("web").unwrap().contains("nginx:1"));
        assert_eq!(world.saved("web").unwrap().version.as_deref(), Some("1"));
        assert_eq!(
            world.calls(),
            ["tag lar-rollback/web-web:prev nginx:1", "up lar-web"]
        );
    }
}
