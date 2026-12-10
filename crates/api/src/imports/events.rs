use std::convert::Infallible;

use axum::extract::{Path, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::{Stream, StreamExt};

use super::{ImportJobDto, ImportsState};
use crate::error::ApiError;

/// `GET /api/v1/imports/{id}/events`: a `job` event with the current state,
/// one per change, and the stream ends after the final state.
pub async fn handle(
    State(state): State<ImportsState>,
    Path(id): Path<i64>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let jobs = state.watch.execute(id).await?;
    let events = jobs.map(|job| {
        let event = Event::default()
            .event("job")
            .json_data(ImportJobDto::from(job))
            .unwrap_or_else(|_| Event::default().event("error"));
        Ok(event)
    });
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}
