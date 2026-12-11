//! Use case: the names and addresses this server answers to, so the UI can rewrite saved
//! addresses of this server to the one the browser is using right now.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::system::{AddressProbe, ServerAddresses};
use lar_domain::tailscale::{TailscaleClient, TailscaleState};

/// How long an answer is reused; addresses change rarely (DHCP renewals, Tailscale up/down).
const TTL: Duration = Duration::from_secs(60);

type Cached = Option<(SystemTime, ServerAddresses)>;

/// Use case: list the server's names and IPs, cached for 60 seconds.
#[derive(Clone)]
pub struct GetServerAddresses {
    probe: Arc<dyn AddressProbe>,
    tailscale: Arc<dyn TailscaleClient>,
    clock: Arc<dyn Clock>,
    cache: Arc<Mutex<Cached>>,
}

impl std::fmt::Debug for GetServerAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetServerAddresses").finish_non_exhaustive()
    }
}

impl GetServerAddresses {
    /// `tailscale` gives the MagicDNS name while Tailscale is connected.
    pub fn new(
        probe: Arc<dyn AddressProbe>,
        tailscale: Arc<dyn TailscaleClient>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            probe,
            tailscale,
            clock,
            cache: Arc::default(),
        }
    }

    /// The cached answer while fresh, else a new reading. Two callers racing past an expired
    /// entry both read the machine; that costs microseconds and needs no lock across `.await`.
    pub async fn execute(&self) -> Result<ServerAddresses, DomainError> {
        let now = self.clock.now();
        if let Some(hit) = self.fresh(now) {
            return Ok(hit);
        }
        let hostname = self.probe.hostname().await?;
        let ips = self.probe.interface_ips().await?;
        let magic_dns = self.magic_dns().await;
        let addresses = ServerAddresses::new(&hostname, ips, magic_dns.as_deref());
        *self.lock() = Some((now, addresses.clone()));
        Ok(addresses)
    }

    fn fresh(&self, now: SystemTime) -> Option<ServerAddresses> {
        let cached = self.lock();
        let (at, addresses) = cached.as_ref()?;
        // A clock moved backwards counts as expired.
        let age = now.duration_since(*at).ok()?;
        (age < TTL).then(|| addresses.clone())
    }

    /// The `*.ts.net` name while connected. Tailscale missing or failing only drops the name:
    /// the LAN addresses still matter.
    async fn magic_dns(&self) -> Option<String> {
        match self.tailscale.status().await {
            Ok(s) if s.state == TailscaleState::Running => s.dns_name,
            Ok(_) => None,
            Err(e) => {
                tracing::debug!(error = %e, "tailscale status unavailable for server addresses");
                None
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Cached> {
        // The guarded value is replaced whole, so a poisoned lock still holds a valid entry.
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_trait::async_trait;

    use super::*;
    use crate::tailscale::fake::FakeClient;

    #[derive(Default)]
    struct Probe {
        reads: AtomicUsize,
    }

    #[async_trait]
    impl AddressProbe for Probe {
        async fn hostname(&self) -> Result<String, DomainError> {
            Ok("larpi".into())
        }
        async fn interface_ips(&self) -> Result<Vec<IpAddr>, DomainError> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(["127.0.0.1", "192.168.8.181", "100.101.102.103"]
                .iter()
                .map(|s| s.parse().unwrap())
                .collect())
        }
    }

    struct At(Mutex<SystemTime>);

    impl Clock for At {
        fn now(&self) -> SystemTime {
            *self.0.lock().unwrap()
        }
    }

    fn running() -> FakeClient {
        let client = FakeClient::new(TailscaleState::Running);
        client.status.lock().unwrap().dns_name = Some("larpi.tail1.ts.net".into());
        client
    }

    #[tokio::test]
    async fn joins_host_name_interfaces_and_magic_dns() {
        let probe = Arc::new(Probe::default());
        let clock = Arc::new(At(Mutex::new(SystemTime::UNIX_EPOCH)));
        let got = GetServerAddresses::new(probe, Arc::new(running()), clock)
            .execute()
            .await
            .unwrap();
        assert_eq!(got.names, ["larpi", "larpi.local", "larpi.tail1.ts.net"]);
        assert_eq!(got.ips.len(), 2, "loopback is dropped");
    }

    #[tokio::test]
    async fn no_magic_dns_name_unless_tailscale_runs() {
        let client = running();
        client.status.lock().unwrap().state = TailscaleState::Stopped;
        let clock = Arc::new(At(Mutex::new(SystemTime::UNIX_EPOCH)));
        let got = GetServerAddresses::new(Arc::new(Probe::default()), Arc::new(client), clock)
            .execute()
            .await
            .unwrap();
        assert_eq!(got.names, ["larpi", "larpi.local"]);
    }

    #[tokio::test]
    async fn reuses_the_answer_for_a_minute() {
        let probe = Arc::new(Probe::default());
        let clock = Arc::new(At(Mutex::new(SystemTime::UNIX_EPOCH)));
        let use_case = GetServerAddresses::new(probe.clone(), Arc::new(running()), clock.clone());
        use_case.execute().await.unwrap();
        *clock.0.lock().unwrap() += Duration::from_secs(59);
        use_case.execute().await.unwrap();
        assert_eq!(probe.reads.load(Ordering::SeqCst), 1);
        *clock.0.lock().unwrap() += Duration::from_secs(1);
        use_case.execute().await.unwrap();
        assert_eq!(probe.reads.load(Ordering::SeqCst), 2);
    }
}
