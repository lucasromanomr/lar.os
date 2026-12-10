use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::{Hostname, Route, RouteRepository};

/// Use case: which app answers a request for this host, if any. Runs on every request.
#[derive(Clone)]
pub struct ResolveRoute {
    routes: Arc<dyn RouteRepository>,
}

impl std::fmt::Debug for ResolveRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolveRoute").finish_non_exhaustive()
    }
}

impl ResolveRoute {
    pub fn new(routes: Arc<dyn RouteRepository>) -> Self {
        Self { routes }
    }

    /// `host` is the raw `Host` header; IPs, `localhost` and bad names never match.
    pub async fn execute(&self, host: &str) -> Result<Option<Route>, DomainError> {
        match Hostname::from_request_host(host) {
            Some(name) => self.routes.find_enabled(&name).await,
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeRoutes, new_route};
    use super::*;
    use lar_domain::gateway::RouteChange;

    #[tokio::test]
    async fn matches_enabled_routes_by_host_ignoring_case_and_port() {
        let fake = Arc::new(FakeRoutes::default());
        let id = fake.insert(new_route("app.example.com")).await.unwrap().id;
        let resolve = ResolveRoute::new(fake.clone());
        assert!(resolve.execute("APP.example.com:443").await.unwrap().is_some());
        assert!(resolve.execute("other.example.com").await.unwrap().is_none());
        assert!(resolve.execute("192.168.0.2:3000").await.unwrap().is_none());
        fake.update(
            id,
            RouteChange {
                enabled: Some(false),
                ..RouteChange::default()
            },
        )
        .await
        .unwrap();
        assert!(resolve.execute("app.example.com").await.unwrap().is_none());
    }
}
