//! The job routes over the pretend machine, as every app job test mounts them.

use std::sync::Arc;

use lar_api::apps::{self, AppJobsState};
use lar_application::apps::{
    CheckAppCompose, CheckUpdates, ConvertCustomApp, EditAppCompose, FollowJobLog, GetAppCompose,
    GetAppSettings, GetAppVersions, GetGpu, GetJobLog, InstallCustomApp, InstallStoreApp, ListApps, ListJobs,
    ListPresence, PlanInstall, RemoveApp, RepairAppPermissions, ResetAppCompose, RollbackApp, UpdateApp,
    UpdateAppSettings, WatchAppEvents,
};

use super::app_jobs_world::World;

/// `/api/v1/apps` with every job route.
pub fn app(world: &Arc<World>) -> axum::Router {
    let rt = world.runtime();
    let updates = Arc::new(CheckUpdates::new(rt.clone()));
    let state = AppJobsState {
        plan: PlanInstall::new(rt.clone()),
        install: InstallStoreApp::new(rt.clone()),
        custom: InstallCustomApp::new(rt.clone()),
        convert: ConvertCustomApp::new(rt.clone(), world.clone()),
        update: UpdateApp::new(rt.clone()),
        rollback: RollbackApp::new(rt.clone()),
        remove: RemoveApp::new(rt.clone()),
        move_data: lar_application::apps::MoveAppData::new(rt.clone(), Arc::default()),
        repair_permissions: RepairAppPermissions::new(rt.clone()),
        settings: GetAppSettings::new(rt.clone()),
        update_settings: UpdateAppSettings::new(rt.clone()),
        compose: GetAppCompose::new(rt.clone()),
        check_compose: CheckAppCompose::new(rt.clone()),
        edit_compose: EditAppCompose::new(rt.clone()),
        reset_compose: ResetAppCompose::new(rt.clone()),
        gpu: GetGpu::new(world.clone()),
        jobs: ListJobs::new(rt.board.clone()),
        job_log: GetJobLog::new(rt.board.clone()),
        follow_log: FollowJobLog::new(rt.board.clone()),
        presence: ListPresence::new(
            ListApps::new(
                rt.repo.clone(),
                rt.engine.clone(),
                rt.settings.clone(),
                rt.board.clone(),
            ),
            rt.board.clone(),
        ),
        versions: GetAppVersions::new(rt.clone(), updates.clone()),
        updates,
        events: WatchAppEvents::new(world.clone(), world.clone()),
    };
    axum::Router::new().nest("/api/v1/apps", apps::job_routes(state))
}
