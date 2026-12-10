use axum::Json;
use axum::extract::State;
use lar_domain::DomainError;
use lar_domain::power::{PowerAction, PowerSchedule, Repeat, TimeOfDay, parse_weekday};
use serde::Deserialize;
use ts_rs::TS;

use super::{PowerActionDto, PowerState, ScheduleDto};
use crate::error::ApiError;

/// Body of `PUT /api/v1/power/schedule`: the whole schedule.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScheduleInputDto {
    pub enabled: bool,
    #[ts(as = "PowerActionDto")]
    pub action: String,
    #[ts(type = "\"daily\" | \"weekly\"")]
    pub repeat: String,
    /// Required when `repeat` is `weekly`; ignored for `daily`.
    #[serde(default)]
    #[ts(optional)]
    pub weekday: Option<String>,
    /// `HH:MM`, 24 hours, server local time.
    pub time: String,
}

impl TryFrom<ScheduleInputDto> for PowerSchedule {
    type Error = DomainError;

    fn try_from(dto: ScheduleInputDto) -> Result<Self, DomainError> {
        let repeat = match dto.repeat.as_str() {
            "daily" => Repeat::Daily,
            "weekly" => {
                let day = dto
                    .weekday
                    .as_deref()
                    .ok_or_else(|| DomainError::Invalid("a weekly schedule needs a weekday".into()))?;
                Repeat::Weekly(parse_weekday(day)?)
            }
            other => {
                return Err(DomainError::Invalid(format!(
                    "{other:?} is not a repeat (daily or weekly)"
                )));
            }
        };
        Ok(Self {
            enabled: dto.enabled,
            action: PowerAction::parse(&dto.action)?,
            repeat,
            time: TimeOfDay::parse(&dto.time)?,
        })
    }
}

/// `PUT /api/v1/power/schedule`, answering with the saved schedule and its next run.
pub async fn handle(
    State(state): State<PowerState>,
    Json(dto): Json<ScheduleInputDto>,
) -> Result<Json<ScheduleDto>, ApiError> {
    let schedule = PowerSchedule::try_from(dto)?;
    // Saved to the end even if the client goes away.
    let update = state.update_schedule;
    let view = tokio::spawn(async move { update.execute(schedule).await })
        .await
        .map_err(|e| DomainError::external("power schedule update", e))??;
    Ok(Json(view.into()))
}
