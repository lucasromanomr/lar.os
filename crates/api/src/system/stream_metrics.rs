use std::convert::Infallible;
use std::time::Duration;

use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::Stream;
use futures_util::{StreamExt as _, stream};
use tokio::time::MissedTickBehavior;

use super::SystemState;
use super::get_metrics::SystemMetricsDto;

const PERIOD: Duration = Duration::from_secs(2);

/// `GET /api/v1/system/stream`: a `metrics` event now and every 2 s after.
/// Sampling lives inside the response stream, so it stops when the client leaves;
/// the stream also ends on server shutdown so graceful shutdown is not held open.
pub async fn handle(State(state): State<SystemState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let shutdown = state.shutdown.clone().cancelled_owned();
    let mut ticks = tokio::time::interval(PERIOD);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let events = stream::unfold((state, ticks), |(state, mut ticks)| async move {
        ticks.tick().await;
        let event = next_event(&state).await;
        Some((Ok(event), (state, ticks)))
    })
    .take_until(shutdown);
    Sse::new(events).keep_alive(KeepAlive::default())
}

async fn next_event(state: &SystemState) -> Event {
    let sample = match state.get_metrics.execute().await {
        Ok(m) => Event::default()
            .event("metrics")
            .json_data(SystemMetricsDto::from(m)),
        Err(e) => {
            tracing::warn!(error = %e, "metrics sample failed");
            return Event::default().comment("metrics unavailable");
        }
    };
    sample.unwrap_or_else(|e| {
        tracing::warn!(error = %e, "metrics encode failed");
        Event::default().comment("metrics unavailable")
    })
}
