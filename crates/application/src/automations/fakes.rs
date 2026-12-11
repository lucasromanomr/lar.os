//! In-memory ports for the automation use case tests.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppStatus, ContainerAction};
use lar_domain::auth::Clock;
use lar_domain::automations::{
    AppControl, Automation, AutomationPatch, AutomationStore, NewAutomation, Outcome,
};
use lar_domain::notifications::{NewNotification, Notifier};
use lar_domain::power::LocalOffset;
use lar_domain::system::{CpuUsage, MemoryUsage, MetricsProbe, SystemMetrics};
use time::UtcOffset;

use super::{AddAutomation, CheckAutomations, Runner};

#[derive(Default)]
pub struct Store(Mutex<Vec<Automation>>);

fn missing(id: i64) -> DomainError {
    DomainError::NotFound(format!("automation {id}"))
}

#[async_trait]
impl AutomationStore for Store {
    async fn list(&self) -> Result<Vec<Automation>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn get(&self, id: i64) -> Result<Automation, DomainError> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or_else(|| missing(id))
    }
    async fn add(&self, new: &NewAutomation) -> Result<Automation, DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = Automation {
            id: i64::try_from(all.len()).unwrap() + 1,
            name: new.name.clone(),
            trigger: new.trigger.clone(),
            action: new.action.clone(),
            enabled: true,
            last: None,
        };
        all.push(a.clone());
        Ok(a)
    }
    async fn update(&self, id: i64, patch: &AutomationPatch) -> Result<Automation, DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = all.iter_mut().find(|a| a.id == id).ok_or_else(|| missing(id))?;
        if let Some(n) = &patch.name {
            a.name = n.clone();
        }
        if let Some(e) = patch.enabled {
            a.enabled = e;
        }
        Ok(a.clone())
    }
    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|a| a.id != id);
        if all.len() == before {
            Err(missing(id))
        } else {
            Ok(())
        }
    }
    async fn record(&self, id: i64, outcome: &Outcome) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        all.iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| missing(id))?
            .last = Some(outcome.clone());
        Ok(())
    }
}

#[derive(Default)]
pub struct Apps {
    pub controlled: Mutex<Vec<(AppId, ContainerAction)>>,
    pub fail: AtomicBool,
}

#[async_trait]
impl AppControl for Apps {
    async fn statuses(&self) -> Result<Vec<(AppId, AppStatus)>, DomainError> {
        Ok(vec![(AppId::parse("immich").unwrap(), AppStatus::Running)])
    }
    async fn control(&self, app: &AppId, action: ContainerAction) -> Result<(), DomainError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(DomainError::Unavailable("docker".into()));
        }
        self.controlled.lock().unwrap().push((app.clone(), action));
        Ok(())
    }
}

#[derive(Default)]
pub struct Inbox(pub Mutex<Vec<NewNotification>>);

#[async_trait]
impl Notifier for Inbox {
    async fn notify(&self, n: NewNotification) {
        self.0.lock().unwrap().push(n);
    }
}

#[derive(Default)]
pub struct Machine(pub Mutex<f32>);

#[async_trait]
impl MetricsProbe for Machine {
    async fn metrics(&self) -> Result<SystemMetrics, DomainError> {
        Ok(SystemMetrics {
            cpu: CpuUsage {
                total_percent: *self.0.lock().unwrap(),
                per_core_percent: vec![],
            },
            memory: MemoryUsage {
                total_bytes: 8,
                used_bytes: 2,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
            },
            disks: vec![],
            network: vec![],
            temperature_celsius: None,
        })
    }
}

/// 03:00 UTC on a fixed day, moved forward by `advance`.
#[derive(Default)]
pub struct Ticking(pub AtomicI64);

impl Clock for Ticking {
    fn now(&self) -> SystemTime {
        let extra = u64::try_from(self.0.load(Ordering::SeqCst)).unwrap();
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_958_000 + extra)
    }
}

pub struct Brasilia;

#[async_trait]
impl LocalOffset for Brasilia {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        Ok(UtcOffset::from_hms(-3, 0, 0).unwrap())
    }
}

/// Every fake, wired together.
pub struct World {
    pub store: Arc<Store>,
    pub apps: Arc<Apps>,
    pub inbox: Arc<Inbox>,
    pub machine: Arc<Machine>,
    pub clock: Arc<Ticking>,
}

impl World {
    pub fn new() -> Self {
        Self {
            store: Arc::default(),
            apps: Arc::default(),
            inbox: Arc::default(),
            machine: Arc::default(),
            clock: Arc::default(),
        }
    }

    pub fn runner(&self) -> Runner {
        Runner::new(
            self.store.clone(),
            self.apps.clone(),
            self.inbox.clone(),
            self.clock.clone(),
        )
    }

    pub fn check(&self) -> CheckAutomations {
        CheckAutomations::new(
            self.store.clone(),
            self.runner(),
            self.apps.clone(),
            self.machine.clone(),
            Arc::new(Brasilia),
            self.clock.clone(),
        )
    }

    pub fn adder(&self) -> AddAutomation {
        AddAutomation::new(self.store.clone(), self.apps.clone())
    }

    pub async fn add(&self, new: NewAutomation) -> Automation {
        self.adder().execute(new).await.unwrap()
    }

    pub fn cpu(&self, v: f32) {
        *self.machine.0.lock().unwrap() = v;
    }

    pub fn advance(&self, seconds: i64) {
        self.clock.0.fetch_add(seconds, Ordering::SeqCst);
    }

    pub fn fail_control(&self) {
        self.apps.fail.store(true, Ordering::SeqCst);
    }

    pub fn sent(&self) -> Vec<NewNotification> {
        self.inbox.0.lock().unwrap().clone()
    }

    pub fn controlled(&self) -> Vec<(AppId, ContainerAction)> {
        self.apps.controlled.lock().unwrap().clone()
    }

    pub fn store_last(&self, id: i64) -> Option<Outcome> {
        self.store
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|a| a.id == id)?
            .last
            .clone()
    }
}
