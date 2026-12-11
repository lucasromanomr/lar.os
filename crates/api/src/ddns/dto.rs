//! Wire shapes of the DDNS setting. The secret goes in and never comes back.

use lar_application::ddns::DdnsOverview;
use lar_domain::ddns::DdnsStatus;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

/// How the last attempts went.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DdnsStatusDto {
    /// The address the provider last accepted.
    pub ip: Option<String>,
    pub updated_at: Option<String>,
    pub checked_at: Option<String>,
    /// Code of the last failure (`ddns_refused`, `ddns_zone_missing`, `ddns_no_address`,
    /// `ddns_unreachable`); the UI words it from `errors.*`.
    pub error: Option<String>,
}

/// The setting as the screen shows it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DdnsDto {
    /// `duckdns`, `cloudflare` or `custom`.
    pub provider: String,
    pub hostname: String,
    pub full_name: String,
    pub enabled: bool,
    pub status: DdnsStatusDto,
}

/// Body of `PUT /api/v1/ddns`. An empty `secret` keeps the saved one.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SaveDdnsDto {
    pub provider: String,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub secret: String,
    pub enabled: bool,
}

impl std::fmt::Debug for SaveDdnsDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SaveDdnsDto")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

fn time(secs: Option<i64>) -> Option<String> {
    secs.and_then(|s| OffsetDateTime::from_unix_timestamp(s).ok())
        .and_then(|t| t.format(&Rfc3339).ok())
}

impl From<DdnsStatus> for DdnsStatusDto {
    fn from(s: DdnsStatus) -> Self {
        Self {
            ip: s.ip.map(|ip| ip.to_string()),
            updated_at: time(s.updated_at),
            checked_at: time(s.checked_at),
            error: s.error,
        }
    }
}

impl From<DdnsOverview> for DdnsDto {
    fn from(o: DdnsOverview) -> Self {
        Self {
            provider: o.provider.as_str().to_owned(),
            hostname: o.hostname,
            full_name: o.full_name,
            enabled: o.enabled,
            status: o.status.into(),
        }
    }
}
