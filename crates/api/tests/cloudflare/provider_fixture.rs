//! Fake Cloudflare tunnel and DNS operations shared by the route tests.

use lar_domain::cloudflare::{CloudflareDisplayName, TunnelDetails};

use super::*;

/// Zone `example.com`, no existing records; logs ingress and DNS calls.
#[derive(Default)]
pub(super) struct Api(
    pub(super) Mutex<Vec<String>>,
    pub(super) Mutex<Vec<IngressRule>>,
    pub(super) Mutex<Option<Arc<connect::Pause>>>,
    pub(super) Mutex<Vec<ApiToken>>,
    pub(super) Mutex<Vec<String>>,
    pub(super) std::sync::atomic::AtomicBool,
    pub(super) Mutex<Option<Arc<DnsPause>>>,
    Mutex<Vec<(String, DnsRecord)>>,
);

#[derive(Default)]
pub(super) struct DnsPause {
    pub entered: tokio::sync::Notify,
    pub resume: tokio::sync::Notify,
}

impl Api {
    pub(super) fn log(&self, line: String) {
        self.0.lock().unwrap().push(line);
    }
}

#[async_trait]
impl TunnelApi for Api {
    async fn zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        self.3.lock().unwrap().push(token.clone());
        Ok(vec![Zone {
            id: "z1".into(),
            name: "example.com".into(),
        }])
    }
    async fn check_tunnel(&self, _: &ApiToken, _: &TunnelToken) -> Result<(), DomainError> {
        Ok(())
    }
    async fn details(&self, _: &ApiToken, _: &TunnelToken) -> Result<TunnelDetails, DomainError> {
        Ok(TunnelDetails {
            name: CloudflareDisplayName::new("LarOS Home"),
            connections: 4,
        })
    }
    async fn connected_clients(&self, _: &ApiToken, _: &TunnelToken) -> Result<usize, DomainError> {
        Ok(1)
    }
    async fn add_ingress(&self, _: &ApiToken, _: &TunnelToken, h: &str, s: &str) -> Result<(), DomainError> {
        self.log(format!("ingress+ {h} {s}"));
        Ok(())
    }
    async fn remove_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        h: &str,
        _: &str,
    ) -> Result<(), DomainError> {
        self.log(format!("ingress- {h}"));
        Ok(())
    }
    async fn ingress(&self, token: &ApiToken, _: &TunnelToken) -> Result<Vec<IngressRule>, DomainError> {
        self.3.lock().unwrap().push(token.clone());
        if self.5.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(DomainError::Unavailable("fixture Cloudflare"));
        }
        Ok(self.1.lock().unwrap().clone())
    }
    async fn plan_app_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        name: Option<&Hostname>,
        _: &str,
        service: &str,
    ) -> Result<Option<NewIngress>, DomainError> {
        Ok(name.map(|name| NewIngress {
            before: None,
            after: format!("{name} {service}"),
        }))
    }
    async fn create_app_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.log(format!("ingress+ {}", edit.after));
        Ok(())
    }
    async fn undo_app_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.log(format!("undo ingress+ {}", edit.after));
        Ok(())
    }
    async fn adopt_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        host: &Hostname,
        _: &IngressSnapshot,
        service: &str,
    ) -> Result<(), DomainError> {
        let mut ingress = self.1.lock().unwrap();
        let rule = ingress
            .iter_mut()
            .find(|r| r.hostname.as_deref() == Some(host.as_str()))
            .unwrap();
        rule.service = service.to_owned();
        Ok(())
    }
    async fn restore_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        _: &IngressSnapshot,
        _: &str,
    ) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("app addresses"))
    }
    async fn ensure_wildcard_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        host: &str,
        _: &str,
    ) -> Result<bool, DomainError> {
        self.log(format!("wildcard+ {host}"));
        Ok(true)
    }
    async fn remove_wildcard_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        host: &str,
        _: &str,
    ) -> Result<bool, DomainError> {
        self.log(format!("wildcard- {host}"));
        Ok(true)
    }
    async fn find_record(&self, _: &ApiToken, _: &str, host: &str) -> Result<Option<DnsRecord>, DomainError> {
        Ok(self
            .1
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.hostname.as_deref() == Some(host))
            .then(|| DnsRecord {
                id: "manual".into(),
                kind: "CNAME".into(),
                content: format!("{ID}.cfargotunnel.com"),
                proxied: true,
            }))
    }
    async fn record_by_id(
        &self,
        _: &ApiToken,
        _: &str,
        id: &str,
    ) -> Result<(String, DnsRecord), DomainError> {
        self.7
            .lock()
            .unwrap()
            .iter()
            .find(|(_, r)| r.id == id)
            .cloned()
            .ok_or_else(|| DomainError::NotFound("record".into()))
    }
    async fn records_at(
        &self,
        token: &ApiToken,
        zone: &str,
        host: &str,
    ) -> Result<Vec<DnsRecord>, DomainError> {
        let pause = if host == "tv.example.com" {
            self.6.lock().unwrap().take()
        } else {
            None
        };
        if let Some(pause) = pause {
            pause.entered.notify_one();
            pause.resume.notified().await;
        }
        if self.4.lock().unwrap().iter().any(|name| name == host) {
            return Ok(vec![DnsRecord {
                id: "specific".into(),
                kind: "A".into(),
                content: "192.0.2.1".into(),
                proxied: false,
            }]);
        }
        if host == "tv.example.com" || host == "radio.example.com" {
            // A specific tunnel rule need not have an explicit DNS record.
            return Ok(Vec::new());
        }
        Ok(self.find_record(token, zone, host).await?.into_iter().collect())
    }
    async fn create_cname(
        &self,
        _: &ApiToken,
        _: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        self.log(format!("cname+ {name} {target}"));
        let mut records = self.7.lock().unwrap();
        let id = format!("r{}", records.len() + 1);
        records.push((
            name.into(),
            DnsRecord {
                id: id.clone(),
                kind: "CNAME".into(),
                content: target.into(),
                proxied: true,
            },
        ));
        Ok(id)
    }
    async fn delete_record(&self, _: &ApiToken, _: &str, id: &str) -> Result<(), DomainError> {
        self.log(format!("cname- {id}"));
        self.7.lock().unwrap().retain(|(_, record)| record.id != id);
        Ok(())
    }
}
