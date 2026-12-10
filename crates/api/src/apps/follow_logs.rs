use std::convert::Infallible;

use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::{Stream, StreamExt};

use super::AppsState;
use super::container_logs::TailQuery;
use crate::error::ApiError;

/// `GET /api/v1/apps/containers/{id}/logs/stream`: a `line` event per log line,
/// the last `tail` first. Ends with an `error` event if Docker drops the stream.
pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
    Query(q): Query<TailQuery>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let lines = state.follow_logs.execute(&id, q.tail()?).await?;
    let events = lines.scan(false, |failed, line| {
        if *failed {
            return std::future::ready(None);
        }
        let event = match line {
            Ok(line) => Event::default().event("line").data(line),
            Err(e) => {
                *failed = true;
                tracing::warn!(error = %e, "log stream broke");
                Event::default().event("error").data("the log stream stopped")
            }
        };
        std::future::ready(Some(Ok(event)))
    });
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}
