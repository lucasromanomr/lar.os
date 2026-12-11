//! In-memory ports shared by the migration use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppRepository, CustomApp, InstalledApp};
use lar_domain::auth::{Credentials, User, UserRepository, Username};
use lar_domain::migration::{
    AppInstaller, LegacyStacks, MigrationSource, RunningImage, Snapshot, SourceAccount, SourceKind,
};

pub struct FixedSource(pub Snapshot);

#[async_trait]
impl MigrationSource for FixedSource {
    fn kind(&self) -> SourceKind {
        SourceKind::Homeio
    }
    async fn read(&self) -> Result<Snapshot, DomainError> {
        Ok(self.0.clone())
    }
}

pub fn snapshot_with(username: &str) -> Snapshot {
    Snapshot {
        accounts: vec![SourceAccount {
            username: username.into(),
            password_hash: Some("$scrypt$ln=14,r=8,p=1$c2FsdA$aGFzaA".into()),
            two_factor: false,
        }],
        ..Snapshot::default()
    }
}

#[derive(Debug, Default)]
pub struct MemoryUsers(pub Mutex<Vec<Credentials>>);

#[async_trait]
impl UserRepository for MemoryUsers {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(!self.0.lock().unwrap().is_empty())
    }
    async fn create_first(&self, username: &Username, password_hash: &str) -> Result<User, DomainError> {
        let mut users = self.0.lock().unwrap();
        if !users.is_empty() {
            return Err(DomainError::Conflict("an account already exists".into()));
        }
        let user = User {
            id: 1,
            username: username.clone(),
            role: lar_domain::auth::Role::Admin,
        };
        users.push(Credentials {
            user: user.clone(),
            password_hash: password_hash.into(),
        });
        Ok(user)
    }
    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|c| &c.user.username == username)
            .cloned())
    }
}

/// Stands in for the old system's Docker projects and LarOS's installer, logging each call.
#[derive(Default)]
pub struct Recorder {
    pub calls: Mutex<Vec<String>>,
    pub fail_install: bool,
    pub fail_park: bool,
    /// The compose file of the last install.
    pub installed: Mutex<Option<String>>,
}

impl Recorder {
    fn log(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

#[async_trait]
impl LegacyStacks for Recorder {
    async fn park(&self, project: &str) -> Result<usize, DomainError> {
        self.log(format!("park {project}"));
        if self.fail_park {
            return Err(DomainError::Conflict("name in use".into()));
        }
        Ok(1)
    }
    async fn restore(&self, project: &str) -> Result<(), DomainError> {
        self.log(format!("restore {project}"));
        Ok(())
    }
    /// Every project runs `jellyfin/jellyfin:10.9` from the registry as `web`
    /// and a locally built `local/tool` as `tool`.
    async fn images(&self, project: &str) -> Result<Vec<RunningImage>, DomainError> {
        self.log(format!("images {project}"));
        Ok(vec![
            RunningImage {
                service: "web".into(),
                image: "jellyfin/jellyfin:10.9".into(),
                repo_digests: vec!["jellyfin/jellyfin@sha256:running".into()],
            },
            RunningImage {
                service: "tool".into(),
                image: "local/tool".into(),
                repo_digests: vec![],
            },
        ])
    }
}

#[async_trait]
impl AppInstaller for Recorder {
    async fn install(&self, app: CustomApp) -> Result<(), DomainError> {
        self.log(format!("install {} from {:?}", app.id, app.source));
        *self.installed.lock().unwrap() = Some(app.compose.clone());
        if self.fail_install {
            return Err(DomainError::Conflict("port 8096 is taken".into()));
        }
        Ok(())
    }
}

/// LarOS's installed apps.
#[derive(Default)]
pub struct Apps(pub Vec<InstalledApp>);

#[async_trait]
impl AppRepository for Apps {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(self.0.clone())
    }
    async fn get(&self, id: &lar_domain::apps::AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(self.0.iter().find(|a| &a.id == id).cloned())
    }
    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: &lar_domain::apps::AppId) -> Result<bool, DomainError> {
        Ok(false)
    }
}

/// LarOS with `users`, no apps and no shares, files under `/DATA`.
pub fn lar_side(users: std::sync::Arc<MemoryUsers>) -> crate::migration::LarSide {
    crate::migration::LarSide {
        users,
        apps: std::sync::Arc::new(Apps::default()),
        shares: std::sync::Arc::new(crate::shares::fakes::MemoryShares::default()),
        files_root: "/DATA".into(),
    }
}
