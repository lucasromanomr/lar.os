use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use async_trait::async_trait;
use lar_domain::apps::*;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;

use super::*;
use crate::apps::UpdateAppSettings;
use crate::apps::fakes::{World, container, installed_store_app, store_app};
use crate::backups::fakes::{FakeEngine, world};

const V1: &str = "services:\n  web: {image: 'nginx:1', volumes: ['/files/AppData/web:/data']}\n";
const V2: &str = "services:\n  web: {image: 'nginx:2', volumes: ['/files/AppData/web:/data']}\n";

#[derive(Default)]
struct History {
    pending: Mutex<BTreeMap<AppId, Vec<String>>>,
    policy: Mutex<UpdateProtection>,
    points: Mutex<Vec<UpdatePoint>>,
}

#[async_trait]
impl UpdatePointStore for History {
    async fn remember_running(&self, app: &AppId, containers: &[String]) -> Result<(), DomainError> {
        let mut pending = self.pending.lock().unwrap();
        if containers.is_empty() {
            pending.remove(app);
        } else {
            pending.insert(app.clone(), containers.to_vec());
        }
        Ok(())
    }
    async fn stopped_for_copy(&self) -> Result<BTreeMap<AppId, Vec<String>>, DomainError> {
        Ok(self.pending.lock().unwrap().clone())
    }
    async fn policy(&self, _: &AppId) -> Result<UpdateProtection, DomainError> {
        Ok(*self.policy.lock().unwrap())
    }
    async fn configure(&self, _: &AppId, plan: Option<PlanId>) -> Result<(), DomainError> {
        *self.policy.lock().unwrap() = plan.map_or(UpdateProtection::Off, UpdateProtection::Required);
        Ok(())
    }
    async fn recent(&self, _: &AppId) -> Result<Vec<UpdatePoint>, DomainError> {
        Ok(self.points.lock().unwrap().clone())
    }
    async fn record(&self, _: &AppId, point: &UpdatePoint) -> Result<(), DomainError> {
        self.points.lock().unwrap().insert(0, point.clone());
        Ok(())
    }
}

struct Docker(Mutex<ContainerState>, Mutex<Vec<ContainerAction>>);

#[async_trait]
impl ContainerEngine for Docker {
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        Ok(vec![container("web", Some("lar-web"), *self.0.lock().unwrap())])
    }
    async fn control(&self, project: &ComposeProject, action: ContainerAction) -> Result<(), DomainError> {
        assert_eq!(project.to_string(), "lar-web");
        *self.0.lock().unwrap() = match action {
            ContainerAction::Stop => ContainerState::Exited,
            ContainerAction::Start => ContainerState::Running,
            _ => unreachable!(),
        };
        self.1.lock().unwrap().push(action);
        Ok(())
    }
    async fn logs(&self, _: &ComposeProject, _: LogQuery) -> Result<LogLines, DomainError> {
        unreachable!()
    }
    async fn stats(&self, _: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError> {
        unreachable!()
    }
}

struct Sources;
#[async_trait]
impl BackupSources for Sources {
    async fn verify_app_paths(&self, _: &AppId, _: &SourcePaths) -> Result<(), DomainError> {
        Ok(())
    }

    async fn paths(&self, _: &Subject) -> Result<SourcePaths, DomainError> {
        Ok(SourcePaths {
            paths: vec!["/apps/web".into(), "/files/AppData/web".into()],
            ..Default::default()
        })
    }
}

struct Setup {
    update: UpdateApp,
    id: AppId,
    docker: Arc<Docker>,
    apps: World,
    backups: crate::backups::fakes::World,
}

async fn setup(state: ContainerState, fail: bool) -> Setup {
    let id = AppId::parse("web").unwrap();
    let apps = World::new(vec![store_app("web", V2)]);
    apps.install(installed_store_app("web"), V1);
    let mut rt = apps.runtime();
    let docker = Arc::new(Docker(Mutex::new(state), Mutex::default()));
    rt.engine = docker.clone();
    let subject = Subject::AppUpdate(id.clone());
    let mut backups = world(FakeEngine {
        fail_tag: fail.then(|| subject.tag()),
        snapshots: Mutex::new(vec![Snapshot {
            id: SnapshotId::parse(&"0123456789abcdef".repeat(4)).unwrap(),
            subject,
            time: UNIX_EPOCH,
            paths: vec!["/apps/web".into(), "/files/AppData/web".into()],
            size_bytes: None,
        }]),
        ..Default::default()
    });
    backups.deps.sources = Arc::new(Sources);
    let plan = NewPlan {
        settings: PlanSettings {
            profile: BackupProfile::Full,
            name: "Daily".into(),
            system: true,
            apps: AppSelection::All,
            folders: vec![],
            retention: Retention::default(),
            stop_apps: false,
            schedule: BackupSchedule::default(),
            restore_test: true,
        },
        folder: RelativePath::parse("Backups").unwrap(),
        password: BackupPassword::parse("a long secret phrase").unwrap(),
    };
    backups.plans.insert(&plan, UNIX_EPOCH).await.unwrap();
    rt.protection
        .get_or_init(|| AppProtection::new(backups.deps.clone(), Arc::new(History::default())));
    let update = UpdateApp::new(rt);
    update.configure_protection(&id, Some(PlanId(1))).await.unwrap();
    Setup {
        update,
        id,
        docker,
        apps,
        backups,
    }
}

