//! In-memory ports shared by the power use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::power::{
    EnergySettings, EnergySettingsStore, EnergyStore, HourEnergy, LocalOffset, MacAddress, MeterValue,
    NewWolDevice, PowerAction, PowerControl, PowerMeter, PowerSchedule, PowerScheduleStore, PowerSource,
    WakeSender, WolDevice, WolDeviceStore,
};
use time::UtcOffset;

/// Records actions instead of powering anything off.
pub struct FakePower {
    fail: bool,
    runs: Mutex<Vec<PowerAction>>,
}

impl FakePower {
    pub fn new(fail: bool) -> Self {
        Self {
            fail,
            runs: Mutex::default(),
        }
    }

    pub fn runs(&self) -> Vec<PowerAction> {
        self.runs.lock().unwrap().clone()
    }
}

#[async_trait]
impl PowerControl for FakePower {
    async fn run(&self, action: PowerAction) -> Result<(), DomainError> {
        self.runs.lock().unwrap().push(action);
        if self.fail {
            Err(DomainError::Unavailable("systemctl"))
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
pub struct MemorySchedule(Mutex<PowerSchedule>);

#[async_trait]
impl PowerScheduleStore for MemorySchedule {
    async fn load(&self) -> Result<PowerSchedule, DomainError> {
        Ok(*self.0.lock().unwrap())
    }
    async fn save(&self, schedule: &PowerSchedule) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = *schedule;
        Ok(())
    }
}

/// A fixed UTC offset, or a broken source.
pub struct FixedOffset(Option<UtcOffset>);

impl FixedOffset {
    pub fn hours(h: i8) -> Self {
        Self(Some(UtcOffset::from_hms(h, 0, 0).unwrap()))
    }
    pub fn broken() -> Self {
        Self(None)
    }
}

#[async_trait]
impl LocalOffset for FixedOffset {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        self.0.ok_or(DomainError::Unavailable("date"))
    }
}

pub struct FixedClock(pub SystemTime);

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        self.0
    }
}

/// A clock the test moves forward by hand (whole seconds since the epoch).
pub struct SteppingClock(AtomicU64);

impl SteppingClock {
    pub fn at(secs: u64) -> Self {
        Self(AtomicU64::new(secs))
    }
    pub fn advance(&self, secs: u64) {
        self.0.fetch_add(secs, Ordering::SeqCst);
    }
}

impl Clock for SteppingClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::SeqCst))
    }
}

#[derive(Default)]
pub struct MemoryDevices(Mutex<Vec<WolDevice>>);

#[async_trait]
impl WolDeviceStore for MemoryDevices {
    async fn list(&self) -> Result<Vec<WolDevice>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn add(&self, device: &NewWolDevice) -> Result<WolDevice, DomainError> {
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|d| d.mac == device.mac) {
            return Err(DomainError::Conflict("already saved".into()));
        }
        let saved = WolDevice {
            id: all.iter().map(|d| d.id).max().unwrap_or(0) + 1,
            name: device.name.clone(),
            mac: device.mac,
            created_at: SystemTime::UNIX_EPOCH,
        };
        all.push(saved.clone());
        Ok(saved)
    }
    async fn get(&self, id: i64) -> Result<WolDevice, DomainError> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| DomainError::NotFound(format!("device {id}")))
    }
    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|d| d.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound(format!("device {id}")));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct RecordingSender(Mutex<Vec<MacAddress>>);

impl RecordingSender {
    pub fn sent(&self) -> Vec<MacAddress> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl WakeSender for RecordingSender {
    async fn send(&self, mac: &MacAddress) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(*mac);
        Ok(())
    }
}

/// A meter with a fixed answer.
pub struct FakeMeter(Option<MeterValue>);

impl FakeMeter {
    pub fn watts(w: f64) -> Self {
        Self(Some(MeterValue::Watts(w)))
    }
    pub fn busy(b: f64) -> Self {
        Self(Some(MeterValue::CpuBusy(b)))
    }
    pub fn failing() -> Self {
        Self(None)
    }
}

#[async_trait]
impl PowerMeter for FakeMeter {
    fn source(&self) -> PowerSource {
        match self.0 {
            Some(MeterValue::CpuBusy(_)) => PowerSource::Estimate,
            _ => PowerSource::PiPmic,
        }
    }
    async fn read(&self) -> Result<MeterValue, DomainError> {
        self.0.ok_or(DomainError::Unavailable("vcgencmd"))
    }
}

#[derive(Default)]
pub struct MemoryEnergySettings(Mutex<Option<EnergySettings>>);

#[async_trait]
impl EnergySettingsStore for MemoryEnergySettings {
    async fn load(&self) -> Result<EnergySettings, DomainError> {
        Ok(self.0.lock().unwrap().clone().unwrap_or_default())
    }
    async fn save(&self, settings: &EnergySettings) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(settings.clone());
        Ok(())
    }
}

/// Hourly rows in memory; writes can fail or yield mid-way to widen race windows.
#[derive(Default)]
pub struct MemoryEnergy {
    rows: Mutex<Vec<HourEnergy>>,
    fail: AtomicBool,
    slow: bool,
}

impl MemoryEnergy {
    pub fn slow_writes(mut self) -> Self {
        self.slow = true;
        self
    }
    pub fn fail_writes(&self, fail: bool) {
        self.fail.store(fail, Ordering::SeqCst);
    }
    pub fn all(&self) -> Vec<HourEnergy> {
        let mut rows = self.rows.lock().unwrap().clone();
        rows.sort_by_key(|h| h.hour_start);
        rows
    }
}

#[async_trait]
impl EnergyStore for MemoryEnergy {
    async fn add_hours(&self, hours: &[HourEnergy]) -> Result<(), DomainError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(DomainError::external("database", "disk full"));
        }
        if self.slow {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let mut rows = self.rows.lock().unwrap();
        for h in hours {
            match rows.iter_mut().find(|r| r.hour_start == h.hour_start) {
                Some(r) => r.wh += h.wh,
                None => rows.push(*h),
            }
        }
        Ok(())
    }
    async fn hours_between(&self, from: i64, to: i64) -> Result<Vec<HourEnergy>, DomainError> {
        Ok(self
            .all()
            .into_iter()
            .filter(|h| (from..to).contains(&h.hour_start))
            .collect())
    }
    async fn prune_before(&self, before: i64) -> Result<u64, DomainError> {
        let mut rows = self.rows.lock().unwrap();
        let n = rows.len();
        rows.retain(|h| h.hour_start >= before);
        Ok(u64::try_from(n - rows.len()).unwrap())
    }
}
