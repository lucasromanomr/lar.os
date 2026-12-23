//! App address list entries projected from the same directory used by dispatch.

use lar_domain::cloudflare::{AppAddressReason, AppAddressState};
use serde::Serialize;
use ts_rs::TS;

/// State of an installed app's address.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppAddressStateDto {
    /// Available through the LarOS gate.
    Active,
    /// The address is off or no name can be assigned.
    Off,
    /// The app has no usable HTTP port.
    NoWebPage,
    /// The app serves its page over HTTPS.
    HttpsOnly,
    /// An explicit LarOS publication.
    Published,
}

/// Reason the app has no address.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppAddressReasonDto {
    /// App addresses are off.
    FeatureOff,
    /// This app address is off.
    Disabled,
    /// The app has no usable HTTP port.
    NoWebPage,
    /// The app serves its page over HTTPS.
    HttpsOnly,
    /// The name collides with another address.
    Conflict,
}

/// Address information for one installed app.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAddressRowDto {
    /// The installed app ID.
    pub app_id: String,
    /// The installed app name.
    pub name: String,
    /// The installed app icon.
    pub icon: Option<String>,
    /// The effective address state.
    pub state: AppAddressStateDto,
    /// The hostname to open or copy, when available.
    pub hostname: Option<String>,
    /// Whether the effective hostname uses the custom name.
    pub custom: bool,
    /// The stored custom label.
    pub label: Option<String>,
    /// The automatic name, when one can be assigned.
    pub automatic_hostname: Option<String>,
    /// Why the app has no address.
    pub reason: Option<AppAddressReasonDto>,
    /// A stored custom name that cannot be used in the current scope.
    pub ignored_label: Option<String>,
    /// Distinct names made directly on Cloudflare, in tunnel rule order.
    pub hand_made_hostnames: Vec<String>,
}

impl From<AppAddressState> for AppAddressStateDto {
    fn from(state: AppAddressState) -> Self {
        match state {
            AppAddressState::Active => Self::Active,
            AppAddressState::Off => Self::Off,
            AppAddressState::NoWebPage => Self::NoWebPage,
            AppAddressState::HttpsOnly => Self::HttpsOnly,
            AppAddressState::Published => Self::Published,
        }
    }
}

impl From<AppAddressReason> for AppAddressReasonDto {
    fn from(reason: AppAddressReason) -> Self {
        match reason {
            AppAddressReason::FeatureOff => Self::FeatureOff,
            AppAddressReason::Disabled => Self::Disabled,
            AppAddressReason::NoWebPage => Self::NoWebPage,
            AppAddressReason::HttpsOnly => Self::HttpsOnly,
            AppAddressReason::Conflict => Self::Conflict,
        }
    }
}
