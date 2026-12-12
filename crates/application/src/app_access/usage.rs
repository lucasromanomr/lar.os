//! Cached per-person space use with alerts, measured outside the request path.
use crate::files::GetEntryInfo;
use lar_domain::DomainError;
use lar_domain::app_access::{HomeSize, HomeSizes};
use lar_domain::files::{TreeInfo, home_folder};
use lar_domain::notifications::{Category, Level, NewNotification, Notifier};
use std::sync::Arc;

/// Background job and administrative thresholds share the same repository.
#[derive(Clone)]
pub struct HomeUsage {
    sizes: Arc<dyn HomeSizes>,
    files: GetEntryInfo,
    notifier: Arc<dyn Notifier>,
}

impl std::fmt::Debug for HomeUsage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HomeUsage").finish_non_exhaustive()
    }
}

impl HomeUsage {
    pub fn new(sizes: Arc<dyn HomeSizes>, files: GetEntryInfo, notifier: Arc<dyn Notifier>) -> Self {
        Self {
            sizes,
            files,
            notifier,
        }
    }

    pub async fn read(&self, only: Option<i64>) -> Result<Vec<HomeSize>, DomainError> {
        self.sizes.read(only).await
    }

    pub async fn configure(&self, member: i64, limit_mib: Option<i64>) -> Result<(), DomainError> {
        if limit_mib.is_some_and(|v| !(1..=1_073_741_824).contains(&v)) {
            return Err(DomainError::invalid("invalid", "invalid size threshold"));
        }
        self.sizes.configure(member, limit_mib).await
    }

    async fn measure(&self, home: &HomeSize) -> Result<(), DomainError> {
        let path = home_folder(&home.username)?;
        let info = match self.files.execute(&path).await {
            Ok(info) => info,
            // A home is created only when the member first opens Files.
            Err(DomainError::NotFound(_)) if home.bytes.is_none() => TreeInfo::default(),
            Err(err) => return Err(err),
        };
        if self.sizes.record(home.user, info).await? {
            self.notifier
                .notify(
                    NewNotification::new(
                        Category::Disks,
                        Level::Warning,
                        "home_space_high",
                        "A member's home reached its storage reminder.",
                    )
                    .with("user", &home.username),
                )
                .await;
        }
        Ok(())
    }

    /// Sequential bounded walks. One inaccessible home cannot hide warnings from the rest.
    pub async fn scan(&self) -> Result<bool, DomainError> {
        let mut failure = None;
        for home in self.read(None).await? {
            if let Err(err) = self.measure(&home).await {
                failure = Some(err);
            }
        }
        failure.map_or(Ok(false), Err)
    }
}
