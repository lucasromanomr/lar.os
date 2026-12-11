use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::DomainError;
use lar_domain::network::{DnsChoice, DnsProbe, DnsProvider, DnsSettings};

use super::{DnsStatus, GetDns};

/// Use case: choose the machine's DNS servers.
///
/// Safety: a wrong server would leave the server unable to find any name (app
/// updates, the Store, certificates), so every server is asked a question
/// first and nothing is written unless they answer. A custom list needs every
/// server to answer; a preset needs one, since its IPv6 server cannot answer on
/// a network without IPv6. Going back to the router's servers is never refused.
/// One change at a time; a second one meanwhile is a `Conflict`.
#[derive(Clone)]
pub struct SetDns {
    settings: Arc<dyn DnsSettings>,
    probe: Arc<dyn DnsProbe>,
    busy: Arc<AtomicBool>,
}

opaque_debug!(SetDns);

impl SetDns {
    pub fn new(settings: Arc<dyn DnsSettings>, probe: Arc<dyn DnsProbe>) -> Self {
        Self {
            settings,
            probe,
            busy: Arc::default(),
        }
    }

    pub async fn execute(&self, choice: DnsChoice) -> Result<DnsStatus, DomainError> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err(DomainError::Conflict("a DNS change is already running".into()));
        }
        let result = self.apply(&choice).await;
        self.busy.store(false, Ordering::Release);
        result?;
        tracing::info!(provider = ?choice.provider(), servers = ?choice.servers(), "dns servers changed");
        GetDns::new(self.settings.clone()).execute().await
    }

    async fn apply(&self, choice: &DnsChoice) -> Result<(), DomainError> {
        let mut silent = Vec::new();
        for &server in choice.servers() {
            if !self.probe.answers(server).await {
                silent.push(server);
            }
        }
        let every_one_needed = choice.provider() == DnsProvider::Custom;
        let refused = if every_one_needed {
            silent.first()
        } else {
            (silent.len() == choice.servers().len())
                .then(|| silent.first())
                .flatten()
        };
        if let Some(server) = refused {
            return Err(DomainError::conflict(
                "dns_server_not_answering",
                format!("{server} does not answer DNS questions; nothing was changed"),
            )
            .with("server", server));
        }
        self.settings.write(choice.servers()).await
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use lar_domain::network::{CLOUDFLARE_DNS, DnsState};

    use super::super::dns_fakes::{FakeDns, FakeProbe};
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn set(dns: &Arc<FakeDns>, silent: &[IpAddr]) -> SetDns {
        SetDns::new(dns.clone(), Arc::new(FakeProbe(silent.to_vec())))
    }

    #[tokio::test]
    async fn writes_answering_servers_and_reads_back() {
        let dns = Arc::new(FakeDns::default());
        let custom = DnsChoice::new(DnsProvider::Custom, &[ip("192.168.8.2")]).unwrap();
        let status = set(&dns, &[]).execute(custom.clone()).await.unwrap();
        assert_eq!(status.choice, custom);
        assert_eq!(dns.state.lock().unwrap().configured, [ip("192.168.8.2")]);
    }

    #[tokio::test]
    async fn refuses_a_silent_custom_server_and_changes_nothing() {
        let dns = Arc::new(FakeDns::default());
        let custom = DnsChoice::new(DnsProvider::Custom, &[ip("9.9.9.9"), ip("192.168.8.9")]).unwrap();
        let e = set(&dns, &[ip("192.168.8.9")]).execute(custom).await.unwrap_err();
        assert_eq!(e.code(), Some("dns_server_not_answering"));
        assert_eq!(*dns.state.lock().unwrap(), DnsState::default());
    }

    #[tokio::test]
    async fn a_preset_needs_one_answer_and_the_router_none() {
        let dns = Arc::new(FakeDns::default());
        let cloudflare = DnsChoice::new(DnsProvider::Cloudflare, &[]).unwrap();
        set(&dns, &CLOUDFLARE_DNS[1..])
            .execute(cloudflare.clone())
            .await
            .unwrap();
        let e = set(&dns, &CLOUDFLARE_DNS).execute(cloudflare).await.unwrap_err();
        assert_eq!(e.code(), Some("dns_server_not_answering"));
        let router = DnsChoice::new(DnsProvider::Router, &[]).unwrap();
        let status = set(&dns, &CLOUDFLARE_DNS).execute(router).await.unwrap();
        assert_eq!(status.choice.provider(), DnsProvider::Router);
    }
}
