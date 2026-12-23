//! In-memory Cloudflare API for publication and app-address tests.

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{DnsRecord, IngressRule, IngressSnapshot, TunnelApi, TunnelToken, Zone};
use lar_domain::gateway::Hostname;

/// Zone `example.com`, an in-memory ingress list and DNS records. A host name
/// in `fail_ingress` makes `add_ingress` fail, to exercise the undo path.
#[derive(Default)]
pub struct FakeApi {
    pub ingress: Mutex<Vec<(String, String)>>,
    pub records: Mutex<Vec<(String, DnsRecord)>>,
    pub fail_ingress: Mutex<Option<String>>,
    pub fail_zones: Mutex<bool>,
    pub fail_dns_create: Mutex<bool>,
    pub fail_dns_delete: Mutex<bool>,
    pub fail_ingress_remove: Mutex<bool>,
    pub fail_after_rewrite: Mutex<bool>,
    pub rewrites_host: Mutex<bool>,
    pub clients: Mutex<Option<usize>>,
}

impl FakeApi {
    pub fn record_names(&self) -> Vec<String> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .map(|(n, _)| n.clone())
            .collect()
    }
}

#[async_trait]
impl TunnelApi for FakeApi {
    async fn zones(&self, _: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        if *self.fail_zones.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        Ok(vec![Zone {
            id: "z1".into(),
            name: "example.com".into(),
        }])
    }
    async fn check_tunnel(&self, _: &ApiToken, _: &TunnelToken) -> Result<(), DomainError> {
        Ok(())
    }
    async fn connections(&self, _: &ApiToken, _: &TunnelToken) -> Result<u32, DomainError> {
        Ok(4)
    }
    async fn connected_clients(&self, _: &ApiToken, _: &TunnelToken) -> Result<usize, DomainError> {
        Ok(self.clients.lock().unwrap().unwrap_or(1))
    }
    async fn add_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError> {
        if self.fail_ingress.lock().unwrap().as_deref() == Some(hostname) {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        let mut ingress = self.ingress.lock().unwrap();
        ingress.retain(|(h, _)| h != hostname);
        ingress.push((hostname.to_owned(), service.to_owned()));
        Ok(())
    }
    async fn remove_ingress(&self, _: &ApiToken, _: &TunnelToken, hostname: &str) -> Result<(), DomainError> {
        self.ingress.lock().unwrap().retain(|(h, _)| h != hostname);
        Ok(())
    }
    async fn ingress(&self, _: &ApiToken, _: &TunnelToken) -> Result<Vec<IngressRule>, DomainError> {
        Ok(self
            .ingress
            .lock()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(position, (host, service))| IngressRule {
                hostname: Some(host.clone()),
                service: service.clone(),
                rewrites_host: *self.rewrites_host.lock().unwrap(),
                snapshot: IngressSnapshot {
                    position,
                    original: service.clone(),
                },
            })
            .collect())
    }
    async fn adopt_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        hostname: &Hostname,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError> {
        let mut rules = self.ingress.lock().unwrap();
        let (host, service) = &mut rules[snapshot.position];
        assert_eq!(host, hostname.as_str());
        assert_eq!(service, &snapshot.original);
        *service = loopback.into();
        if *self.fail_after_rewrite.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        Ok(())
    }

    async fn restore_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError> {
        let mut rules = self.ingress.lock().unwrap();
        let (_, service) = &mut rules[snapshot.position];
        assert!(service == loopback || *service == snapshot.original);
        service.clone_from(&snapshot.original);
        Ok(())
    }
    async fn ensure_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        host: &str,
        service: &str,
    ) -> Result<bool, DomainError> {
        {
            let ingress = self.ingress.lock().unwrap();
            if let Some((_, current)) = ingress.iter().find(|(name, _)| name == host) {
                if current == service {
                    return Ok(false);
                }
                return Err(DomainError::conflict(
                    "app_addresses_ingress_conflict",
                    "wildcard conflict",
                ));
            }
        }
        self.add_ingress(token, tunnel, host, service).await?;
        Ok(true)
    }
    async fn remove_wildcard_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        host: &str,
        service: &str,
    ) -> Result<bool, DomainError> {
        if *self.fail_ingress_remove.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        let mut ingress = self.ingress.lock().unwrap();
        let before = ingress.len();
        ingress.retain(|(name, current)| name != host || current != service);
        Ok(ingress.len() != before)
    }
    async fn find_record(&self, _: &ApiToken, _: &str, name: &str) -> Result<Option<DnsRecord>, DomainError> {
        Ok(self
            .records
            .lock()
            .unwrap()
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, r)| r.clone()))
    }
    async fn create_cname(
        &self,
        _: &ApiToken,
        _: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        if *self.fail_dns_create.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        let mut records = self.records.lock().unwrap();
        let id = format!("r{}", records.len() + 1);
        records.push((
            name.to_owned(),
            DnsRecord {
                id: id.clone(),
                kind: "CNAME".into(),
                proxied: true,
                content: target.to_owned(),
            },
        ));
        Ok(id)
    }
    async fn delete_record(&self, _: &ApiToken, _: &str, record_id: &str) -> Result<(), DomainError> {
        if *self.fail_dns_delete.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        self.records.lock().unwrap().retain(|(_, r)| r.id != record_id);
        Ok(())
    }
}
