//! Bounded, loopback-only checks of bundled apps after Docker starts.

use std::sync::LazyLock;
use std::time::Duration;

use bollard::models::{ContainerSummary, ContainerSummaryStateEnum, PortSummaryTypeEnum};
use lar_domain::apps::SelectionEndpoint;
use reqwest::{Client, StatusCode, header::LOCATION, redirect::Policy};
use tokio::time::{sleep, timeout};

use super::BollardEngine;
use super::docker_convert::{PROJECT_LABEL, SERVICE_LABEL, label};
use super::docker_storage::local_daemon;
use crate::store::{Readiness, readiness};

const ATTEMPT: Duration = Duration::from_millis(950);
const MAX_WAIT: Duration = Duration::from_secs(40);

// Never reuse a connection after its port has been reassigned to another app.
static HTTP: LazyLock<Option<Client>> = LazyLock::new(|| {
    crate::certificates::install_crypto_provider();
    Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .pool_max_idle_per_host(0)
        .timeout(ATTEMPT)
        .build()
        .ok()
});

fn owns_port(container: &ContainerSummary, endpoint: &SelectionEndpoint, rule: &Readiness) -> bool {
    container.state == Some(ContainerSummaryStateEnum::RUNNING)
        && label(container, PROJECT_LABEL).as_deref() == Some(endpoint.project.as_str())
        && label(container, SERVICE_LABEL).as_deref() == Some(endpoint.service.as_str())
        && container.ports.iter().flatten().any(|p| {
            p.public_port == Some(endpoint.port)
                && p.private_port == rule.target
                && p.typ == Some(PortSummaryTypeEnum::TCP)
                && matches!(p.ip.as_deref(), Some("0.0.0.0" | "127.0.0.1"))
        })
}

async fn page(port: u16, rule: &Readiness) -> bool {
    let Some(client) = HTTP.as_ref() else {
        return false;
    };
    let origin = format!("http://127.0.0.1:{port}");
    let path = rule.path.as_deref().unwrap_or("/");
    let Ok(response) = client.get(format!("{origin}{path}")).send().await else {
        return false;
    };
    if response.status() == StatusCode::OK || (rule.auth && response.status() == StatusCode::UNAUTHORIZED) {
        return true;
    }
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return false;
    }
    let Some(location) = response.headers().get(LOCATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    // Exact relative paths or the same origin. A redirect is never followed.
    rule.redirects.iter().any(|path| {
        location == path
            || path.strip_prefix('/') == Some(location)
            || location == format!(".{path}")
            || location == format!("{origin}{path}")
    })
}

async fn attempt(engine: &BollardEngine, endpoint: &SelectionEndpoint, rule: &Readiness) -> bool {
    let Ok(containers) = engine.project_containers(&endpoint.project).await else {
        return false;
    };
    containers.iter().any(|c| owns_port(c, endpoint, rule)) && page(endpoint.port, rule).await
}

async fn retry<F: Future<Output = bool>>(wait: bool, mut sample: impl FnMut() -> F) -> bool {
    let poll = async {
        loop {
            if timeout(ATTEMPT, sample()).await.unwrap_or(false) {
                return true;
            }
            if !wait {
                return false;
            }
            sleep(Duration::from_secs(1)).await;
        }
    };
    timeout(MAX_WAIT, poll).await.unwrap_or(false)
}

pub(super) async fn check(engine: &BollardEngine, endpoint: &SelectionEndpoint, wait: bool) -> bool {
    if !local_daemon() {
        return false;
    }
    let Some(rule) = readiness(&endpoint.service) else {
        return false;
    };
    retry(wait, || attempt(engine, endpoint, rule)).await
}

#[cfg(test)]
mod tests {
    use bollard::models::PortSummary;
    use lar_domain::apps::AppId;
    use std::collections::HashMap;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn container_must_own_the_exact_local_port() {
        let endpoint = SelectionEndpoint {
            project: AppId::parse("laros--kuma").unwrap().project(),
            service: "kuma".into(),
            port: 42301,
        };
        let rule = readiness("kuma").unwrap();
        let mut container = ContainerSummary {
            state: Some(ContainerSummaryStateEnum::RUNNING),
            labels: Some(HashMap::from([
                (PROJECT_LABEL.into(), endpoint.project.to_string()),
                (SERVICE_LABEL.into(), "kuma".into()),
            ])),
            ports: Some(vec![PortSummary {
                ip: Some("0.0.0.0".into()),
                private_port: 3001,
                public_port: Some(42301),
                typ: Some(PortSummaryTypeEnum::TCP),
            }]),
            ..Default::default()
        };
        assert!(owns_port(&container, &endpoint, rule));
        container.ports.as_mut().unwrap()[0].ip = Some("192.0.2.1".into());
        assert!(!owns_port(&container, &endpoint, rule));
        container.ports.as_mut().unwrap()[0].ip = Some("127.0.0.1".into());
        container.ports.as_mut().unwrap()[0].public_port = Some(3001);
        assert!(!owns_port(&container, &endpoint, rule));
        container.ports.as_mut().unwrap()[0].public_port = Some(42301);
        container.labels = None;
        assert!(!owns_port(&container, &endpoint, rule));
    }

    #[tokio::test]
    async fn local_page_accepts_only_success_and_known_redirects() {
        for (status, ready) in [
            ("200 OK", true),
            ("302 Found\r\nLocation: /dashboard", true),
            ("302 Found\r\nLocation: dashboard", true),
            ("401 Unauthorized", false),
            ("302 Found\r\nLocation: //example.com/dashboard", false),
            ("302 Found\r\nLocation: /unknown", false),
            ("503 Service Unavailable", false),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let serve = async {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 1024];
                let size = socket.read(&mut buf).await.unwrap();
                assert!(buf[..size].starts_with(b"GET / HTTP"));
                let response = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n");
                socket.write_all(response.as_bytes()).await.unwrap();
            };
            let (_, got) = tokio::join!(serve, page(port, readiness("kuma").unwrap()));
            assert_eq!(got, ready, "{status}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_start_can_recover_but_retries_are_bounded() {
        let mut calls = 0;
        assert!(
            retry(true, || {
                calls += 1;
                std::future::ready(calls >= 3)
            })
            .await
        );
        assert_eq!(calls, 3);
        let start = tokio::time::Instant::now();
        assert!(!retry(true, || std::future::ready(false)).await);
        assert_eq!(start.elapsed(), MAX_WAIT);
        assert!(!retry(false, || std::future::ready(false)).await);
        assert_eq!(start.elapsed(), MAX_WAIT);
    }
}