#[tokio::test]
async fn failed_copy_restarts_only_running_apps_and_never_saves_tags_or_pulls() {
    for state in [ContainerState::Running, ContainerState::Exited] {
        let s = setup(state, true).await;
        let mut settings = AppSettings::default();
        settings.overrides.image_tags.push(ImageTagOverride {
            service: "web".into(),
            tag: "next".into(),
        });
        UpdateAppSettings::new(s.update.rt.clone())
            .execute(&s.id, settings)
            .await
            .unwrap();
        s.apps.settle().await;
        assert_eq!(s.apps.last_job().error_code, Some("app_protection_unavailable"));
        assert!(s.apps.calls().is_empty());
        assert_eq!(s.apps.compose_of("web").as_deref(), Some(V1));
        assert_eq!(*s.docker.0.lock().unwrap(), state);
        assert_eq!(
            s.docker.1.lock().unwrap().len(),
            if state.is_running() { 2 } else { 0 }
        );
        assert!(s.update.protection(&s.id).await.unwrap().points.is_empty());
        assert_eq!(s.backups.engine.calls().len(), 1);
    }
}

#[tokio::test]
async fn invalid_snapshot_blocks_an_update_and_settings_only_plans_are_ineligible() {
    let s = setup(ContainerState::Running, false).await;
    s.backups.engine.snapshots.lock().unwrap()[0].paths.pop();
    s.update.execute(&s.id, None).await.unwrap();
    s.apps.settle().await;
    assert!(s.apps.calls().is_empty());
    assert!(s.update.protection(&s.id).await.unwrap().points.is_empty());
    assert_eq!(s.apps.last_job().error_code, Some("app_protection_unavailable"));
    assert_eq!(
        s.apps.last_job().error_params,
        [("check", "snapshot_identity".to_owned())]
    );
    s.backups.plans.0.lock().unwrap()[0].settings.profile = BackupProfile::AppSettings;
    assert!(
        s.update
            .configure_protection(&s.id, Some(PlanId(1)))
            .await
            .is_err()
    );
    s.update.execute(&s.id, None).await.unwrap();
    s.apps.settle().await;
    assert_eq!(s.apps.last_job().error_code, Some("app_protection_plan"));
    assert!(s.apps.calls().is_empty());
}

#[tokio::test]
async fn verified_point_tracks_the_old_build_and_recovers_only_after_review() {
    let s = setup(ContainerState::Running, false).await;
    s.update.execute(&s.id, None).await.unwrap();
    assert!(s.update.configure_protection(&s.id, None).await.is_err());
    s.apps.settle().await;
    assert_eq!(s.apps.last_job().phase, JobPhase::Done, "{:?}", s.apps.last_log());
    let view = s.update.protection(&s.id).await.unwrap();
    assert!(view.can_restore_latest);
    let point = &view.points[0];
    assert_eq!(point.version.as_deref(), Some("1"));
    assert_eq!(
        point.images["web"].digest,
        Some(format!("sha256:{}", "a".repeat(64)))
    );
    assert!(
        s.update
            .recover_protection(&s.id, point.plan, point.snapshot.clone(), false)
            .await
            .is_err()
    );
    assert_eq!(s.backups.engine.calls().len(), 1);
    s.update
        .recover_protection(&s.id, point.plan, point.snapshot.clone(), true)
        .await
        .unwrap();
    s.apps.settle().await;
    assert_eq!(s.apps.last_job().phase, JobPhase::Done, "{:?}", s.apps.last_log());
    assert!(s.apps.compose_of("web").unwrap().contains("@sha256:"));
    assert_eq!(s.apps.saved("web").unwrap().version.as_deref(), Some("1"));
    assert!(s.backups.engine.calls()[1].starts_with("copy "));
    assert!(s.backups.engine.calls()[2].starts_with("in place "));
}

#[tokio::test]
async fn interrupted_copy_resumes_only_the_original_containers() {
    let s = setup(ContainerState::Exited, false).await;
    let rt = &s.update.rt;
    let service = rt.protection_service().unwrap();
    for previous in ["different", "id-web"] {
        service
            .points
            .remember_running(&s.id, &[previous.into()])
            .await
            .unwrap();
        service.resume_interrupted(rt).await;
        assert!(service.points.stopped_for_copy().await.unwrap().is_empty());
        assert_eq!(s.docker.0.lock().unwrap().is_running(), previous == "id-web");
    }
    assert_eq!(*s.docker.1.lock().unwrap(), [ContainerAction::Start]);
}
