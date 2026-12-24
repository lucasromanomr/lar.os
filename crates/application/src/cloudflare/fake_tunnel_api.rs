//! In-memory Cloudflare API for publication and app-address tests.

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    CloudflareDisplayName, DnsRecord, IngressRule, IngressSnapshot, NewIngress, TunnelApi, TunnelDetails,
    TunnelToken, Zone,
};
use lar_domain::gateway::Hostname;

/// In-memory API for the `example.com` zone.
#[derive(Default)]
pub struct FakeApi {
    pub ingress: Mutex<Vec<(String, String)>>,
    pub records: Mutex<Vec<(String, DnsRecord)>>,
    pub fail_ingress: Mutex<Option<String>>,
    pub fail_zones: Mutex<bool>,
    pub fail_details: Mutex<bool>,
    pub fail_dns_create: Mutex<bool>,
    pub fail_dns_name: Mutex<Option<String>>,
    pub zones: Mutex<Option<Vec<Zone>>>,
    pub fail_dns_delete: Mutex<bool>,
    pub fail_ingress_remove: Mutex<bool>,
    pub missing_remote_tunnel: Mutex<bool>,
    pub fail_after_rewrite: Mutex<bool>,
    pub rewrites_host: Mutex<bool>,
    pub clients: Mutex<Option<usize>>,
}
#[async_trait]
impl TunnelApi for FakeApi {
    async fn zones(&self, _: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        if *self.fail_zones.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        Ok(self.zones.lock().unwrap().clone().unwrap_or_else(|| {
            vec![Zone {
                id: "z1".into(),
                name: "example.com".into(),
            }]
        }))
    }
    async fn check_tunnel(&self, _: &ApiToken, _: &TunnelToken) -> Result<(), DomainError> {
        Ok(())
    }
    async fn details(&self, _: &ApiToken, _: &TunnelToken) -> Result<TunnelDetails, DomainError> {
        if *self.fail_details.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        Ok(TunnelDetails {
            name: CloudflareDisplayName::new("LarOS Home"),
            connections: 4,
        })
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
    async fn remove_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError> {
        if *self.missing_remote_tunnel.lock().unwrap() {
            return Err(DomainError::NotFound("tunnel".into()));
        }
        if *self.fail_ingress_remove.lock().unwrap() {
            return Err(DomainError::Unavailable("cloudflare"));
        }
        let mut rules = self.ingress.lock().unwrap();
        if rules.iter().filter(|(h, _)| h == hostname).count() == 1 {
            rules.retain(|(h, s)| h != hostname || s != service);
        }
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
    async fn plan_app_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        name: Option<&Hostname>,
        wildcard: &str,
        service: &str,
    ) -> Result<Option<NewIngress>, DomainError> {
        let rules = self.ingress.lock().unwrap();
        if let Some(name) = name
            && rules.iter().any(|(h, _)| h == name.as_str())
        {
            return Err(super::plan_app_address_activation::ingress_taken(name));
        }
        if rules
            .iter()
            .any(|(host, current)| host == wildcard && current != service)
        {
            return Err(DomainError::conflict(
                "app_addresses_ingress_conflict",
                "wildcard conflict",
            ));
        }
        Ok(name.map(|name| NewIngress {
            before: Some(format!("{rules:?}")),
            after: format!("{name} {service}"),
        }))
    }

    async fn create_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        let (name, service) = edit.after.split_once(' ').unwrap();
        assert_eq!(edit.before, Some(format!("{:?}", self.ingress.lock().unwrap())));
        self.add_ingress(token, tunnel, name, service).await
    }

    async fn undo_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        let (name, service) = edit.after.split_once(' ').unwrap();
        self.remove_ingress(token, tunnel, name, service).await?;
        assert_eq!(edit.before, Some(format!("{:?}", self.ingress.lock().unwrap())));
        Ok(())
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
        if *self.missing_remote_tunnel.lock().unwrap() {
            return Err(DomainError::NotFound("Cloudflare tunnel".into()));
        }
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
    async fn record_by_id(
        &self,
        _: &ApiToken,
        _: &str,
        id: &str,
    ) -> Result<(String, DnsRecord), DomainError> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .find(|(_, r)| r.id == id)
            .cloned()
            .ok_or_else(|| DomainError::NotFound("record".into()))
    }
    async fn records_at(&self, _: &ApiToken, _: &str, name: &str) -> Result<Vec<DnsRecord>, DomainError> {
        Ok(self
            .records
            .lock()
            .unwrap()
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, r)| r.clone())
            .collect())
    }
    async fn create_cname(
        &self,
        _: &ApiToken,
        _: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        if *self.fail_dns_create.lock().unwrap()
            || self.fail_dns_name.lock().unwrap().as_deref() == Some(name)
        {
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
