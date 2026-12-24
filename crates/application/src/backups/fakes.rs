//! Ports in memory for the backups use case tests.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, BackgroundTask, ContainerState, TaskRunner};
use lar_domain::auth::Clock;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;
use lar_domain::notifications::{NewNotification, Notifier};
use lar_domain::power::LocalOffset;
use time::UtcOffset;

use super::{Activity, BackupDeps};
use crate::apps::fakes::{Engine, Repo, app, container};

pub const NOW: Duration = Duration::from_secs(1_765_400_000);

pub struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + NOW
    }
}

/// Keeps spawned tasks until the test runs them.
#[derive(Default)]
pub struct Tasks(Mutex<Vec<BackgroundTask>>);

impl Tasks {
    pub async fn run_all(&self) {
        let tasks: Vec<_> = self.0.lock().unwrap().drain(..).collect();
        for task in tasks {
            task.await;
        }
    }
}

impl TaskRunner for Tasks {
    fn spawn(&self, task: BackgroundTask) {
        self.0.lock().unwrap().push(task);
    }
}

#[derive(Default)]
pub struct Plans(pub Mutex<Vec<BackupPlan>>);

#[async_trait]
impl PlanStore for Plans {
    async fn list(&self) -> Result<Vec<BackupPlan>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn get(&self, id: PlanId) -> Result<Option<BackupPlan>, DomainError> {
        Ok(self.0.lock().unwrap().iter().find(|p| p.id == id).cloned())
    }
    async fn insert(&self, plan: &NewPlan, at: SystemTime) -> Result<BackupPlan, DomainError> {
        let mut plans = self.0.lock().unwrap();
        let saved = BackupPlan {
            id: PlanId(plans.len() as i64 + 1),
            settings: plan.settings.clone(),
            folder: plan.folder.clone(),
            password: plan.password.clone(),
            created_at: at,
            schedule_since: at,
            last_test: None,
        };
        plans.push(saved.clone());
        Ok(saved)
    }
    async fn update(
        &self,
        id: PlanId,
        settings: &PlanSettings,
        since: SystemTime,
    ) -> Result<(), DomainError> {
        let mut plans = self.0.lock().unwrap();
        let plan = plans
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(DomainError::NotFound("plan".into()))?;
        plan.settings = settings.clone();
        plan.schedule_since = since;
        Ok(())
    }
    async fn record_test(&self, id: PlanId, test: &RestoreTest) -> Result<(), DomainError> {
        let mut plans = self.0.lock().unwrap();
        if let Some(plan) = plans.iter_mut().find(|p| p.id == id) {
            plan.last_test = Some(test.clone());
        }
        Ok(())
    }
    async fn delete(&self, id: PlanId) -> Result<bool, DomainError> {
        let mut plans = self.0.lock().unwrap();
        let before = plans.len();
        plans.retain(|p| p.id != id);
        Ok(plans.len() < before)
    }
}

#[derive(Default)]
pub struct Runs(pub Mutex<Vec<BackupRun>>, pub Mutex<Vec<AppId>>);

#[async_trait]
impl RunStore for Runs {
    async fn start(&self, plan: PlanId, at: SystemTime) -> Result<BackupRun, DomainError> {
        let mut runs = self.0.lock().unwrap();
        let run = BackupRun {
            id: RunId(runs.len() as i64 + 1),
            plan,
            started_at: at,
            finished_at: None,
            state: RunState::Running,
            items: vec![],
        };
        runs.push(run.clone());
        Ok(run)
    }
    async fn save(&self, run: &BackupRun) -> Result<(), DomainError> {
        let mut runs = self.0.lock().unwrap();
        if let Some(r) = runs.iter_mut().find(|r| r.id == run.id) {
            *r = run.clone();
        }
        Ok(())
    }
    async fn list(&self, plan: PlanId, limit: u32) -> Result<Vec<BackupRun>, DomainError> {
        let runs = self.0.lock().unwrap();
        Ok(runs
            .iter()
            .rev()
            .filter(|r| r.plan == plan)
            .take(limit as usize)
            .cloned()
            .collect())
    }
    async fn interrupt_unfinished(&self, _: SystemTime) -> Result<(), DomainError> {
        Ok(())
    }
    async fn remember_stopped(&self, app: &AppId) -> Result<(), DomainError> {
        self.1.lock().unwrap().push(app.clone());
        Ok(())
    }
    async fn forget_stopped(&self, app: &AppId) -> Result<(), DomainError> {
        self.1.lock().unwrap().retain(|a| a != app);
        Ok(())
    }
    async fn stopped_apps(&self) -> Result<Vec<AppId>, DomainError> {
        Ok(self.1.lock().unwrap().clone())
    }
}

/// Records every call as text; `fail_tag` makes copies of that item fail.
#[derive(Default)]
pub struct FakeEngine {
    pub calls: Mutex<Vec<String>>,
    pub snapshots: Mutex<Vec<Snapshot>>,
    pub fail_tag: Option<String>,
    pub opening: Option<RepoOpening>,
    /// `check` answers this code as a broken rule.
    pub check_fails: Option<&'static str>,
    pub trial_failure: Option<TrialFailure>,
}

