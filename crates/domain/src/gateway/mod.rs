//! Gateway: the server's front door. Routes requests by host name to installed
//! apps, optionally behind the LarOS sign-in. See `docs/features/gateway.md`.

mod hostname;
mod route;
mod route_repository;
mod upstream;

pub use hostname::Hostname;
pub use route::{NewRoute, Route, RouteChange, RouteId};
pub use route_repository::RouteRepository;
pub use upstream::Upstream;
