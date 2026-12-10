use futures_util::stream;
use lar_domain::apps::{AppEvent, AppEvents, EventStream};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

/// Events kept for a slow listener before it starts skipping.
const CAPACITY: usize = 256;

/// The app event feed over a Tokio broadcast channel.
#[derive(Debug, Clone)]
pub struct BroadcastAppEvents {
    tx: broadcast::Sender<AppEvent>,
}

impl Default for BroadcastAppEvents {
    fn default() -> Self {
        Self {
            tx: broadcast::channel(CAPACITY).0,
        }
    }
}

impl AppEvents for BroadcastAppEvents {
    fn publish(&self, event: AppEvent) {
        // No listener is not an error: nobody has the UI open.
        let _ = self.tx.send(event);
    }

    fn subscribe(&self) -> EventStream<AppEvent> {
        listen(self.tx.subscribe())
    }
}

/// A receiver as an event stream that skips what it missed when it falls behind.
pub(super) fn listen<T: Clone + Send + 'static>(rx: broadcast::Receiver<T>) -> EventStream<T> {
    EventStream::new(stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(event) => return Some((event, rx)),
                Err(RecvError::Lagged(missed)) => tracing::debug!(missed, "event listener fell behind"),
                Err(RecvError::Closed) => return None,
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;
    use lar_domain::apps::AppId;

    use super::*;

    fn event(n: usize) -> AppEvent {
        AppEvent::Container {
            app_id: AppId::parse("a").unwrap(),
            action: n.to_string(),
        }
    }

    #[tokio::test]
    async fn slow_listeners_skip_instead_of_failing() {
        let events = BroadcastAppEvents::default();
        events.publish(event(0));
        let mut feed = events.subscribe();
        for n in 1..=CAPACITY + 10 {
            events.publish(event(n));
        }
        assert_eq!(feed.next().await, Some(event(11)));
    }
}
