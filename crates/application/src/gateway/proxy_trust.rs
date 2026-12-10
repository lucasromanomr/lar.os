//! Which local proxies the gateway may believe about the real client address.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Shared switch read by the gateway on every request from loopback. The
/// Cloudflare tunnel use cases turn it on while a tunnel is configured; only
/// then is `CF-Connecting-IP` trusted.
#[derive(Debug, Clone, Default)]
pub struct ProxyTrust {
    cloudflare: Arc<AtomicBool>,
}

impl ProxyTrust {
    /// Whether loopback traffic may come from the Cloudflare connector.
    pub fn cloudflare(&self) -> bool {
        self.cloudflare.load(Ordering::Relaxed)
    }

    /// Set by the tunnel use cases.
    pub fn set_cloudflare(&self, on: bool) {
        self.cloudflare.store(on, Ordering::Relaxed);
    }
}
