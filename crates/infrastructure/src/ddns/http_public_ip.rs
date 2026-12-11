//! Asks public echo services which IPv4 address this home reaches the internet from.

use std::net::IpAddr;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ddns::PublicIp;

/// Two services that answer with the bare address; the second is asked when the first fails.
const SERVICES: [&str; 2] = ["https://api.ipify.org", "https://ipv4.icanhazip.com"];

/// Reads the public address over HTTPS.
#[derive(Debug, Clone)]
pub struct HttpPublicIp {
    http: reqwest::Client,
    services: Vec<String>,
}

impl HttpPublicIp {
    pub fn new() -> Result<Self, DomainError> {
        Self::with_services(&SERVICES)
    }

    /// For tests: other services.
    pub fn with_services(services: &[&str]) -> Result<Self, DomainError> {
        Ok(Self {
            http: super::client()?,
            services: services.iter().map(|s| (*s).to_owned()).collect(),
        })
    }

    async fn ask(&self, url: &str) -> Result<IpAddr, DomainError> {
        let res = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| super::unreachable("public address", e))?;
        let body = res
            .error_for_status()
            .map_err(|e| super::unreachable("public address", e))?
            .text()
            .await
            .map_err(|e| super::unreachable("public address", e))?;
        match body.trim().parse::<IpAddr>() {
            Ok(ip @ IpAddr::V4(v4)) if !v4.is_private() && !v4.is_loopback() => Ok(ip),
            _ => Err(DomainError::external(
                "public address",
                "not a public IPv4 address",
            )),
        }
    }
}

#[async_trait]
impl PublicIp for HttpPublicIp {
    async fn current(&self) -> Result<IpAddr, DomainError> {
        let mut last = DomainError::Unavailable("the public address");
        for url in &self.services {
            match self.ask(url).await {
                Ok(ip) => return Ok(ip),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::ddns::http_ddns_updater::tests::fake_server;

    #[tokio::test]
    async fn falls_back_to_the_second_service() {
        let (bad, _) = fake_server(vec![(200, "10.0.0.2")]).await;
        let (good, _) = fake_server(vec![(200, "203.0.113.7\n")]).await;
        let probe = HttpPublicIp::with_services(&[&bad, &good]).unwrap();
        assert_eq!(
            probe.current().await.unwrap(),
            "203.0.113.7".parse::<IpAddr>().unwrap()
        );
    }
}
