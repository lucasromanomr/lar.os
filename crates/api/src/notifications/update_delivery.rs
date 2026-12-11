use axum::Json;
use axum::extract::State;
use lar_application::notifications::SmtpInput;
use lar_domain::notifications::{EmailAddress, QuietHours, SmtpSecurity};
use serde::Deserialize;
use ts_rs::TS;

use super::{DeliveryDto, NotificationsState, QuietHoursDto, detached};
use crate::error::ApiError;

/// The mail server as the settings screen sends it.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SmtpInputDto {
    pub host: String,
    pub port: u16,
    pub security: String,
    #[ts(optional)]
    pub username: Option<String>,
    /// Left out or null keeps the saved password.
    #[ts(optional)]
    pub password: Option<String>,
    pub from: String,
}

/// Body of `PUT /api/v1/notifications/delivery`: null `smtp` removes the mail
/// server, null `quietHours` turns quiet hours off.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeliveryInputDto {
    pub smtp: Option<SmtpInputDto>,
    pub quiet_hours: Option<QuietHoursDto>,
}

/// `PUT /api/v1/notifications/delivery`: answers with the saved settings.
pub async fn handle(
    State(state): State<NotificationsState>,
    Json(dto): Json<DeliveryInputDto>,
) -> Result<Json<DeliveryDto>, ApiError> {
    let smtp = match dto.smtp {
        None => None,
        Some(s) => Some(SmtpInput {
            host: s.host,
            port: s.port,
            security: SmtpSecurity::parse(&s.security)?,
            username: s.username,
            password: s.password,
            from: EmailAddress::parse(&s.from)?,
        }),
    };
    let quiet = dto
        .quiet_hours
        .map(|q| QuietHours::new(q.start, q.end))
        .transpose()?;
    let update = state.update_delivery;
    let saved = detached("delivery settings update", async move {
        update.execute(smtp, quiet).await
    })
    .await?;
    Ok(Json(saved.into()))
}
