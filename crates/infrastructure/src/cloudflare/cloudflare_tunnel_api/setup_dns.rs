//! Records written during setup carry a distinct ownership comment for uncertain POSTs.

use base64::Engine;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{DnsRecord, TunnelApi};
use serde_json::json;

use super::{CloudflareTunnelApi, Created, RecordRow};

pub(super) fn new_comment() -> Result<String, DomainError> {
    let mut id = [0; 16];
    getrandom::fill(&mut id).map_err(|e| DomainError::external("random source", e))?;
    let id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(id);
    Ok(format!("LarOS tunnel publication ({id})"))
}

impl CloudflareTunnelApi {
    pub(super) async fn record_rows(
        &self,
        token: &ApiToken,
        zone: &str,
        name: &str,
    ) -> Result<Vec<RecordRow>, DomainError> {
        let request = || {
            self.http
                .get(format!("{}/zones/{zone}/dns_records", self.api))
                .query(&[("name", name)])
        };
        let rows: Vec<RecordRow> = self.list(request, token).await?;
        Ok(rows
            .into_iter()
            .filter(|r| r.name.trim_end_matches('.').eq_ignore_ascii_case(name))
            .collect())
    }

    pub(super) async fn post_cname(
        &self,
        token: &ApiToken,
        zone: &str,
        name: &str,
        target: &str,
        comment: &str,
    ) -> Result<String, DomainError> {
        let request = self
            .http
            .post(format!("{}/zones/{zone}/dns_records", self.api))
            .json(&json!({
                "type": "CNAME",
                "name": name,
                "content": target,
                "proxied": true,
                "ttl": 1,
                "comment": comment,
            }));
        let record: Created = self.call(request, token).await?;
        Ok(record.id)
    }

    pub(super) async fn create_setup_record(
        &self,
        token: &ApiToken,
        zone: &str,
        name: &str,
        target: &str,
        comment: &str,
    ) -> Result<String, DomainError> {
        let result = self.post_cname(token, zone, name, target, comment).await;
        if result
            .as_ref()
            .err()
            .is_some_and(|e| e.code() == Some("cloudflare_unreachable"))
            && self
                .remove_uncertain_record(token, zone, name, target, comment)
                .await
                .is_err()
        {
            tracing::error!("could not verify or undo DNS creation after a failed Cloudflare POST");
        }
        result
    }

    async fn remove_uncertain_record(
        &self,
        token: &ApiToken,
        zone: &str,
        name: &str,
        target: &str,
        comment: &str,
    ) -> Result<(), DomainError> {
        for row in self.record_rows(token, zone, name).await? {
            if row.comment.as_deref() == Some(comment) {
                let record = DnsRecord::from(row);
                if record.is_proxied_cname_to(target) {
                    self.delete_record(token, zone, &record.id).await?;
                }
            }
        }
        Ok(())
    }
}
