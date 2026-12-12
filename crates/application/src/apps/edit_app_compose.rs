//! Replaces an app's original compose file with the user's edit and starts it
//! again, going back to the previous file when it does not start.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile, JobKind, JobPhase};

use super::check_app_compose::prepare;
use super::consent::keep_base;
use super::update_app::current_file;
use super::{AppsRuntime, JobTicket};

/// Use case: save an edited compose file. The user wrote it and saw what it
/// asks for in [`super::CheckAppCompose`], so it becomes the accepted file.
#[derive(Clone, Debug)]
pub struct EditAppCompose {
    rt: AppsRuntime,
}

impl EditAppCompose {
    /// Builds the use case.
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// Checks `yaml` like [`super::CheckAppCompose`] (failing on the first
    /// problem) and applies it in a `reconfigure` job. The file the app came
    /// with is kept aside the first time, for [`super::ResetAppCompose`].
    pub async fn execute(&self, id: &AppId, yaml: &str) -> Result<JobTicket, DomainError> {
        let next = prepare(&self.rt, id, yaml).await?;
        let kept = match self.rt.files.read_original(id).await? {
            Some(original) => original,
            None => current_file(&self.rt, id).await?.to_yaml()?,
        };
        replace_base(&self.rt, id, next, Some(kept)).await
    }
}

/// Starts a `reconfigure` job that makes `next` the app's original file and
/// `original` the copy kept aside, then brings the app up with its settings.
/// When that fails, the previous files come back and the app starts from them.
pub(super) async fn replace_base(
    rt: &AppsRuntime,
    id: &AppId,
    next: ComposeFile,
    original: Option<String>,
) -> Result<JobTicket, DomainError> {
    let previous = current_file(rt, id).await?;
    let previous_original = rt.files.read_original(id).await?;
    let record = super::require(rt.repo.as_ref(), id).await?;
    let label = rt.label_of(&record).await?;
    let job = rt.board.start(id, JobKind::Reconfigure, label)?;
    let ticket = JobTicket {
        job_id: job.id(),
        app_id: id.clone(),
    };
    rt.run(job, move |rt, job| async move {
        let id = job.app().clone();
        let settings = rt.settings.get(&id).await?;
        let applied = async {
            rt.files.write_original(&id, original.as_deref()).await?;
            keep_base(&rt, &id, &next).await?;
            let tagged = next.with_image_tags(&settings.overrides.image_tags);
            rt.pull_missing(&job, &tagged).await?;
            rt.launch(&job, &next, &settings).await
        };
        let Err(e) = applied.await else {
            return Ok(());
        };
        job.phase(JobPhase::RollingBack, "going back to the previous compose file");
        let back = async {
            rt.files.write_original(&id, previous_original.as_deref()).await?;
            keep_base(&rt, &id, &previous).await?;
            rt.launch(&job, &previous, &settings).await
        };
        back.await.map_err(|back| DomainError::External {
            what: "compose edit and rollback",
            reason: format!("{e}; rollback: {back}"),
        })?;
        let message = format!("the app did not start with the edited file, so the previous one is back: {e}");
        Err(DomainError::conflict("app_compose_rolled_back", message))
    });
    Ok(ticket)
}
