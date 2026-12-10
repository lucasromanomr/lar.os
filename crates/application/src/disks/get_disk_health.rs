use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::disks::{BlockDeviceProbe, DiskName, Health, SmartReader};

use super::read_health;

/// Use case: read one disk's health now. Leaves the monitor's snapshot alone.
#[derive(Clone)]
pub struct GetDiskHealth {
    probe: Arc<dyn BlockDeviceProbe>,
    smart: Arc<dyn SmartReader>,
}

impl std::fmt::Debug for GetDiskHealth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetDiskHealth").finish_non_exhaustive()
    }
}

impl GetDiskHealth {
    pub fn new(probe: Arc<dyn BlockDeviceProbe>, smart: Arc<dyn SmartReader>) -> Self {
        Self { probe, smart }
    }

    pub async fn execute(&self, name: &str) -> Result<Health, DomainError> {
        let name = DiskName::parse(name)?;
        let disks = self.probe.disks().await?;
        let disk = disks
            .iter()
            .find(|d| d.name == name)
            .ok_or_else(|| DomainError::NotFound(format!("disk {name}")))?;
        read_health(self.smart.as_ref(), disk).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::disks::{HealthIssue, HealthStatus, Transport};

    use super::super::fakes::{FakeProbe, FakeSmart, disk, nvme_root};
    use super::*;

    fn health(smart: FakeSmart, name: &str) -> impl Future<Output = Result<Health, DomainError>> {
        let mut card = disk("mmcblk0", true);
        card.transport = Transport::Sd;
        let probe = Arc::new(FakeProbe::new(vec![nvme_root(), card]));
        let uc = GetDiskHealth::new(probe, Arc::new(smart));
        let name = name.to_owned();
        async move { uc.execute(&name).await }
    }

    #[tokio::test]
    async fn reads_and_assesses() {
        let h = health(FakeSmart::healthy(), "nvme0n1").await.unwrap();
        assert_eq!(h.status, HealthStatus::Healthy);
    }

    #[tokio::test]
    async fn cards_are_unknown_without_reading() {
        let h = health(FakeSmart::missing(), "mmcblk0").await.unwrap();
        assert_eq!(h.issues, vec![HealthIssue::NoSmart]);
    }

    #[tokio::test]
    async fn missing_tool_is_unavailable() {
        let e = health(FakeSmart::missing(), "nvme0n1").await.unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("smartctl")));
    }

    #[tokio::test]
    async fn bad_or_unknown_names() {
        let e = health(FakeSmart::healthy(), "../sda").await.unwrap_err();
        assert!(matches!(e, DomainError::Invalid(_)));
        let e = health(FakeSmart::healthy(), "sdz").await.unwrap_err();
        assert!(matches!(e, DomainError::NotFound(_)));
    }
}
