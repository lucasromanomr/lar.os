use std::convert::Infallible;

use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::{Stream, StreamExt, stream};
use lar_application::apps::ListPresence;
use lar_domain::apps::AppEvent;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobDto;
use crate::apps::presence_dto::PresenceEventDto;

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
/// [`ContainerEventDto`]; and after either, a `presence` event a
/// [`PresenceEventDto`] when the app's icon changes. A slow reader skips
/// events and should reload lists.
pub async fn handle(State(state): State<AppJobsState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let presence = state.presence.clone();
    let events = state
        .events
        .subscribe()
        .then(move |event| with_presence(presence.clone(), event))
        .flat_map(|events| stream::iter(events.into_iter().map(Ok)));
    Sse::new(events).keep_alive(KeepAlive::default())
}

/// The event itself, then the presence change it brings, if any.
async fn with_presence(presence: ListPresence, event: AppEvent) -> Vec<Event> {
    let change = match presence.for_event(&event).await {
        Ok(change) => change,
        Err(e) => {
            tracing::debug!(error = %e, "presence after an app event");
            None
        }
    };
    let first = match event {
        AppEvent::Job(job) => Event::default().event("job").json_data(JobDto::from(job)),
        AppEvent::Container { app_id, action } => {
            Event::default().event("app").json_data(ContainerEventDto {
                app_id: app_id.to_string(),
                action,
            })
        }
    };
    let second = change.map(|c| {
        Event::default()
            .event("presence")
            .json_data(PresenceEventDto::from(c))
    });
    [Some(first), second]
        .into_iter()
        .flatten()
        .map(|e| e.unwrap_or_else(|_| Event::default().comment("unreadable event")))
        .collect()
}
