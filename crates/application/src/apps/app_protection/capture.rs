//! Resolve actual container builds before stopping, then verify the new snapshot.

use std::collections::BTreeMap;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, AppId, AppSettings, ComposeFile, ContainerAction, ContainerState, GpuDevices, ImagePolicy,
    ImageRef, JobLogLevel, UpdatePoint,
};
use lar_domain::backups::{
    BackupPlan, BackupProfile, BackupRepo, Snapshot, SnapshotId, SourcePaths, Subject, restorable_paths,
};

use super::super::{consent, require, update_app::current_file};
use super::resume::ids;
use super::{AppProtection, AppsRuntime, JobHandle, unavailable};

impl AppProtection {
    pub(super) async fn capture(
        &self,
        rt: &AppsRuntime,
        job: &JobHandle,
        plan: &BackupPlan,
    ) -> Result<(), DomainError> {
        job.log(
            JobLogLevel::Info,
            "Creating a recovery point before changing the app",
        );
        let id = job.app();
        let base = current_file(rt, id).await?;
        let mut settings = rt.settings.get(id).await?;
        let containers = project(rt, id).await?;
        let running = running_state(&containers)?.then(|| ids(&containers));
        let pins = builds(rt, &containers, &base, &settings).await?;
        settings.image_policy = ImagePolicy::Pinned(pins.clone());
        let rendered = consent::digest(&base.with_settings(&settings, &GpuDevices::default()))?;
        let subject = Subject::AppUpdate(id.clone());
        let sources = self
            .deps
            .sources
            .paths_for_backup(&subject, BackupProfile::Full, std::slice::from_ref(&plan.folder))
            .await?;
        if !sources
            .paths
            .iter()
            .any(|path| rt.files.compose_path(id).parent() == Some(path))
            || sources.excludes.iter().any(|exclude| {
                sources
                    .paths
                    .iter()
                    .any(|path| path.starts_with(exclude) || exclude.starts_with(path))
            })
        {
            return Err(unavailable().with("check", "coverage"));
        }
        self.deps.sources.verify_app_paths(id, &sources).await?;
        let repo = self.deps.repository(plan.id).await?;
        let snapshot = self.copy(rt, id, running, &repo, &sources).await?;
        let point = UpdatePoint {
            snapshot: snapshot.id,
            created_at: snapshot.time,
            plan: plan.id,
            version: require(rt.repo.as_ref(), id).await?.version,
            base: consent::digest(&base)?,
            rendered,
            images: pins,
            tags: settings.overrides.image_tags,
            skipped: sources.skipped.iter().map(|p| p.display().to_string()).collect(),
        };
        self.points.record(id, &point).await?;
        job.log(JobLogLevel::Info, "Recovery point verified");
        Ok(())
    }

    async fn copy(
        &self,
        rt: &AppsRuntime,
        id: &AppId,
        running: Option<Vec<String>>,
        repo: &BackupRepo,
        paths: &SourcePaths,
    ) -> Result<Snapshot, DomainError> {
        let subject = Subject::AppUpdate(id.clone());
        if let Some(original) = &running {
            self.points.remember_running(id, original).await?;
        }
        let copied = async {
            if running.is_some() {
                rt.engine.control(&id.project(), ContainerAction::Stop).await?;
            }
            if running_state(&project(rt, id).await?)? {
                return Err(unavailable().with("check", "stop_for_copy"));
            }
            self.deps.sources.verify_app_paths(id, paths).await?;
            let stats = self
                .deps
                .engine
                .copy(repo, &subject, &paths.paths, &paths.excludes)
                .await?;
            if running_state(&project(rt, id).await?)? {
                return Err(unavailable().with("check", "stopped_during_copy"));
            }
            Ok(stats.snapshot)
        }
        .await;
        // Include errors stopping just part of the project. Never start a previously stopped app.
        if let Some(original) = &running {
            self.resume(rt, id, original).await?;
        }
        self.verified_snapshot(repo, &subject, &copied?, paths).await
    }

    pub(super) async fn verified_snapshot(
        &self,
        repo: &BackupRepo,
        subject: &Subject,
        id: &SnapshotId,
        paths: &SourcePaths,
    ) -> Result<Snapshot, DomainError> {
        let mut found = self
            .deps
            .engine
            .snapshots(repo)
            .await?
            .into_iter()
            .filter(|s| s.id.as_str().starts_with(id.as_str()));
        let snap = found
            .next()
            .ok_or_else(|| unavailable().with("check", "snapshot_missing"))?;
        if found.next().is_some()
            || &snap.subject != subject
            || snap.id.as_str().len() != 64
            || snap.paths.len() != paths.paths.len()
            || restorable_paths(&snap, &paths.paths) != paths.paths
        {
            return Err(unavailable().with("check", "snapshot_identity"));
        }
        Ok(snap)
    }
}

pub(super) async fn project(rt: &AppsRuntime, id: &AppId) -> Result<Vec<AppContainer>, DomainError> {
    let project = id.project();
    Ok(rt
        .engine
        .list_containers()
        .await?
        .into_iter()
        .filter(|c| c.project.as_deref() == Some(project.as_str()))
        .collect())
}

pub(super) fn running_state(containers: &[AppContainer]) -> Result<bool, DomainError> {
    let state = containers
        .first()
        .ok_or_else(|| unavailable().with("check", "project_missing"))?
        .state;
    if !matches!(state, ContainerState::Running | ContainerState::Exited)
        || containers.iter().any(|c| c.state != state)
    {
        return Err(unavailable().with("check", "project_state"));
    }
    Ok(state.is_running())
}

async fn builds(
    rt: &AppsRuntime,
    containers: &[AppContainer],
    base: &ComposeFile,
    settings: &AppSettings,
) -> Result<BTreeMap<String, ImageRef>, DomainError> {
    let mut pins = BTreeMap::new();
    let tagged = base.with_image_tags(&settings.overrides.image_tags);
    for (service, mut image) in tagged.images() {
        let container = containers
            .iter()
            .find(|c| c.service.as_deref() == Some(&service))
            .ok_or_else(|| unavailable().with("check", "service_missing"))?;
        let digest = rt
            .images
            .container_digest(&container.id, &image.repository)
            .await?
            .ok_or_else(|| unavailable().with("check", "image_unidentified"))?;
        if !digest
            .strip_prefix("sha256:")
            .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            || image.digest.as_ref().is_some_and(|current| current != &digest)
        {
            return Err(unavailable().with("check", "image_digest"));
        }
        image.digest = Some(digest);
        pins.insert(service, image);
    }
    if pins.len() != containers.len() || pins.len() != base.services().count() {
        return Err(unavailable().with("check", "service_count"));
    }
    Ok(pins)
}
