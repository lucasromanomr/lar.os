use std::convert::Infallible;

use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::{Stream, StreamExt};
use lar_domain::apps::AppEvent;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobDto;

/// Data of an `app` event: a container of an app changed.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContainerEventDto {
    pub app_id: String,
    /// Docker's word for it: `start`, `die`, `health_status: healthy`...
    pub action: String,
}

/// `GET /api/v1/apps/events`: server-sent events from now on. A `job` event
/// carries a [`JobDto`] each time a job moves; an `app` event a
/// [`ContainerEventDto`]. A slow reader skips events and should reload lists.
pub async fn handle(State(state): State<AppJobsState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let events = state.events.subscribe().map(|event| {
        let sse = match event {
            AppEvent::Job(job) => Event::default().event("job").json_data(JobDto::from(job)),
            AppEvent::Container { app_id, action } => {
                Event::default().event("app").json_data(ContainerEventDto {
                    app_id: app_id.to_string(),
                    action,
                })
            }
        };
        Ok(sse.unwrap_or_else(|_| Event::default().comment("unreadable event")))
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}
