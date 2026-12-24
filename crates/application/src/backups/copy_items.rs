//! The body of a run: one snapshot per item, then retention.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ContainerAction};
use lar_domain::backups::{BackupPlan, BackupProfile, BackupRun, ItemOutcome, ItemResult, RunState, Subject};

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
            // Fail the run explicitly; never silently replace the requested selection.
            run.items.push(ItemResult {
                subject: Subject::AppList,
                outcome: ItemOutcome::Failed {
                    code: failure_code(&e),
                },
                skipped: Vec::new(),
            });
            let mut remaining = Vec::new();
            if plan.settings.system
                || !matches!(
                    plan.settings.profile,
                    BackupProfile::Legacy | BackupProfile::Custom
                )
            {
                remaining.push(Subject::System);
            }
            if matches!(
                plan.settings.profile,
                BackupProfile::Legacy | BackupProfile::Custom
            ) {
                remaining.extend(plan.settings.folders.iter().cloned().map(Subject::Folder));
            }
            if plan.settings.profile == BackupProfile::Full {
                remaining.push(Subject::Files);
            }
            remaining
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
    } else {
        super::replica_delivery::after_local_run(deps, plan).await;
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
    if settings.system || !matches!(settings.profile, BackupProfile::Legacy | BackupProfile::Custom) {
        subjects.push(Subject::System);
    }
    let include_apps = match settings.profile {
        BackupProfile::System => false,
        BackupProfile::AppSettings | BackupProfile::Full => true,
        _ => settings.apps != lar_domain::backups::AppSelection::Only(Vec::new()),
    };
    if include_apps {
        for app in deps.apps.list().await? {
            if matches!(settings.profile, BackupProfile::AppSettings | BackupProfile::Full)
                || settings.apps.includes(&app.id)
            {
                subjects.push(if settings.profile == BackupProfile::AppSettings {
                    Subject::AppSettings(app.id)
                } else {
                    Subject::App(app.id)
                });
            }
        }
    }
    if matches!(settings.profile, BackupProfile::Legacy | BackupProfile::Custom) {
        subjects.extend(settings.folders.iter().cloned().map(Subject::Folder));
    }
    if settings.profile == BackupProfile::Full {
        subjects.push(Subject::Files);
    }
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
    let destinations = if matches!(plan.settings.profile, BackupProfile::Full | BackupProfile::Custom) {
        deps.plans.list().await?.into_iter().map(|p| p.folder).collect()
    } else {
        Vec::new()
    };
    let sources = deps
        .sources
        .paths_for_backup(subject, plan.settings.profile, &destinations)
        .await?;
    skipped.extend(sources.skipped.iter().map(|p| p.display().to_string()));
    let stopped = match subject {
        Subject::App(id)
            if plan.settings.stop_apps && plan.settings.profile != BackupProfile::AppSettings =>
        {
            stop_for_copy(deps, id).await?
        }
        _ => None,
    };
    let copied = deps
        .engine
        .copy(&repo_of(plan), subject, &sources.paths, &sources.excludes)
        .await;
    if let Some(id) = stopped {
        start_after_copy(deps, &id).await;
    }
    let stats = copied?;
    Ok(ItemOutcome::Done {
        snapshot: stats.snapshot,
        added_bytes: stats.added_bytes,
    })
}

/// Stops the app when any of its containers runs; the id to start again.
pub(super) async fn stop_if_running(deps: &BackupDeps, id: &AppId) -> Result<Option<AppId>, DomainError> {
    if !is_running(deps, id).await? {
        return Ok(None);
    }
    deps.containers
        .control(&id.project(), ContainerAction::Stop)
        .await?;
    Ok(Some(id.clone()))
}

/// Like [`stop_if_running`], remembering the app first: LarOS may stop at any moment from then
/// on, and the next boot starts what is still remembered.
async fn stop_for_copy(deps: &BackupDeps, id: &AppId) -> Result<Option<AppId>, DomainError> {
    if !is_running(deps, id).await? {
        return Ok(None);
    }
    deps.runs.remember_stopped(id).await?;
    if let Err(e) = deps
        .containers
        .control(&id.project(), ContainerAction::Stop)
        .await
    {
        // Part of the app may have stopped already.
        start_after_copy(deps, id).await;
        return Err(e);
    }
    Ok(Some(id.clone()))
}

async fn is_running(deps: &BackupDeps, id: &AppId) -> Result<bool, DomainError> {
    let project = id.project();
    Ok(deps
        .containers
        .list_containers()
        .await?
        .iter()
        .any(|c| c.project.as_deref() == Some(project.as_str()) && c.state.is_running()))
}

/// Starts an app stopped for its copy; one that does not start stays remembered for the next boot.
pub(super) async fn start_after_copy(deps: &BackupDeps, id: &AppId) {
    if start_again(deps, id).await
        && let Err(e) = deps.runs.forget_stopped(id).await
    {
        tracing::warn!(error = %e, app = %id, "backup: could not record that the app runs again");
    }
}

/// Starts an app stopped for a copy or restore and answers whether it did; a failure is logged,
/// since the copy itself is done.
pub(super) async fn start_again(deps: &BackupDeps, id: &AppId) -> bool {
    if let Err(e) = deps.sources.check_storage(id).await {
        tracing::error!(error = %e, app = %id, "backup: app storage unavailable");
        return false;
    }
    if let Err(e) = deps
        .containers
        .control(&id.project(), ContainerAction::Start)
        .await
    {
        tracing::error!(error = %e, app = %id, "backup: could not start the app again");
        return false;
    }
    true
}
