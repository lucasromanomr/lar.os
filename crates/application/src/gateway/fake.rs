use std::sync::{
    Mutex,
    atomic::{AtomicI64, Ordering},
};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::gateway::{Hostname, NewRoute, Route, RouteChange, RouteId, RouteRepository};

/// In-memory routes for use-case tests.
#[derive(Debug, Default)]
pub struct FakeRoutes {
    routes: Mutex<Vec<Route>>,
    next_id: AtomicI64,
    pub fail_delete: Mutex<Option<RouteId>>,
}

impl FakeRoutes {
    pub fn all(&self) -> Vec<Route> {
        self.routes.lock().unwrap().clone()
    }
}

#[async_trait]
impl RouteRepository for FakeRoutes {
    async fn list(&self) -> Result<Vec<Route>, DomainError> {
        Ok(self.all())
    }

    async fn find_enabled(&self, hostname: &Hostname) -> Result<Option<Route>, DomainError> {
        Ok(self
            .all()
            .into_iter()
            .find(|r| r.enabled && &r.hostname == hostname))
    }

    async fn insert(&self, new: NewRoute) -> Result<Route, DomainError> {
        let mut routes = self.routes.lock().unwrap();
        if routes.iter().any(|r| r.hostname == new.hostname) {
            return Err(DomainError::Conflict("taken".into()));
        }
        let route = Route {
            id: self.next_id.fetch_add(1, Ordering::Relaxed) + 1,
            hostname: new.hostname,
            target: new.target,
            gate: new.gate,
            app_id: new.app_id,
            enabled: true,
        };
        routes.push(route.clone());
        Ok(route)
    }

    async fn update(&self, id: RouteId, change: RouteChange) -> Result<Route, DomainError> {
        let mut routes = self.routes.lock().unwrap();
        let route = routes
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| DomainError::NotFound("route".into()))?;
        if let Some(t) = change.target {
            route.target = t;
        }
        if let Some(g) = change.gate {
            route.gate = g;
        }
        if let Some(e) = change.enabled {
            route.enabled = e;
        }
        Ok(route.clone())
    }

    async fn delete(&self, id: RouteId) -> Result<(), DomainError> {
        if *self.fail_delete.lock().unwrap() == Some(id) {
            return Err(DomainError::Unavailable("route store"));
        }
        let mut routes = self.routes.lock().unwrap();
        let before = routes.len();
        routes.retain(|r| r.id != id);
        if routes.len() == before {
            return Err(DomainError::NotFound("route".into()));
        }
        Ok(())
    }
}

pub fn new_route(host: &str) -> NewRoute {
    NewRoute {
        hostname: Hostname::parse(host).unwrap(),
        target: lar_domain::gateway::Upstream::parse("http://127.0.0.1:8096").unwrap(),
        gate: true,
        app_id: None,
    }
}
