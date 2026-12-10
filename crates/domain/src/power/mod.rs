//! Power: restart and shut down the server (now or on a schedule), wake other
//! machines with Wake-on-LAN, and measure the server's energy use and cost.

mod action;
mod energy_accumulator;
mod energy_range;
mod energy_settings;
mod energy_settings_store;
mod energy_store;
mod local_offset;
mod mac_address;
mod magic_packet;
mod meter;
mod power_control;
mod power_meter;
mod schedule;
mod schedule_store;
mod wake_sender;
mod wol_device;
mod wol_device_store;

pub use action::PowerAction;
pub use energy_accumulator::{EnergyAccumulator, HourEnergy, MAX_SAMPLE_GAP_SECS, sample_energy_wh};
pub use energy_range::{EnergyRange, HOUR_SECONDS, Span, sum_into};
pub use energy_settings::{CurrencyCode, EnergySettings};
pub use energy_settings_store::EnergySettingsStore;
pub use energy_store::EnergyStore;
pub use local_offset::LocalOffset;
pub use mac_address::MacAddress;
pub use magic_packet::{MAGIC_PACKET_LEN, magic_packet};
pub use meter::{MeterValue, PowerReading, PowerSource, estimate_watts};
pub use power_control::PowerControl;
pub use power_meter::PowerMeter;
pub use schedule::{PowerSchedule, Repeat, TimeOfDay, next_run, parse_weekday, weekday_name};
pub use schedule_store::PowerScheduleStore;
pub use wake_sender::WakeSender;
pub use wol_device::{DeviceName, NewWolDevice, WolDevice};
pub use wol_device_store::WolDeviceStore;
