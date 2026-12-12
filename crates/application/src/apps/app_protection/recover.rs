//! A recovery point never supplies commands or destinations. Reconstruct an approved
//! local Compose file and compare it to the recorded hashes before touching live data.

use std::path::PathBuf;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppSettings, ComposeFile, ContainerAction, GpuDevices, GpuMode, ImagePolicy, JobKind, JobPhase,
    UpdatePoint,
};
use lar_domain::backups::{PlanId, SnapshotId, SourcePaths, Subject};

use super::super::{JobTicket, consent, require, settings_check, update_app::current_file};
use super::capture::{project, running_state};
use super::{AppProtection, AppsRuntime, JobHandle, UpdateApp, separate_only};

pub(super) struct Prepared {
    base: ComposeFile,
    settings: AppSettings,
    data: PathBuf,
}

impl UpdateApp {
    /// Only an explicit confirmation of the reviewed snapshot may replace live data.
    pub async fn recover_protection(
        &self,
        id: &AppId,
        plan: PlanId,
        snapshot: SnapshotId,
        confirmed: bool,
    ) -> Result<JobTicket, DomainError> {
        if !confirmed {
            return Err(DomainError::invalid(
                "app_protection_confirm",
                "confirm the reviewed recovery point",
            ));
        }
        let app = require(self.rt.repo.as_ref(), id).await?;
        let job = self
            .rt
            .board
            .start(id, JobKind::Rollback, self.rt.label_of(&app).await?)?;
        let ticket = JobTicket {
            job_id: job.id(),
            app_id: id.clone(),
        };
        self.rt.run(job, move |rt, job| async move {
            let service = rt.protection_service()?;
            let _busy = service.deps.reserve()?;
            let point = service
                .points
                .recent(job.app())
                .await?
                .into_iter()
                .next()
                .filter(|p| p.plan == plan && p.snapshot == snapshot)
                .ok_or_else(separate_only)?;
            service.recover(&rt, &job, &point).await
        });
        Ok(ticket)
    }
}

impl AppProtection {
    pub(super) async fn prepare(
        &self,
        rt: &AppsRuntime,
        id: &AppId,
        point: &UpdatePoint,
        paths: &SourcePaths,
    ) -> Result<Prepared, DomainError> {
        let active = rt.files.active_data(id).await?;
        let (config, data) = match (paths.paths.as_slice(), &active) {
            ([config, data], None) => (config, data),
            // verify_app_paths checks the location record too. Only the
            // verified data directory is ever passed to restore_in_place.
            ([config, data, _], Some(path)) if data == std::path::Path::new(path) => (config, data),
            _ => return Err(separate_only()),
        };
        if !paths.skipped.is_empty()
            || !point.skipped.is_empty()
            || rt.files.compose_path(id).parent() != Some(config)
            || !rt.files.private_data_folder(id, data).await
        {
            return Err(separate_only());
        }
        self.deps.sources.verify_app_paths(id, paths).await?;
        let current = current_file(rt, id).await?;
        let base = if consent::digest(&current)? == point.base {
            current
        } else {
            let prev = rt.files.read_previous(id).await?.ok_or_else(separate_only)?;
            ComposeFile::parse_rollback(&prev)?.0
        };
        if consent::digest(&base)? != point.base || consent::check_change(rt, id, &base).await?.needed {
            return Err(separate_only());
        }
        let mut settings = rt.settings.get(id).await?;
        settings.auto_update = false;
        settings.image_policy = ImagePolicy::Pinned(point.images.clone());
        settings.overrides.image_tags.clone_from(&point.tags);
        settings_check::check_settings(rt, id, &settings, &base)?;
        let mut file = base.with_settings(&settings, &GpuDevices::default());
        if settings.gpu == GpuMode::Auto
            || consent::digest(&file)? != point.rendered
            || consent::permissions(rt, id, &file).is_elevated()
            || file.images().iter().any(|(_, i)| i.digest.is_none())
        {
            return Err(separate_only());
        }
        if let Some(active) = active {
            file.relocate_data(&rt.files.data_dir(id), &active)?;
            let sources = file.bind_sources();
            if !matches!(sources.as_slice(), [s] if std::path::Path::new(s).starts_with(data)) {
                return Err(separate_only());
            }
        } else if file.bind_sources() != [data.display().to_string()] {
            return Err(separate_only());
        }
        self.plan(id, point.plan).await?;
        let repo = self.deps.repository(point.plan).await?;
        self.verified_snapshot(&repo, &Subject::AppUpdate(id.clone()), &point.snapshot, paths)
            .await?;
        Ok(Prepared {
            base,
            settings,
            data: data.clone(),
        })
    }

    async fn recover(
        &self,
        rt: &AppsRuntime,
        job: &JobHandle,
        point: &UpdatePoint,
    ) -> Result<(), DomainError> {
        let id = job.app();
        let subject = Subject::AppUpdate(id.clone());
        let paths = self.deps.sources.paths(&subject).await?;
        let next = self.prepare(rt, id, point, &paths).await?;
        let render = next.base.with_settings(&next.settings, &GpuDevices::default());
        settings_check::ensure_free_ports(rt, id, &next.base, &next.settings).await?;
        rt.pull_missing(job, &render).await?;
        let plan = self.plan(id, point.plan).await?;
        let current = current_file(rt, id).await?;
        let settings = rt.settings.get(id).await?;
        let previous = current.rollback_yaml(&settings.overrides.image_tags)?;
        let mut record = require(rt.repo.as_ref(), id).await?;
        let repo = self.deps.repository(point.plan).await?;
        // A second recovery point protects the state created by the newer version.
        self.capture(rt, job, &plan).await?;
        // A stale copy marker must never restart the newer binary after a swap.
        self.points.remember_running(id, &[]).await?;
        let running = running_state(&project(rt, id).await?)?;
        job.phase(
            JobPhase::RollingBack,
            "restoring the reviewed app data and images",
        );
        let restored = async {
            if running {
                rt.engine.control(&id.project(), ContainerAction::Stop).await?;
            }
            if running_state(&project(rt, id).await?)?
                || self.deps.sources.paths(&subject).await? != paths
                || !rt.files.private_data_folder(id, &next.data).await
            {
                return Err(separate_only());
            }
            self.deps.sources.verify_app_paths(id, &paths).await?;
            let stamp = rt.secrets.new_secret()?;
            self.deps
                .engine
                .restore_in_place(&repo, &point.snapshot, &[next.data], &stamp)
                .await
        }
        .await;
        if let Err(err) = restored {
            if running {
                rt.files.active_data(id).await?;
                rt.engine.control(&id.project(), ContainerAction::Start).await?;
            }
            return Err(err);
        }
        // Do not start a newer binary against a recovered database if reconfiguration fails.
        rt.files.write_previous(id, &previous).await?;
        rt.settings.save(id, &next.settings).await?;
        consent::keep_base(rt, id, &next.base).await?;
        rt.launch(job, &next.base, &next.settings).await?;
        record.version.clone_from(&point.version);
        rt.repo.save(&record).await
    }
}
