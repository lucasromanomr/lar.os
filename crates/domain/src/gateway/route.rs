use super::{Hostname, Upstream};

pub type RouteId = i64;

/// One host name served by an app behind the gateway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub id: RouteId,
    pub hostname: Hostname,
    pub target: Upstream,
    /// Ask for the LarOS sign-in before reaching the app.
    pub gate: bool,
    /// The installed app that owns this route, if the store created it.
    pub app_id: Option<String>,
    pub enabled: bool,
}

/// A route before it is stored.
#[derive(Debug, Clone)]
pub struct NewRoute {
    pub hostname: Hostname,
    pub target: Upstream,
    pub gate: bool,
    pub app_id: Option<String>,
}

/// Fields an existing route may change; `None` keeps the stored value.
#[derive(Debug, Clone, Default)]
pub struct RouteChange {
    pub target: Option<Upstream>,
    pub gate: Option<bool>,
    pub enabled: Option<bool>,
}
