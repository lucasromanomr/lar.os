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
            // A member may not have opened Files between scans. The first scan
            // recorded zero even though the home directory still does not exist.
            Err(DomainError::NotFound(_)) if !home.partial && matches!(home.bytes, None | Some(0)) => {
                TreeInfo::default()
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use lar_domain::auth::Username;
    use lar_domain::files::{RelativePath, TreeMeasurer};
    use std::sync::Mutex;

    struct Member(Mutex<HomeSize>);

    #[async_trait]
    impl HomeSizes for Member {
        async fn read(&self, _: Option<i64>) -> Result<Vec<HomeSize>, DomainError> {
            Ok(vec![self.0.lock().unwrap().clone()])
        }

        async fn configure(&self, _: i64, _: Option<i64>) -> Result<(), DomainError> {
            panic!("a scan cannot change a reminder")
        }

        async fn record(&self, member: i64, info: TreeInfo) -> Result<bool, DomainError> {
            let mut home = self.0.lock().unwrap();
            assert_eq!(member, home.user);
            home.bytes = Some(i64::try_from(info.bytes).unwrap());
            home.partial = info.truncated;
            home.sampled_at = Some(home.sampled_at.unwrap_or_default() + 1);
            Ok(false)
        }
    }

    #[async_trait]
    impl Notifier for Member {
        async fn notify(&self, _: NewNotification) {
            panic!("an unopened home cannot cross a threshold")
        }
    }

    enum Failure {
        Missing,
        Permission,
        Disk,
    }

    #[async_trait]
    impl TreeMeasurer for Failure {
        async fn measure(&self, path: &RelativePath) -> Result<TreeInfo, DomainError> {
            assert_eq!(path.as_str(), "Users/ana");
            Err(match self {
                Self::Missing => DomainError::NotFound(path.to_string()),
                Self::Permission => DomainError::Forbidden,
                Self::Disk => DomainError::external("files", "disk unavailable"),
            })
        }
    }

    fn usage(bytes: Option<i64>, partial: bool, failure: Failure) -> HomeUsage {
        let member = Arc::new(Member(Mutex::new(HomeSize {
            user: 1,
            username: Username::parse("ana").unwrap(),
            limit_mib: Some(1),
            bytes,
            partial,
            sampled_at: None,
        })));
        HomeUsage::new(member.clone(), GetEntryInfo::new(Arc::new(failure)), member)
    }

    #[tokio::test]
    async fn repeated_scans_of_an_unopened_home_keep_recording_zero() {
        let usage = usage(None, false, Failure::Missing);
        for round in 1..=2 {
            assert!(!usage.scan().await.unwrap());
            let home = usage.read(None).await.unwrap().pop().unwrap();
            assert_eq!(
                (home.bytes, home.sampled_at, home.partial),
                (Some(0), Some(round), false)
            );
        }
    }

    #[tokio::test]
    async fn missing_data_and_storage_errors_preserve_the_last_reading() {
        for (bytes, partial, failure) in [
            (Some(1), false, Failure::Missing),
            (Some(0), true, Failure::Missing),
            (Some(0), false, Failure::Permission),
            (None, false, Failure::Disk),
        ] {
            let usage = usage(bytes, partial, failure);
            assert!(usage.scan().await.is_err());
            let home = usage.read(None).await.unwrap().pop().unwrap();
            assert_eq!(
                (home.bytes, home.partial, home.sampled_at),
                (bytes, partial, None)
            );
        }
    }
}
