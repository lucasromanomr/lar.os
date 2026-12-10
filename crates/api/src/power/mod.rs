//! Routes under `/api/v1/power`: restart and shutdown, the schedule,
//! Wake-on-LAN devices and energy use.

mod add_device;
mod get_energy;
mod get_energy_settings;
mod get_now;
mod get_schedule;
mod list_devices;
mod remove_device;
mod restart;
mod shutdown;
mod update_energy_settings;
mod update_schedule;
mod wake_device;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use lar_application::power::{
    AddWolDevice, GetEnergySettings, GetEnergyUsage, GetPowerNow, GetPowerSchedule, ListWolDevices,
    RemoveWolDevice, RequestPowerAction, UpdateEnergySettings, UpdatePowerSchedule, WakeWolDevice,
};
use lar_domain::power::{EnergySettings, PowerAction, WolDevice};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use crate::error::ApiError;

pub use get_energy::{EnergyDto, EnergyPointDto};
pub use get_now::PowerNowDto;
pub use get_schedule::ScheduleDto;
pub use update_schedule::ScheduleInputDto;

/// Use cases of the power feature.
#[derive(Debug, Clone)]
pub struct PowerState {
    pub request: RequestPowerAction,
    /// Wait between answering `202` and acting, so the answer reaches the client.
    pub action_delay: Duration,
    pub get_schedule: GetPowerSchedule,
    pub update_schedule: UpdatePowerSchedule,
    pub list_devices: ListWolDevices,
    pub add_device: AddWolDevice,
    pub remove_device: RemoveWolDevice,
    pub wake_device: WakeWolDevice,
    pub now: GetPowerNow,
    pub energy: GetEnergyUsage,
    pub get_energy_settings: GetEnergySettings,
    pub update_energy_settings: UpdateEnergySettings,
}

/// Routes under `/api/v1/power`.
pub fn routes(state: PowerState) -> Router {
    Router::new()
        .route("/restart", post(restart::handle))
        .route("/shutdown", post(shutdown::handle))
        .route(
            "/schedule",
            get(get_schedule::handle).put(update_schedule::handle),
        )
        .route("/wol/devices", get(list_devices::handle).post(add_device::handle))
        .route("/wol/devices/{id}", delete(remove_device::handle))
        .route("/wol/devices/{id}/wake", post(wake_device::handle))
        .route("/now", get(get_now::handle))
        .route("/energy", get(get_energy::handle))
        .route(
            "/energy/settings",
            get(get_energy_settings::handle).put(update_energy_settings::handle),
        )
        .with_state(state)
}

/// Body of `POST /restart` and `POST /shutdown`: `{ "confirm": true }`.
#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfirmDto {
    /// Must be `true`; anything else is refused.
    #[serde(default)]
    pub confirm: bool,
}

/// Reserves the action, answers `202` and runs it after `action_delay` in a
/// task of its own, so neither the answer nor a client disconnect can stop it.
fn start_action(state: &PowerState, action: PowerAction, confirm: bool) -> Result<StatusCode, ApiError> {
    let pending = state.request.execute(action, confirm)?;
    let delay = state.action_delay;
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        let action = pending.action();
        if let Err(e) = pending.run().await {
            tracing::error!(action = action.as_str(), error = %e, "power action failed");
        }
    });
    Ok(StatusCode::ACCEPTED)
}

/// A saved Wake-on-LAN device.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WolDeviceDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    /// `AA:BB:CC:DD:EE:FF`.
    pub mac: String,
    /// RFC 3339, UTC.
    pub created_at: String,
}

impl From<WolDevice> for WolDeviceDto {
    fn from(d: WolDevice) -> Self {
        Self {
            id: d.id,
            name: d.name.to_string(),
            mac: d.mac.to_string(),
            created_at: rfc3339(d.created_at),
        }
    }
}

/// Tariff, currency and the watts the CPU-load estimate uses.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnergySettingsDto {
    /// Price of one kWh, 0..=100.
    pub tariff_per_kwh: f64,
    /// Three uppercase letters, such as `BRL`.
    pub currency: String,
    /// Watts with idle CPUs, 0..=2000.
    pub estimate_idle_watts: f64,
    /// Watts with every CPU busy, 0..=2000 and not below idle.
    pub estimate_max_watts: f64,
}

impl From<EnergySettings> for EnergySettingsDto {
    fn from(s: EnergySettings) -> Self {
        Self {
            tariff_per_kwh: s.tariff_per_kwh(),
            currency: s.currency().to_string(),
            estimate_idle_watts: s.estimate_idle_watts(),
            estimate_max_watts: s.estimate_max_watts(),
        }
    }
}

/// Where the power figures come from.
#[derive(Debug, TS)]
#[ts(export, type = "\"piPmic\" | \"rapl\" | \"estimate\"")]
pub struct PowerSourceDto;

/// The two power actions.
#[derive(Debug, TS)]
#[ts(export, type = "\"restart\" | \"shutdown\"")]
pub struct PowerActionDto;

/// Whole seconds in UTC; times before 1970 clamp to the epoch.
fn rfc3339(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    unix_rfc3339(i64::try_from(secs).unwrap_or(i64::MAX))
}

/// Unix seconds as RFC 3339 UTC.
fn unix_rfc3339(secs: i64) -> String {
    OffsetDateTime::from_unix_timestamp(secs)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_default()
}
