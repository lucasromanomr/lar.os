use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::gateway::{Route, RouteRepository};

/// Use case: every stored route, sorted by host name.
#[derive(Clone)]
pub struct ListRoutes {
    routes: Arc<dyn RouteRepository>,
}

impl std::fmt::Debug for ListRoutes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListRoutes").finish_non_exhaustive()
    }
}

impl ListRoutes {
    pub fn new(routes: Arc<dyn RouteRepository>) -> Self {
        Self { routes }
    }

    pub async fn execute(&self) -> Result<Vec<Route>, DomainError> {
        let mut routes = self.routes.list().await?;
        routes.sort_by(|a, b| a.hostname.cmp(&b.hostname));
        Ok(routes)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeRoutes, new_route};
    use super::*;

    #[tokio::test]
    async fn sorts_by_host_name() {
        let fake = Arc::new(FakeRoutes::default());
        fake.insert(new_route("b.example.com")).await.unwrap();
        fake.insert(new_route("a.example.com")).await.unwrap();
        let names: Vec<_> = ListRoutes::new(fake)
            .execute()
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.hostname.to_string())
            .collect();
        assert_eq!(names, ["a.example.com", "b.example.com"]);
    }
}
