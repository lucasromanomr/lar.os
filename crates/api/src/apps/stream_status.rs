use std::convert::Infallible;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::{Stream, stream};
use tokio::time::MissedTickBehavior;

use super::{AppStatusDto, AppsState, InstallStatusDto};
use crate::error::ApiError;

const PERIOD: Duration = Duration::from_secs(1);

/// `GET /api/v1/apps/{id}/status/stream`: a `status` event now and on every
/// change, ending after `ready` or `failed`. 404 when the app is unknown.
pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let first: AppStatusDto = state.status.execute(&id).await?.into();
    let mut ticks = tokio::time::interval(PERIOD);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // State: last status sent (None before the first), and whether the stream is over.
    let events = stream::unfold(
        (state, id, ticks, Some(first), None::<AppStatusDto>),
        |s| async move {
            let (state, id, mut ticks, mut next, mut last) = s;
            loop {
                if last
                    .as_ref()
                    .is_some_and(|l| matches!(l.status, InstallStatusDto::Ready | InstallStatusDto::Failed))
                {
                    return None;
                }
                let current = match next.take() {
                    Some(current) => current,
                    None => {
                        ticks.tick().await;
                        match state.status.execute(&id).await {
                            Ok(record) => record.into(),
                            // The app was removed meanwhile: nothing more to follow.
                            Err(_) => return None,
                        }
                    }
                };
                if last.as_ref() == Some(&current) {
                    continue;
                }
                let event = Event::default()
                    .event("status")
                    .json_data(&current)
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "status encode failed");
                        Event::default().comment("status unavailable")
                    });
                last = Some(current);
                return Some((Ok(event), (state, id, ticks, next, last)));
            }
        },
    );
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}
