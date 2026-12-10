//! Power adapters: systemctl, the local UTC offset, Wake-on-LAN over UDP,
//! power meters (Pi PMIC, RAPL, CPU-load estimate) and the SQLite tables.

mod command;
mod cpu_load_meter;
mod date_offset;
mod meter_probe;
mod pmic_meter;
mod rapl_meter;
mod sqlite_energy_settings_store;
mod sqlite_energy_store;
mod sqlite_power_schedule_store;
mod sqlite_wol_device_store;
mod systemctl_power;
mod udp_wake_sender;

pub use cpu_load_meter::CpuLoadMeter;
pub use date_offset::DateOffset;
pub use meter_probe::probe_power_meter;
pub use pmic_meter::PmicMeter;
pub use rapl_meter::RaplMeter;
pub use sqlite_energy_settings_store::SqliteEnergySettingsStore;
pub use sqlite_energy_store::SqliteEnergyStore;
pub use sqlite_power_schedule_store::SqlitePowerScheduleStore;
pub use sqlite_wol_device_store::SqliteWolDeviceStore;
pub use systemctl_power::SystemctlPower;
pub use udp_wake_sender::UdpWakeSender;
