use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::{NewRoute, Route, RouteRepository};

/// Use case: serve a new host name from an app.
#[derive(Clone)]
pub struct CreateRoute {
    routes: Arc<dyn RouteRepository>,
}

impl std::fmt::Debug for CreateRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateRoute").finish_non_exhaustive()
    }
}

impl CreateRoute {
    pub fn new(routes: Arc<dyn RouteRepository>) -> Self {
        Self { routes }
    }

    pub async fn execute(&self, mut route: NewRoute) -> Result<Route, DomainError> {
        // An empty app id means "made by hand", same as none.
        route.app_id = route
            .app_id
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty());
        self.routes.insert(route).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeRoutes, new_route};
    use super::*;

    #[tokio::test]
    async fn stores_enabled_and_drops_blank_app_id() {
        let fake = Arc::new(FakeRoutes::default());
        let mut new = new_route("app.example.com");
        new.app_id = Some("  ".into());
        let route = CreateRoute::new(fake.clone()).execute(new).await.unwrap();
        assert!(route.enabled);
        assert_eq!(route.app_id, None);
        assert_eq!(fake.all().len(), 1);
    }

    #[tokio::test]
    async fn duplicate_host_is_a_conflict() {
        let fake = Arc::new(FakeRoutes::default());
        let create = CreateRoute::new(fake);
        create.execute(new_route("app.example.com")).await.unwrap();
        let err = create.execute(new_route("app.example.com")).await;
        assert!(matches!(err, Err(DomainError::Conflict(_))));
    }
}
