use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::{RouteId, RouteRepository};

/// Use case: stop serving a host name and forget the route.
#[derive(Clone)]
pub struct DeleteRoute {
    routes: Arc<dyn RouteRepository>,
}

impl std::fmt::Debug for DeleteRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteRoute").finish_non_exhaustive()
    }
}

impl DeleteRoute {
    pub fn new(routes: Arc<dyn RouteRepository>) -> Self {
        Self { routes }
    }

    pub async fn execute(&self, id: RouteId) -> Result<(), DomainError> {
        self.routes.delete(id).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeRoutes, new_route};
    use super::*;

    #[tokio::test]
    async fn missing_route_is_not_found() {
        let fake = Arc::new(FakeRoutes::default());
        assert!(matches!(
            DeleteRoute::new(fake.clone()).execute(9).await,
            Err(DomainError::NotFound(_))
        ));
        let id = fake.insert(new_route("app.example.com")).await.unwrap().id;
        DeleteRoute::new(fake.clone()).execute(id).await.unwrap();
        assert!(fake.all().is_empty());
    }
}
