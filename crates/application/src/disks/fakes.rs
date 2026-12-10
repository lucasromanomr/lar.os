//! In-memory ports shared by the disks use-case tests.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::disks::{
    AlertStore, AtaCounters, BlockDeviceProbe, Disk, DiskAlert, DiskName, Filesystem, HealthCache,
    HealthSnapshot, HealthStatus, Mounter, NewDiskAlert, Partition, SmartData, SmartDetails, SmartReader,
    SmartReport, Transport, VolumeName,
};

pub fn name(s: &str) -> DiskName {
    DiskName::parse(s).unwrap()
}

pub fn part(n: &str, mount: Option<&str>) -> Partition {
    Partition {
        name: name(n),
        fs_type: Some("exfat".into()),
        label: Some("Photos".into()),
        uuid: None,
        size_bytes: 1000,
        mount_point: mount.map(PathBuf::from),
        other_mounts: Vec::new(),
        total_bytes: None,
        used_bytes: None,
    }
}

/// A USB disk with one unmounted exFAT partition `<n>1`.
pub fn disk(n: &str, removable: bool) -> Disk {
    Disk {
        name: name(n),
        model: Some("Stick".into()),
        serial: Some("S1".into()),
        size_bytes: 1000,
        transport: Transport::Usb,
        rotational: false,
        removable,
        partitions: vec![part(&format!("{n}1"), None)],
    }
}

/// The Pi's NVMe boot disk, holding `/`.
pub fn nvme_root() -> Disk {
    let mut boot = part("nvme0n1p1", Some("/boot/firmware"));
    boot.fs_type = Some("vfat".into());
    let mut root = part("nvme0n1p2", Some("/"));
    root.fs_type = Some("ext4".into());
    Disk {
        name: name("nvme0n1"),
        transport: Transport::Nvme,
        partitions: vec![boot, root],
        ..disk("nvme0n1", false)
    }
}

pub struct FakeProbe(Mutex<Vec<Disk>>);

impl FakeProbe {
    pub fn new(disks: Vec<Disk>) -> Self {
        Self(Mutex::new(disks))
    }

    fn set_mount(&self, partition: &DiskName, at: Option<PathBuf>) {
        let mut disks = self.0.lock().unwrap();
        for p in disks.iter_mut().flat_map(|d| d.partitions.iter_mut()) {
            if &p.name == partition {
                p.mount_point = at.clone();
            }
        }
    }
}

#[async_trait]
impl BlockDeviceProbe for FakeProbe {
    async fn disks(&self) -> Result<Vec<Disk>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
}

/// Mounts under `/DATA/Volumes`, slowly, and reflects it in the probe like the kernel would.
pub struct FakeMounter {
    probe: Arc<FakeProbe>,
    calls: Mutex<Vec<String>>,
}

impl FakeMounter {
    pub fn new(probe: Arc<FakeProbe>) -> Self {
        Self {
            probe,
            calls: Mutex::default(),
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl Mounter for FakeMounter {
    async fn mount(
        &self,
        partition: &DiskName,
        fs: Filesystem,
        volume: &VolumeName,
    ) -> Result<PathBuf, DomainError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("mount {partition} {} {volume}", fs.as_str()));
        // Long enough for racing requests to pile up behind the lock.
        tokio::time::sleep(Duration::from_millis(20)).await;
        let at = Path::new("/DATA/Volumes").join(volume.as_str());
        self.probe.set_mount(partition, Some(at.clone()));
        Ok(at)
    }

    async fn unmount(&self, mount_point: &Path) -> Result<(), DomainError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("unmount {}", mount_point.display()));
        let disks = self.probe.disks().await?;
        let names: Vec<_> = disks
            .iter()
            .flat_map(|d| &d.partitions)
            .filter(|p| p.mount_point.as_deref() == Some(mount_point))
            .map(|p| p.name.clone())
            .collect();
        for n in names {
            self.probe.set_mount(&n, None);
        }
        Ok(())
    }
}

/// Answers every read with what was last `set`; `Err("missing")` means no smartctl.
pub struct FakeSmart(Mutex<Result<SmartData, &'static str>>);

impl FakeSmart {
    pub fn healthy() -> Self {
        Self(Mutex::new(Ok(SmartData::Supported(SmartReport {
            passed: Some(true),
            temperature_celsius: Some(30),
            power_on_hours: Some(1),
            details: SmartDetails::Ata(AtaCounters::default()),
        }))))
    }

    pub fn missing() -> Self {
        Self(Mutex::new(Err("missing")))
    }

    pub fn set(&self, r: Result<SmartData, &'static str>) {
        *self.0.lock().unwrap() = r;
    }
}

#[async_trait]
impl SmartReader for FakeSmart {
    async fn read(&self, _disk: &Disk) -> Result<SmartData, DomainError> {
        match self.0.lock().unwrap().clone() {
            Ok(d) => Ok(d),
            Err("missing") => Err(DomainError::Unavailable("smartctl")),
            Err(other) => Err(DomainError::external("smartctl", other)),
        }
    }
}

#[derive(Default)]
pub struct FakeAlerts(Mutex<Vec<DiskAlert>>, AtomicBool);

impl FakeAlerts {
    pub fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    /// Makes `record` fail until called again with `false`.
    pub fn fail_writes(&self, fail: bool) {
        self.1.store(fail, Ordering::SeqCst);
    }
}

#[async_trait]
impl AlertStore for FakeAlerts {
    async fn record(&self, a: NewDiskAlert) -> Result<DiskAlert, DomainError> {
        if self.1.load(Ordering::SeqCst) {
            return Err(DomainError::external("sqlite", "locked"));
        }
        let mut all = self.0.lock().unwrap();
        let alert = DiskAlert {
            id: i64::try_from(all.len()).unwrap() + 1,
            disk: a.disk,
            model: a.model,
            serial: a.serial,
            previous: a.previous,
            current: a.current,
            issues: a.issues,
            created_at: a.created_at,
            dismissed: false,
        };
        all.push(alert.clone());
        Ok(alert)
    }

    async fn recent(&self, limit: u32) -> Result<Vec<DiskAlert>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all.iter().rev().take(limit as usize).cloned().collect())
    }

    async fn dismiss(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = all
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("alert {id}")))?;
        a.dismissed = true;
        Ok(())
    }

    async fn last_status(&self, disk: &DiskName) -> Result<Option<HealthStatus>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all.iter().rev().find(|a| &a.disk == disk).map(|a| a.current))
    }
}

#[derive(Default)]
pub struct FakeCache(Mutex<HealthSnapshot>);

impl HealthCache for FakeCache {
    fn latest(&self) -> HealthSnapshot {
        self.0.lock().unwrap().clone()
    }
    fn publish(&self, snapshot: HealthSnapshot) {
        *self.0.lock().unwrap() = snapshot;
    }
}

pub struct FakeClock;

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
    }
}
