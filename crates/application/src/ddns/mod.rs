//! Dynamic DNS use cases: read, save and remove the setting, and keep the name in step with the
//! public address.

#[cfg(test)]
mod fakes;
mod get_ddns;
mod remove_ddns;
mod save_ddns;
mod sync_ddns;

use std::sync::Arc;

use lar_domain::auth::Clock;
use lar_domain::ddns::{DdnsStore, DdnsUpdater, PublicIp};
use lar_domain::notifications::Notifier;

pub use get_ddns::{DdnsOverview, GetDdns};
pub use remove_ddns::RemoveDdns;
pub use save_ddns::{DdnsInput, SaveDdns};
pub use sync_ddns::SyncDdns;

/// The ports every DDNS use case shares.
#[derive(Clone)]
pub struct DdnsDeps {
    pub store: Arc<dyn DdnsStore>,
    pub public_ip: Arc<dyn PublicIp>,
    pub updater: Arc<dyn DdnsUpdater>,
    pub notifier: Arc<dyn Notifier>,
    pub clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for DdnsDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DdnsDeps").finish_non_exhaustive()
    }
}
