//! Tunnel API operations for publishing and automatic app addresses.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    DnsRecord, IngressRule, IngressSnapshot, NewIngress, TunnelApi, TunnelDetails, TunnelToken, Zone,
};
use lar_domain::gateway::Hostname;
use serde_json::Value;

use super::{
    CloudflareTunnelApi, RecordRow, ZoneRow, adoption,
    configuration::rules_from,
    setup_dns, setup_ingress,
    transport::{MissingResource, Tunnel},
};
use crate::cloudflare::ingress_rules::{add_specific, hostname_of, remove_owned_rule, remove_wildcard};

#[async_trait]
impl TunnelApi for CloudflareTunnelApi {
    async fn zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        let rows: Vec<ZoneRow> = self.call(self.zone_request(), token).await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn setup_zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        let rows: Vec<ZoneRow> = self.list(|| self.zone_request(), token).await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn check_tunnel(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<(), DomainError> {
        self.config(token, tunnel).await.map(drop).map_err(|error| {
            if error.code() == Some("cloudflare_token_permission") {
                DomainError::Invalid(error.to_string())
            } else {
                error
            }
        })
    }

    async fn details(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<TunnelDetails, DomainError> {
        let found: Tunnel = self.call(self.http.get(self.tunnel_url(tunnel)), token).await?;
        Ok(found.details())
    }

    async fn connected_clients(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<usize, DomainError> {
        let found: Tunnel = self.call(self.http.get(self.tunnel_url(tunnel)), token).await?;
        found.connected_clients()
    }

    async fn add_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |_, rules| {
            add_specific(rules, hostname, service);
            Ok(true)
        })
        .await
        .map(drop)
    }

    async fn remove_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError> {
        match self
            .edit_ingress(token, tunnel, |_, rules| {
                Ok(remove_owned_rule(rules, hostname, service, true).unwrap_or(false))
            })
            .await
        {
            Ok(_) | Err(DomainError::NotFound(_)) => Ok(()),
            Err(error) => Err(error),
        }
    }

    async fn ingress(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<Vec<IngressRule>, DomainError> {
        let config = self.config(token, tunnel).await?;
        rules_from(&config)?
            .iter()
            .enumerate()
            .map(|(position, rule)| {
                let service = rule
                    .get("service")
                    .and_then(Value::as_str)
                    .ok_or_else(|| DomainError::external("cloudflare", "ingress rule has no service"))?;
                Ok(IngressRule {
                    hostname: hostname_of(rule).map(str::to_owned),
                    service: service.to_owned(),
                    rewrites_host: adoption::rewrites_host(&config, rule),
                    snapshot: IngressSnapshot {
                        position,
                        original: rule.to_string(),
                    },
                })
            })
            .collect()
    }

    async fn adopt_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        host: &Hostname,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |config, rules| {
            adoption::replace(config, rules, host, snapshot, loopback)
        })
        .await
        .map(drop)
    }

    async fn plan_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        name: Option<&Hostname>,
        wildcard: &str,
        service: &str,
    ) -> Result<Option<NewIngress>, DomainError> {
        setup_ingress::plan(&self.config(token, tunnel).await?, name, wildcard, service)
    }

    async fn create_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.apply_setup_ingress(token, tunnel, edit, false).await
    }

    async fn undo_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.apply_setup_ingress(token, tunnel, edit, true).await
    }

    async fn restore_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |_, rules| {
            adoption::restore(rules, snapshot, loopback)
        })
        .await
        .map(drop)
    }

    async fn ensure_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<bool, DomainError> {
        self.apply_setup_wildcard(token, tunnel, hostname, service).await
    }

    async fn remove_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<bool, DomainError> {
        self.edit_ingress(token, tunnel, |_, rules| {
            Ok(remove_wildcard(rules, hostname, service))
        })
        .await
    }

    async fn find_record(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
    ) -> Result<Option<DnsRecord>, DomainError> {
        let req = self
            .http
            .get(format!("{}/zones/{zone_id}/dns_records", self.api))
            .query(&[("name", name)]);
        let rows: Vec<RecordRow> = self.call(req, token).await?;
        Ok(rows.into_iter().find(|r| r.name == name).map(Into::into))
    }

    async fn record_by_id(
        &self,
        token: &ApiToken,
        zone_id: &str,
        record_id: &str,
    ) -> Result<(String, DnsRecord), DomainError> {
        let req = self
            .http
            .get(format!("{}/zones/{zone_id}/dns_records/{record_id}", self.api));
        let row: RecordRow = self.call_resource(req, token, MissingResource::DnsRecord).await?;
        Ok((row.name.clone(), row.into()))
    }

    async fn records_at(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
    ) -> Result<Vec<DnsRecord>, DomainError> {
        Ok(self
            .record_rows(token, zone_id, name)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    async fn create_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        self.post_cname(token, zone_id, name, target, "LarOS tunnel publication")
            .await
    }

    async fn create_setup_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        self.create_setup_record(token, zone_id, name, target, &setup_dns::new_comment()?)
            .await
    }

    async fn delete_record(
        &self,
        token: &ApiToken,
        zone_id: &str,
        record_id: &str,
    ) -> Result<(), DomainError> {
        let req = self
            .http
            .delete(format!("{}/zones/{zone_id}/dns_records/{record_id}", self.api));
        match self
            .call_resource::<Value>(req, token, MissingResource::DnsRecord)
            .await
        {
            Ok(_) | Err(DomainError::NotFound(_)) => Ok(()),
            Err(e) => Err(e),
        }
    }
}