impl FakeEngine {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

#[async_trait]
impl BackupEngine for FakeEngine {
    async fn available(&self) -> bool {
        true
    }
    async fn open_or_init(&self, repo: &BackupRepo) -> Result<RepoOpening, DomainError> {
        self.log(format!("open {}", repo.folder));
        Ok(self.opening.unwrap_or(RepoOpening::Created))
    }
    async fn copy(
        &self,
        _: &BackupRepo,
        subject: &Subject,
        paths: &[PathBuf],
        _: &[PathBuf],
    ) -> Result<CopyStats, DomainError> {
        self.log(format!("copy {} {paths:?}", subject.tag()));
        if self.fail_tag.as_deref() == Some(subject.tag().as_str()) {
            return Err(DomainError::external("restic", "disk full"));
        }
        Ok(CopyStats {
            snapshot: SnapshotId::parse("0123456789abcdef").unwrap(),
            added_bytes: 10,
        })
    }
    async fn snapshots(&self, _: &BackupRepo) -> Result<Vec<Snapshot>, DomainError> {
        Ok(self.snapshots.lock().unwrap().clone())
    }
    async fn thin(&self, _: &BackupRepo, r: &Retention) -> Result<(), DomainError> {
        self.log(format!("thin {}", r.daily));
        Ok(())
    }
    async fn restore_to(
        &self,
        _: &BackupRepo,
        s: &SnapshotId,
        target: &RelativePath,
    ) -> Result<(), DomainError> {
        self.log(format!("restore {s} to {target}"));
        Ok(())
    }
    async fn restore_in_place(
        &self,
        _: &BackupRepo,
        s: &SnapshotId,
        paths: &[PathBuf],
        stamp: &str,
    ) -> Result<(), DomainError> {
        self.log(format!("in place {s} {paths:?} {stamp}"));
        Ok(())
    }
    async fn check(&self, _: &BackupRepo, percent: u8) -> Result<(), DomainError> {
        self.log(format!("check {percent}%"));
        match self.check_fails {
            Some(code) => Err(DomainError::conflict(code, "damaged")),
            None => Ok(()),
        }
    }
    async fn test_memos(&self, _: &BackupRepo, copy: &MemosCopy<'_>) -> Result<(), TrialFailure> {
        self.log(format!("test_memos {}", copy.snapshot()));
        self.trial_failure.map_or(Ok(()), Err)
    }
    async fn test_restore(&self, _: &BackupRepo, s: &SnapshotId) -> Result<(), DomainError> {
        self.log(format!("test restore {s}"));
        Ok(())
    }
    async fn prepare_settings_recovery(
        &self,
        _: &BackupRepo,
        snapshot: &Snapshot,
    ) -> Result<PathBuf, DomainError> {
        self.log(format!("prepare settings {}", snapshot.id));
        Ok("/var/lib/lar/cache/recovery/.test/settings.db".into())
    }
}

/// Keeps every notification.
#[derive(Default)]
pub struct Notices(pub Mutex<Vec<NewNotification>>);

#[async_trait]
impl Notifier for Notices {
    async fn notify(&self, n: NewNotification) {
        self.0.lock().unwrap().push(n);
    }
}

/// The server runs at UTC−3.
pub struct Brt;

#[async_trait]
impl LocalOffset for Brt {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        Ok(UtcOffset::from_hms(-3, 0, 0).unwrap())
    }
}

/// Every app uses `/DATA/AppData/<id>`; the settings, `/data`.
pub struct Sources;

#[async_trait]
impl BackupSources for Sources {
    async fn paths(&self, subject: &Subject) -> Result<SourcePaths, DomainError> {
        let paths = match subject {
            Subject::AppList => vec![],
            Subject::System => vec![PathBuf::from("/data")],
            Subject::Files => vec![PathBuf::from("/DATA")],
            Subject::AppSettings(id) => vec![PathBuf::from(format!("/data/apps/{id}/docker-compose.yml"))],
            Subject::App(id) | Subject::AppUpdate(id) => vec![PathBuf::from(format!("/DATA/AppData/{id}"))],
            Subject::Folder(p) => vec![PathBuf::from(format!("/DATA/{p}"))],
        };
        Ok(SourcePaths {
            paths,
            excludes: vec![],
            skipped: vec![],
        })
    }
}

/// The ports, with handles the tests inspect.
pub struct World {
    pub deps: BackupDeps,
    pub engine: Arc<FakeEngine>,
    pub containers: Arc<Engine>,
    pub tasks: Arc<Tasks>,
    pub runs: Arc<Runs>,
    pub notices: Arc<Notices>,
    pub plans: Arc<Plans>,
}

/// Apps `a` (running) and `b` (stopped).
pub fn world(engine: FakeEngine) -> World {
    let engine = Arc::new(engine);
    let containers = Arc::new(Engine {
        containers: Some(vec![
            container("a-web", Some("lar-a"), ContainerState::Running),
            container("b-web", Some("lar-b"), ContainerState::Exited),
        ]),
        ..Default::default()
    });
    let tasks = Arc::new(Tasks::default());
    let runs = Arc::new(Runs::default());
    let notices = Arc::new(Notices::default());
    let plans = Arc::new(Plans::default());
    let deps = BackupDeps {
        replica: None,
        plans: plans.clone(),
        runs: runs.clone(),
        engine: engine.clone(),
        sources: Arc::new(Sources),
        apps: Arc::new(Repo(vec![app("a"), app("b")])),
        containers: containers.clone(),
        tasks: tasks.clone(),
        clock: Arc::new(FixedClock),
        activity: Arc::new(Activity::default()),
        notifier: notices.clone(),
        offset: Arc::new(Brt),
    };
    World {
        deps,
        engine,
        containers,
        tasks,
        runs,
        notices,
        plans,
    }
}
