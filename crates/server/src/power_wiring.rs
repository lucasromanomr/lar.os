//! The power feature: restart and shutdown, the schedule, energy use and Wake-on-LAN.

use std::path::Path;
use std::sync::Arc;

use lar_api::power::PowerState;
use lar_application::power::{
    AddWolDevice, EnergyLedger, GetEnergySettings, GetEnergyUsage, GetPowerNow, GetPowerSchedule,
    ListWolDevices, PowerActionGate, RecordEnergySample, RemoveWolDevice, RequestPowerAction,
    UpdateEnergySettings, UpdatePowerSchedule, WakeWolDevice,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::power::{
    DateOffset, PmicMeter, SqliteEnergySettingsStore, SqliteEnergyStore, SqlitePowerScheduleStore,
    SqliteWolDeviceStore, SystemctlPower, UdpWakeSender, probe_power_meter,
};

/// The state and what the background tasks and the UPS need from it.
pub struct Power {
    pub state: PowerState,
    /// One gate for the HTTP actions, the schedule and the UPS: never two restarts at once.
    pub request: RequestPowerAction,
    pub schedule: GetPowerSchedule,
    /// Takes one energy reading, run by `energy_sampler`.
    pub record_energy: RecordEnergySample,
}

/// Looks for a power meter on this machine and builds the feature.
pub async fn build(db: SqlitePool) -> Power {
    let power_offset = Arc::new(DateOffset::system());
    let power_clock = Arc::new(SystemClock);
    let power_schedules = Arc::new(SqlitePowerScheduleStore::new(db.clone()));
    let get_power_schedule =
        GetPowerSchedule::new(power_schedules.clone(), power_offset.clone(), power_clock.clone());
    let request_power =
        RequestPowerAction::new(Arc::new(SystemctlPower::system()), PowerActionGate::default());
    let power_meter = probe_power_meter(
        PmicMeter::system(),
        Path::new("/sys/class/powercap"),
        Path::new("/proc"),
    )
    .await;
    let energy_settings = Arc::new(SqliteEnergySettingsStore::new(db.clone()));
    let energy_store = Arc::new(SqliteEnergyStore::new(db.clone()));
    let energy_ledger = EnergyLedger::default();
    let wol_devices = Arc::new(SqliteWolDeviceStore::new(db.clone()));
    let state = PowerState {
        request: request_power.clone(),
        action_delay: std::time::Duration::from_secs(1),
        get_schedule: get_power_schedule.clone(),
        update_schedule: UpdatePowerSchedule::new(power_schedules, get_power_schedule.clone()),
        list_devices: ListWolDevices::new(wol_devices.clone()),
        add_device: AddWolDevice::new(wol_devices.clone()),
        remove_device: RemoveWolDevice::new(wol_devices.clone()),
        wake_device: WakeWolDevice::new(wol_devices, Arc::new(UdpWakeSender::broadcast())),
        now: GetPowerNow::new(energy_ledger.clone()),
        energy: GetEnergyUsage::new(
            energy_store.clone(),
            energy_settings.clone(),
            power_offset,
            power_meter.clone(),
            power_clock.clone(),
            energy_ledger.clone(),
        ),
        get_energy_settings: GetEnergySettings::new(energy_settings.clone()),
        update_energy_settings: UpdateEnergySettings::new(energy_settings.clone()),
    };
    let record_energy = RecordEnergySample::new(
        power_meter,
        energy_settings,
        energy_store,
        power_clock,
        energy_ledger,
    );
    Power {
        state,
        request: request_power,
        schedule: get_power_schedule,
        record_energy,
    }
}
