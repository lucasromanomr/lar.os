//! Wire shapes of the UPS screen.

use lar_application::ups::{NutState, UpsOverview};
use lar_domain::ups::UpsSettings;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One look at the UPS.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpsReadingDto {
    pub name: String,
    pub model: Option<String>,
    pub on_battery: bool,
    pub low_battery: bool,
    pub charging: bool,
    pub charge: Option<u8>,
    pub runtime_seconds: Option<u32>,
    pub load: Option<u8>,
}

/// What happens when the power fails. Also the body of `PUT /settings`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpsSettingsDto {
    pub shutdown: bool,
    /// Charge (10–90 %) at or below which the server powers off on battery.
    pub shutdown_at: u8,
}

/// The screen: `nut` is `missing` (not installed), `noUps` (nothing set up or plugged in) or
/// `ready` with `ups` filled in.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpsDto {
    pub nut: String,
    pub ups: Option<UpsReadingDto>,
    pub settings: UpsSettingsDto,
}

impl From<UpsSettings> for UpsSettingsDto {
    fn from(s: UpsSettings) -> Self {
        Self {
            shutdown: s.shutdown,
            shutdown_at: s.shutdown_at,
        }
    }
}

impl From<UpsOverview> for UpsDto {
    fn from(o: UpsOverview) -> Self {
        let (nut, ups) = match o.nut {
            NutState::Missing => ("missing", None),
            NutState::NoUps => ("noUps", None),
            NutState::Ready(d) => (
                "ready",
                Some(UpsReadingDto {
                    name: d.name,
                    model: d.model,
                    on_battery: d.reading.on_battery,
                    low_battery: d.reading.low_battery,
                    charging: d.reading.charging,
                    charge: d.reading.charge,
                    runtime_seconds: d.reading.runtime_seconds,
                    load: d.reading.load,
                }),
            ),
        };
        Self {
            nut: nut.to_owned(),
            ups,
            settings: o.settings.into(),
        }
    }
}
