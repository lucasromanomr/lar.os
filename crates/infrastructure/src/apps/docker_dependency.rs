//! Coordinate only Docker containers already present in an approved project.

use std::time::Duration;

use bollard::models::{ContainerState, ContainerStateStatusEnum as State, HealthStatusEnum as Health};
use lar_domain::DomainError;
use lar_domain::apps::ComposeProject;
use tokio::time::{sleep, timeout};

use super::BollardEngine;
use super::docker_convert::map_err;

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Ready,
    Start,
    Wait,
    Blocked,
}

fn next(state: &ContainerState, initial: bool) -> Step {
    match state.status {
        Some(State::CREATED | State::EXITED) if initial => Step::Start,
        Some(State::RESTARTING) => Step::Wait,
        Some(State::RUNNING) => match &state.health {
            None => Step::Ready,
            Some(health) if matches!(health.status, Some(Health::NONE | Health::HEALTHY)) => Step::Ready,
            Some(_) => Step::Wait,
        },
        _ => Step::Blocked,
    }
}

async fn sample(
    engine: &BollardEngine,
    project: &ComposeProject,
    initial: bool,
) -> Result<Step, DomainError> {
    let docker = engine.docker()?;
    let containers = engine.project_containers(project).await?;
    if containers.is_empty() {
        return Ok(Step::Blocked);
    }
    let mut result = Step::Ready;
    for container in containers {
        let Some(id) = container.id else {
            return Ok(Step::Blocked);
        };
        let Some(state) = docker.inspect_container(&id, None).await.map_err(map_err)?.state else {
            return Ok(Step::Blocked);
        };
        match next(&state, initial) {
            Step::Ready => {}
            Step::Wait => result = Step::Wait,
            Step::Blocked => return Ok(Step::Blocked),
            Step::Start => {
                docker.start_container(&id, None).await.map_err(map_err)?;
                result = Step::Wait;
            }
        }
    }
    Ok(result)
}

async fn wait<F: Future<Output = Result<Step, DomainError>>>(
    remaining: Duration,
    mut check: impl FnMut(bool) -> F,
) -> Result<bool, DomainError> {
    let poll = async {
        let mut first = true;
        loop {
            match check(first).await? {
                Step::Ready => return Ok(true),
                Step::Blocked | Step::Start => return Err(DomainError::Unavailable("dependency")),
                Step::Wait => {}
            }
            first = false;
            sleep(Duration::from_secs(1)).await;
        }
    };
    timeout(remaining, poll).await.unwrap_or(Ok(false))
}

pub(super) async fn prepare(
    engine: &BollardEngine,
    project: &ComposeProject,
    remaining: Duration,
) -> Result<bool, DomainError> {
    wait(remaining, |first| sample(engine, project, first)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_docker_restarts_and_requires_health_when_available() {
        let mut state = ContainerState::default();
        for (status, step) in [
            (State::PAUSED, Step::Blocked),
            (State::RESTARTING, Step::Wait),
            (State::RUNNING, Step::Ready),
            (State::EXITED, Step::Start),
        ] {
            state.status = Some(status);
            assert_eq!(next(&state, true), step);
        }
        assert_eq!(next(&state, false), Step::Blocked);
        state.status = Some(State::RUNNING);
        state.health = Some(Default::default());
        for (health, step) in [
            (Health::STARTING, Step::Wait),
            (Health::UNHEALTHY, Step::Wait),
            (Health::HEALTHY, Step::Ready),
        ] {
            state.health.as_mut().unwrap().status = Some(health);
            assert_eq!(next(&state, false), step);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_database_can_recover_and_has_a_deadline() {
        let mut initial = Vec::new();
        let ready = wait(Duration::from_secs(5), |first| {
            initial.push(first);
            std::future::ready(Ok(if initial.len() == 3 {
                Step::Ready
            } else {
                Step::Wait
            }))
        })
        .await
        .unwrap();
        assert!(ready);
        assert_eq!(initial, [true, false, false]);
        let start = tokio::time::Instant::now();
        let limit = Duration::from_secs(2);
        assert!(!wait(limit, |_| std::future::ready(Ok(Step::Wait))).await.unwrap());
        assert_eq!(start.elapsed(), limit);
    }
}
