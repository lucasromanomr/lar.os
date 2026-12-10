use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::{Route, RouteChange, RouteId, RouteRepository};

/// Use case: change where a route points, its sign-in gate or whether it is served.
#[derive(Clone)]
pub struct UpdateRoute {
    routes: Arc<dyn RouteRepository>,
}

impl std::fmt::Debug for UpdateRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateRoute").finish_non_exhaustive()
    }
}

impl UpdateRoute {
    pub fn new(routes: Arc<dyn RouteRepository>) -> Self {
        Self { routes }
    }

    pub async fn execute(&self, id: RouteId, change: RouteChange) -> Result<Route, DomainError> {
        self.routes.update(id, change).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeRoutes, new_route};
    use super::*;

    #[tokio::test]
    async fn changes_only_given_fields() {
        let fake = Arc::new(FakeRoutes::default());
        let id = fake.insert(new_route("app.example.com")).await.unwrap().id;
        let change = RouteChange {
            enabled: Some(false),
            ..RouteChange::default()
        };
        let route = UpdateRoute::new(fake).execute(id, change).await.unwrap();
        assert!(!route.enabled);
        assert!(route.gate);
    }
}
