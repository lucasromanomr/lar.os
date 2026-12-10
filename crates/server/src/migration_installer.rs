//! Lets the migration install an app through the apps feature and wait for it:
//! the install runs as a background job, and the migration needs its outcome
//! before it moves on to the next app.

use std::time::Duration;

use async_trait::async_trait;
use lar_application::apps::{InstallCustomApp, ListJobs};
use lar_domain::DomainError;
use lar_domain::apps::{CustomApp, JobPhase};
use lar_domain::migration::AppInstaller;

/// How often the job board is read while an install runs.
const POLL: Duration = Duration::from_secs(1);
/// Image pulls on a Pi over a slow link can take long; past this, give up.
const LIMIT: Duration = Duration::from_secs(60 * 60);

pub struct JobInstaller {
    install: InstallCustomApp,
    jobs: ListJobs,
}

impl JobInstaller {
    pub fn new(install: InstallCustomApp, jobs: ListJobs) -> Self {
        Self { install, jobs }
    }
}

#[async_trait]
impl AppInstaller for JobInstaller {
    async fn install(&self, app: CustomApp) -> Result<(), DomainError> {
        let ticket = self.install.execute(app, None).await?;
        let wait = async {
            loop {
                let job = self.jobs.execute().into_iter().find(|j| j.id == ticket.job_id);
                match job {
                    Some(job) if job.phase == JobPhase::Done => return Ok(()),
                    Some(job) if job.phase == JobPhase::Failed => {
                        let reason = job.error.unwrap_or_else(|| "install failed".into());
                        return Err(DomainError::external("app install", reason));
                    }
                    Some(_) => {}
                    None => return Err(DomainError::external("app install", "the job disappeared")),
                }
                tokio::time::sleep(POLL).await;
            }
        };
        tokio::time::timeout(LIMIT, wait)
            .await
            .unwrap_or_else(|_| Err(DomainError::external("app install", "took more than an hour")))
    }
}
