//! Read app-address settings for the Cloudflare administration screen.

use axum::{Json, extract::State};
use lar_application::cloudflare::AppAddressesState as AddressSettings;
use serde::Serialize;
use ts_rs::TS;

use super::AppAddressesState;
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
    /// The LarOS name selected when enabling the feature.
    pub chosen: Option<String>,
    /// Names that can be selected and their adoption details.
    pub choices: Vec<AppAddressChoiceDto>,
    /// Automatic addresses available now.
    pub addresses: Vec<AppAddressDto>,
}

impl From<AddressSettings> for AppAddressesDto {
    fn from(settings: AddressSettings) -> Self {
        Self {
            enabled: settings.chosen.is_some(),
            chosen: settings.chosen.map(|name| name.to_string()),
            choices: settings
                .choices
                .into_iter()
                .map(|choice| AppAddressChoiceDto {
                    hostname: choice.hostname.to_string(),
                    hand_made: choice.hand_made,
                    service: choice.service,
                })
                .collect(),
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
