use axum::Json;
use axum::extract::State;
use lar_domain::notifications::{DeliverySettings, QuietHours, SmtpSettings};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::NotificationsState;
use crate::error::ApiError;

/// The mail server as shown: the password is never sent back.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SmtpDto {
    pub host: String,
    pub port: u16,
    /// `starttls`, `tls` or `none`.
    pub security: String,
    pub username: Option<String>,
    /// Whether a password is saved.
    pub has_password: bool,
    pub from: String,
}

impl From<SmtpSettings> for SmtpDto {
    fn from(s: SmtpSettings) -> Self {
        Self {
            host: s.host,
            port: s.port,
            security: s.security.as_str().to_owned(),
            username: s.username,
            has_password: s.password.is_some(),
            from: s.from.to_string(),
        }
    }
}

/// A daily quiet window, in minutes after local midnight.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuietHoursDto {
    pub start: u16,
    pub end: u16,
}

impl From<QuietHours> for QuietHoursDto {
    fn from(q: QuietHours) -> Self {
        Self {
            start: q.start(),
            end: q.end(),
        }
    }
}

/// Answer of `GET /api/v1/notifications/delivery`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeliveryDto {
    pub smtp: Option<SmtpDto>,
    pub quiet_hours: Option<QuietHoursDto>,
}

impl From<DeliverySettings> for DeliveryDto {
    fn from(s: DeliverySettings) -> Self {
        Self {
            smtp: s.smtp.map(Into::into),
            quiet_hours: s.quiet_hours.map(Into::into),
        }
    }
}

/// `GET /api/v1/notifications/delivery`.
pub async fn handle(State(state): State<NotificationsState>) -> Result<Json<DeliveryDto>, ApiError> {
    Ok(Json(state.get_delivery.execute().await?.into()))
}
