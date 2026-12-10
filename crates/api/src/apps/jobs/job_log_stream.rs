//! `GET /api/v1/apps/jobs/{id}/log/stream`: a job's log, live.

use std::convert::Infallible;

use axum::extract::{Path, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::{Stream, StreamExt, stream};

use super::AppJobsState;
use super::dto::JobDto;
use super::job_log::{JobLogLineDto, job_id};
use crate::error::ApiError;

/// Server-sent events: a `line` event ([`JobLogLineDto`]) for every kept line,
/// then for each new one; when the job ends, a `done` event with the final
/// [`JobDto`], and the stream closes. 404 `not_found` for an unknown job.
/// Closing the connection stops the reading.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let id = job_id(&id)?;
    let lines = state.follow_log.execute(id)?.map(|line| {
        Event::default()
            .event("line")
            .json_data(JobLogLineDto::from(line))
            .unwrap_or_else(|_| Event::default().comment("unreadable line"))
    });
    let follow = state.follow_log.clone();
    let done = stream::once(async move {
        follow
            .job(id)
            .and_then(|job| Event::default().event("done").json_data(JobDto::from(job)).ok())
            .unwrap_or_else(|| Event::default().event("done").data("null"))
    });
    Ok(Sse::new(lines.chain(done).map(Ok)).keep_alive(KeepAlive::default()))
}
