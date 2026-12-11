//! Power use cases: restart and shutdown, the schedule, Wake-on-LAN and energy.

mod action_gate;
mod add_wol_device;
mod energy_ledger;
mod get_energy_settings;
mod get_energy_usage;
mod get_power_now;
mod get_power_schedule;
mod list_wol_devices;
mod record_energy_sample;
mod remove_wol_device;
mod request_power_action;
mod update_energy_settings;
mod update_power_schedule;
mod wake_wol_device;

#[cfg(test)]
pub(crate) mod fakes;

pub use action_gate::PowerActionGate;
pub use add_wol_device::AddWolDevice;
pub use energy_ledger::EnergyLedger;
pub use get_energy_settings::GetEnergySettings;
pub use get_energy_usage::{EnergyPoint, EnergyUsage, GetEnergyUsage};
pub use get_power_now::GetPowerNow;
pub use get_power_schedule::{GetPowerSchedule, ScheduleView};
pub use list_wol_devices::ListWolDevices;
pub use record_energy_sample::RecordEnergySample;
pub use remove_wol_device::RemoveWolDevice;
pub use request_power_action::{PendingPowerAction, RequestPowerAction};
pub use update_energy_settings::UpdateEnergySettings;
pub use update_power_schedule::UpdatePowerSchedule;
pub use wake_wol_device::WakeWolDevice;
