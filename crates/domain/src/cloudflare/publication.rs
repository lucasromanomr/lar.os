//! A public name served through the tunnel.

use crate::gateway::{Hostname, RouteId};

/// `hostname` is published through the tunnel. Lar remembers what it created
/// so that unpublishing removes exactly that and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publication {
    pub id: i64,
    pub hostname: Hostname,
    pub zone_id: String,
    /// The `CNAME` Lar created; `None` when one pointing at the tunnel already existed.
    pub dns_record_id: Option<String>,
    /// The gateway route answering for `hostname`; `None` publishes Lar's own UI.
    pub route_id: Option<RouteId>,
    /// Lar created that route for this publication (and deletes it with it).
    pub created_route: bool,
}

/// What a new publication needs stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPublication {
    pub hostname: Hostname,
    pub zone_id: String,
    pub dns_record_id: Option<String>,
    pub route_id: Option<RouteId>,
    pub created_route: bool,
}
