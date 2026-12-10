use std::collections::HashMap;

use async_trait::async_trait;
use bollard::models::EventMessage;
use bollard::query_parameters::EventsOptionsBuilder;
use futures_util::{StreamExt, future};
use lar_domain::DomainError;
use lar_domain::apps::{ContainerEvent, ContainerEvents, EventStream};

use super::BollardEngine;
use super::docker_convert::PROJECT_LABEL;

#[async_trait]
impl ContainerEvents for BollardEngine {
    async fn container_events(&self) -> Result<EventStream<ContainerEvent>, DomainError> {
        let filters = HashMap::from([("type", vec!["container"]), ("label", vec![PROJECT_LABEL])]);
        let options = EventsOptionsBuilder::new().filters(&filters).build();
        let feed = self.docker()?.events(Some(options));
        // The feed ends at the first error (daemon restarted); the caller reconnects.
        let events = feed
            .take_while(|m| future::ready(m.is_ok()))
            .filter_map(|m| future::ready(m.ok().and_then(to_event)));
        Ok(EventStream::new(events))
    }
}

fn to_event(m: EventMessage) -> Option<ContainerEvent> {
    let project = m.actor?.attributes?.remove(PROJECT_LABEL)?;
    Some(ContainerEvent {
        project,
        action: m.action?,
    })
}

#[cfg(test)]
mod tests {
    use bollard::models::EventActor;

    use super::*;

    #[test]
    fn reads_the_project_and_action() {
        let message = |labels: &[(&str, &str)]| EventMessage {
            action: Some("die".into()),
            actor: Some(EventActor {
                id: Some("c1".into()),
                attributes: Some(labels.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()),
            }),
            ..Default::default()
        };
        assert_eq!(
            to_event(message(&[(PROJECT_LABEL, "lar-web")])),
            Some(ContainerEvent {
                project: "lar-web".into(),
                action: "die".into()
            })
        );
        assert_eq!(to_event(message(&[("other", "x")])), None);
    }
}
