//! A container command is sent once. Wait for Docker's project listing to reflect it.

use std::time::Duration;

use bollard::models::{ContainerSummary, ContainerSummaryStateEnum as State};
use lar_domain::DomainError;
use lar_domain::apps::{ComposeProject, ContainerAction};
use tokio::time::{sleep, timeout};

use super::BollardEngine;

fn confirmed(
    rows: &[ContainerSummary],
    ids: &[String],
    action: ContainerAction,
) -> Result<bool, DomainError> {
    if ids.is_empty()
        || rows.len() != ids.len()
        || ids
            .iter()
            .any(|id| !rows.iter().any(|row| row.id.as_ref() == Some(id)))
    {
        return Err(DomainError::Unavailable("docker_project_changed"));
    }
    Ok(rows.iter().all(|row| match action {
        ContainerAction::Stop => matches!(row.state, Some(State::EXITED | State::STOPPED)),
        ContainerAction::Start | ContainerAction::Restart => row.state == Some(State::RUNNING),
    }))
}

pub(super) async fn confirm(
    engine: &BollardEngine,
    project: &ComposeProject,
    ids: &[String],
    action: ContainerAction,
) -> Result<(), DomainError> {
    let check = async {
        loop {
            let rows = engine.project_containers(project).await?;
            if confirmed(&rows, ids, action)? {
                return Ok(());
            }
            sleep(Duration::from_millis(100)).await;
        }
    };
    timeout(Duration::from_secs(5), check)
        .await
        .map_err(|_| DomainError::Unavailable("docker_project_transition"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, state: State) -> ContainerSummary {
        ContainerSummary {
            id: Some(name.into()),
            state: Some(state),
            ..Default::default()
        }
    }

    #[test]
    fn waits_for_every_container_and_rejects_replacements() {
        let ids = vec!["a".to_string(), "b".to_string()];
        let stop = ContainerAction::Stop;
        let mut rows = [row("b", State::STOPPING), row("a", State::EXITED)];
        assert!(!confirmed(&rows, &ids, stop).unwrap());
        rows[0].state = Some(State::STOPPED);
        assert!(confirmed(&rows, &ids, stop).unwrap());
        rows[0].state = Some(State::RUNNING);
        assert!(!confirmed(&rows, &ids, ContainerAction::Start).unwrap());
        rows[1].state = Some(State::RUNNING);
        assert!(confirmed(&rows, &ids, ContainerAction::Start).unwrap());
        rows[1].id = Some("replacement".into());
        assert!(confirmed(&rows, &ids, ContainerAction::Start).is_err());
        assert!(confirmed(&[], &ids, stop).is_err());
    }
}
