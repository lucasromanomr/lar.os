//! The body of a run: one snapshot per item, then retention.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ContainerAction};
use lar_domain::backups::{BackupPlan, BackupRun, ItemOutcome, ItemResult, RunState, Subject};

use super::BackupDeps;
use super::activity::failure_code;
use super::deps::repo_of;
use super::notices;

/// Copies every item of `plan` into its repository, saving `run` after each.
pub(super) async fn copy_plan(deps: &BackupDeps, plan: &BackupPlan, mut run: BackupRun) {
    let subjects = match subjects(deps, plan).await {
        Ok(subjects) => subjects,
        Err(e) => {
            tracing::warn!(error = %e, "backup: could not list the apps");
            vec![Subject::System]
        }
    };
    for subject in subjects {
        let result = copy_one(deps, plan, &subject).await;
        run.items.push(result);
        save(deps, &run).await;
    }
    if let Err(e) = deps.engine.thin(&repo_of(plan), &plan.settings.retention).await {
        tracing::warn!(error = %e, plan = plan.id.0, "backup: could not delete old copies");
    }
    run.finish(deps.clock.now());
    save(deps, &run).await;
    if run.state == RunState::Failed {
        notices::run_failed(deps, plan, &run).await;
    }
}

async fn save(deps: &BackupDeps, run: &BackupRun) {
    if let Err(e) = deps.runs.save(run).await {
        tracing::warn!(error = %e, run = run.id.0, "backup: could not save the run");
    }
}

/// The plan's items in run order: settings, apps by name, folders.
pub(super) async fn subjects(deps: &BackupDeps, plan: &BackupPlan) -> Result<Vec<Subject>, DomainError> {
    let settings = &plan.settings;
    let mut subjects = Vec::new();
    if settings.system {
        subjects.push(Subject::System);
    }
    for app in deps.apps.list().await? {
        if settings.apps.includes(&app.id) {
            subjects.push(Subject::App(app.id));
        }
    }
    subjects.extend(settings.folders.iter().cloned().map(Subject::Folder));
    Ok(subjects)
}

async fn copy_one(deps: &BackupDeps, plan: &BackupPlan, subject: &Subject) -> ItemResult {
    let mut skipped = Vec::new();
    let outcome = match copy_subject(deps, plan, subject, &mut skipped).await {
        Ok(outcome) => outcome,
        Err(e) => {
            tracing::warn!(error = %e, item = %subject.tag(), "backup: item failed");
            ItemOutcome::Failed {
                code: failure_code(&e),
            }
        }
    };
    ItemResult {
        subject: subject.clone(),
        outcome,
        skipped,
    }
}

async fn copy_subject(
    deps: &BackupDeps,
    plan: &BackupPlan,
    subject: &Subject,
    skipped: &mut Vec<String>,
) -> Result<ItemOutcome, DomainError> {
    let sources = deps.sources.paths(subject).await?;
    skipped.extend(sources.skipped.iter().map(|p| p.display().to_string()));
    let stopped = match subject {
        Subject::App(id) if plan.settings.stop_apps => stop_if_running(deps, id).await?,
        _ => None,
    };
    let copied = deps
        .engine
        .copy(&repo_of(plan), subject, &sources.paths, &sources.excludes)
        .await;
    if let Some(id) = stopped {
        start_again(deps, &id).await;
    }
    let stats = copied?;
    Ok(ItemOutcome::Done {
        snapshot: stats.snapshot,
        added_bytes: stats.added_bytes,
    })
}

/// Stops the app when any of its containers runs; the id to start again.
pub(super) async fn stop_if_running(deps: &BackupDeps, id: &AppId) -> Result<Option<AppId>, DomainError> {
    let project = id.project();
    let running = deps
        .containers
        .list_containers()
        .await?
        .iter()
        .any(|c| c.project.as_deref() == Some(project.as_str()) && c.state.is_running());
    if !running {
        return Ok(None);
    }
    deps.containers.control(&project, ContainerAction::Stop).await?;
    Ok(Some(id.clone()))
}

/// Starts an app stopped for a copy or restore; a failure is logged, since
/// the copy itself is done.
pub(super) async fn start_again(deps: &BackupDeps, id: &AppId) {
    if let Err(e) = deps
        .containers
        .control(&id.project(), ContainerAction::Start)
        .await
    {
        tracing::error!(error = %e, app = %id, "backup: could not start the app again");
    }
}
