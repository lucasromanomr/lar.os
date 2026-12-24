//! Read app-address settings for the Cloudflare administration screen.

use axum::{Json, extract::State};
use lar_application::cloudflare::AppAddressesState as AddressSettings;
use serde::Serialize;
use ts_rs::TS;

use super::{AppAddressRowDto, AppAddressesState};
use crate::error::ApiError;

/// A name that can be selected as the LarOS entry point.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAddressChoiceDto {
    /// The candidate LarOS name.
    pub hostname: String,
    /// Whether enabling app addresses would change a rule made in the dashboard.
    pub hand_made: bool,
    /// The current origin service for a hand-made rule.
    pub service: Option<String>,
}

/// One installed app and its automatic public address.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAddressDto {
    /// The id of the installed app.
    pub app_id: String,
    /// Its automatic public host.
    pub hostname: String,
}

/// Current app-address settings and eligible LarOS names.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAddressesDto {
    /// Whether app addresses are enabled.
    pub enabled: bool,
    /// Whether new installs get an address automatically.
    pub auto_new_apps: bool,
    /// The LarOS name selected when enabling the feature.
    pub chosen: Option<String>,
    /// The configured domain for app addresses, when enabled.
    pub zone: Option<String>,
    /// Names that can be selected and their adoption details.
    pub choices: Vec<AppAddressChoiceDto>,
    /// Automatic addresses available now.
    pub addresses: Vec<AppAddressDto>,
    /// All installed apps and their effective addresses.
    pub apps: Vec<AppAddressRowDto>,
    /// Whether hand-made Cloudflare rules could be checked.
    pub hand_made_known: bool,
}

impl From<AddressSettings> for AppAddressesDto {
    fn from(settings: AddressSettings) -> Self {
        Self {
            enabled: settings.chosen.is_some(),
            auto_new_apps: settings.auto_new_apps,
            chosen: settings.chosen.map(|name| name.to_string()),
            zone: settings.zone.map(|name| name.to_string()),
            choices: settings
                .choices
                .into_iter()
                .map(|choice| AppAddressChoiceDto {
                    hostname: choice.hostname.to_string(),
                    hand_made: choice.hand_made,
                    service: choice.service,
                })
                .collect(),
            apps: settings
                .apps
                .into_iter()
                .map(|row| AppAddressRowDto {
                    app_id: row.app.id.to_string(),
                    name: row.app.name,
                    icon: row.app.icon,
                    state: row.address.state.into(),
                    hostname: row.address.hostname.map(|host| host.to_string()),
                    custom: row.address.custom,
                    label: row.address.label,
                    automatic_hostname: row.address.automatic_hostname.map(|host| host.to_string()),
                    reason: row.address.reason.map(Into::into),
                    ignored_label: row.address.ignored_label,
                    hand_made_hostnames: row
                        .hand_made_hostnames
                        .into_iter()
                        .map(|host| host.to_string())
                        .collect(),
                })
                .collect(),
            hand_made_known: settings.hand_made_known,
            addresses: settings
                .addresses
                .into_iter()
                .map(|address| AppAddressDto {
                    app_id: address.app_id.to_string(),
                    hostname: address.hostname.to_string(),
                })
                .collect(),
        }
    }
}

/// `GET /api/v1/cloudflare/app-addresses`.
pub(super) async fn handle(
    State(state): State<AppAddressesState>,
) -> Result<Json<AppAddressesDto>, ApiError> {
    Ok(Json(state.read.execute().await?.into()))
}
