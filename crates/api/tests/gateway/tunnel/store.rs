//! Local stores for the tunnel gateway tests.

use super::*;
use lar_domain::apps::{AppId, AppRepository, InstalledApp};
use lar_domain::cloudflare::{
    AppAddressSettings, AppAddressStore, NewPublication, Publication, PublicationStore,
};
use lar_domain::gateway::GateSessionBinding;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Default)]
pub(super) struct TestClock(pub AtomicU64);

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::Relaxed) + 1000)
    }
}

type Parents = HashMap<SessionDigest, (User, SystemTime)>;
type Gates = HashMap<SessionDigest, (Hostname, SessionDigest, Option<String>)>;

#[derive(Default)]
pub(super) struct Sessions(Mutex<(Parents, Gates)>);

impl Sessions {
    pub(super) fn add_parent(&self, token: &SessionToken, role: Role, expires: SystemTime) {
        let user = User {
            id: 1,
            username: Username::parse("tester").unwrap(),
            role,
        };
        self.0
            .lock()
            .unwrap()
            .0
            .insert(SessionDigest::of(token), (user, expires));
    }
}

#[async_trait]
impl SessionStore for Sessions {
    async fn create(
        &self,
        token: &SessionToken,
        _: i64,
        _: SystemTime,
        expires_at: SystemTime,
    ) -> Result<(), DomainError> {
        self.add_parent(token, Role::Admin, expires_at);
        Ok(())
    }

    async fn find_user(&self, token: &SessionToken, now: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .0
            .get(&SessionDigest::of(token))
            .filter(|(_, expires)| *expires > now)
            .map(|(user, _)| user.clone()))
    }

    async fn delete(&self, token: &SessionToken) -> Result<(), DomainError> {
        let mut data = self.0.lock().unwrap();
        let parent = SessionDigest::of(token);
        data.0.remove(&parent);
        data.1.retain(|_, (_, linked, _)| *linked != parent);
        Ok(())
    }
}

#[async_trait]
impl GateSessionStore for Sessions {
    async fn create(
        &self,
        token: &SessionDigest,
        host: &Hostname,
        parent: &SessionDigest,
        binding: GateSessionBinding<'_>,
        now: SystemTime,
    ) -> Result<bool, DomainError> {
        let mut data = self.0.lock().unwrap();
        let active = data.0.get(parent).is_some_and(|(_, expires)| *expires > now);
        if active {
            data.1
                .insert(*token, (host.clone(), *parent, binding.app_id.map(str::to_owned)));
        }
        Ok(active)
    }

    async fn find_user(
        &self,
        token: &SessionDigest,
        host: &Hostname,
        app_id: Option<&str>,
        now: SystemTime,
    ) -> Result<Option<User>, DomainError> {
        let data = self.0.lock().unwrap();
        Ok(data
            .1
            .get(token)
            .filter(|(name, _, app)| name == host && app.as_deref() == app_id)
            .and_then(|(_, parent, _)| data.0.get(parent))
            .filter(|(_, expires)| *expires > now)
            .map(|(user, _)| user.clone()))
    }

    async fn delete(&self, token: &SessionDigest, host: &Hostname) -> Result<(), DomainError> {
        let mut data = self.0.lock().unwrap();
        if let Some((name, parent, _)) = data.1.get(token).cloned()
            && &name == host
        {
            data.1
                .retain(|_, (name, linked, _)| name != host || *linked != parent);
        }
        Ok(())
    }
}

pub(super) struct Settings {
    pub settings: AppAddressSettings,
    pub off: AtomicBool,
    pub fail: AtomicBool,
}

#[async_trait]
impl AppAddressStore for Settings {
    async fn load(&self) -> Result<Option<AppAddressSettings>, DomainError> {
        if self.fail.load(Ordering::Relaxed) {
            return Err(DomainError::external("database", "read failed"));
        }
        Ok((!self.off.load(Ordering::Relaxed)).then(|| self.settings.clone()))
    }

    async fn save(&self, _: &AppAddressSettings) -> Result<(), DomainError> {
        unimplemented!()
    }

    async fn activate(&self, settings: &AppAddressSettings) -> Result<(), DomainError> {
        self.save(settings).await
    }

    async fn set_auto_new_apps(&self, _: bool) -> Result<(), DomainError> {
        unimplemented!()
    }

    async fn clear(&self) -> Result<(), DomainError> {
        self.off.store(true, Ordering::Relaxed);
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Publications(pub Mutex<Vec<Publication>>);

#[async_trait]
impl PublicationStore for Publications {
    async fn list(&self) -> Result<Vec<Publication>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn insert(&self, _: NewPublication) -> Result<Publication, DomainError> {
        unimplemented!()
    }

    async fn delete(&self, _: i64) -> Result<(), DomainError> {
        unimplemented!()
    }
}

#[derive(Default)]
pub(super) struct Apps(pub Mutex<Vec<InstalledApp>>);

#[async_trait]
impl AppRepository for Apps {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(self.0.lock().unwrap().iter().find(|app| &app.id == id).cloned())
    }

    async fn save(&self, app: &InstalledApp) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(app.clone());
        Ok(())
    }

    async fn delete(&self, id: &AppId) -> Result<bool, DomainError> {
        let mut apps = self.0.lock().unwrap();
        let before = apps.len();
        apps.retain(|app| &app.id != id);
        Ok(apps.len() != before)
    }
}
