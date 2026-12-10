use std::sync::Arc;

use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::apps::{AppEvent, AppEvents, ComposeProject, ContainerEvents, EventStream};

/// Use case: the live feed of app events, and the bridge that feeds Docker's
/// container events into it.
#[derive(Clone)]
pub struct WatchAppEvents {
    events: Arc<dyn AppEvents>,
    docker: Arc<dyn ContainerEvents>,
}

impl std::fmt::Debug for WatchAppEvents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WatchAppEvents").finish_non_exhaustive()
    }
}

impl WatchAppEvents {
    pub fn new(events: Arc<dyn AppEvents>, docker: Arc<dyn ContainerEvents>) -> Self {
        Self { events, docker }
    }

    /// Events from now on, for one listener.
    pub fn subscribe(&self) -> EventStream<AppEvent> {
        self.events.subscribe()
    }

    /// Forwards container events of the LarOS's apps until Docker's feed ends.
    /// The caller restarts it (with a pause) and stops it on shutdown.
    pub async fn forward_docker_events(&self) -> Result<(), DomainError> {
        let mut feed = self.docker.container_events().await?;
        while let Some(event) = feed.next().await {
            if let Some(app_id) = ComposeProject::app_of(&event.project) {
                self.events.publish(AppEvent::Container {
                    app_id,
                    action: event.action,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use futures_util::stream;
    use lar_domain::apps::{AppId, ContainerEvent};

    use super::super::fakes::Events;
    use super::*;

    struct Docker;

    #[async_trait::async_trait]
    impl ContainerEvents for Docker {
        async fn container_events(&self) -> Result<EventStream<ContainerEvent>, DomainError> {
            let ev = |project: &str| ContainerEvent {
                project: project.into(),
                action: "die".into(),
            };
            Ok(EventStream::new(stream::iter([
                ev("lar-web"),
                ev("someone-else"),
            ])))
        }
    }

    #[tokio::test]
    async fn forwards_only_lar_projects() {
        let events = Arc::new(Events::default());
        WatchAppEvents::new(events.clone(), Arc::new(Docker))
            .forward_docker_events()
            .await
            .unwrap();
        assert_eq!(
            *events.sent.lock().unwrap(),
            [AppEvent::Container {
                app_id: AppId::parse("web").unwrap(),
                action: "die".into()
            }]
        );
    }
}
