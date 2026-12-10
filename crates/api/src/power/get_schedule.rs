use axum::Json;
use axum::extract::State;
use lar_application::power::ScheduleView;
use lar_domain::power::{Repeat, weekday_name};
use serde::Serialize;
use ts_rs::TS;

use super::{PowerActionDto, PowerState, unix_rfc3339};
use crate::error::ApiError;

/// The power schedule with its next run.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScheduleDto {
    pub enabled: bool,
    #[ts(as = "PowerActionDto")]
    pub action: String,
    #[ts(type = "\"daily\" | \"weekly\"")]
    pub repeat: String,
    /// Lowercase English day name for weekly schedules, `null` for daily ones.
    pub weekday: Option<String>,
    /// `HH:MM`, server local time.
    pub time: String,
    /// RFC 3339 UTC; `null` when disabled.
    pub next_run: Option<String>,
    /// Seconds east of UTC used for `nextRun`.
    pub utc_offset: i32,
}

impl From<ScheduleView> for ScheduleDto {
    fn from(v: ScheduleView) -> Self {
        let s = v.schedule;
        let (repeat, weekday) = match s.repeat {
            Repeat::Daily => ("daily", None),
            Repeat::Weekly(day) => ("weekly", Some(weekday_name(day).to_owned())),
        };
        Self {
            enabled: s.enabled,
            action: s.action.as_str().to_owned(),
            repeat: repeat.to_owned(),
            weekday,
            time: s.time.to_string(),
            next_run: v.next_run.map(|t| unix_rfc3339(t.unix_timestamp())),
            utc_offset: v.utc_offset.whole_seconds(),
        }
    }
}

/// `GET /api/v1/power/schedule`.
pub async fn handle(State(state): State<PowerState>) -> Result<Json<ScheduleDto>, ApiError> {
    Ok(Json(state.get_schedule.execute().await?.into()))
}
