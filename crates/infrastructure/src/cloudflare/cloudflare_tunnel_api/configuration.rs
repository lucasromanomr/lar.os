//! Reads and edits the remote configuration without losing unrelated fields.

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::TunnelToken;
use serde::Deserialize;
use serde_json::{Value, json};

use super::CloudflareTunnelApi;
use super::transport::MissingResource;

impl CloudflareTunnelApi {
    pub(super) async fn config(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<Value, DomainError> {
        let req = self
            .http
            .get(format!("{}/configurations", self.tunnel_url(tunnel)));
        let current: Configuration = self.call_resource(req, token, MissingResource::Tunnel).await?;
        Ok(current.config.unwrap_or_else(|| json!({})))
    }

    /// Applies `change` to the ingress list and stores the whole configuration
    /// back, keeping every field Lar does not know about.
    pub(super) async fn edit_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        change: impl FnOnce(&Value, &mut Vec<Value>) -> Result<bool, DomainError> + Send,
    ) -> Result<bool, DomainError> {
        let _guard = self.ingress_lock.lock().await;
        let mut config = self.config(token, tunnel).await?;
        let mut rules = rules_from(&config)?.to_vec();
        if !change(&config, &mut rules)? {
            return Ok(false);
        }
        config["ingress"] = Value::Array(rules);
        self.put_config(token, tunnel, config).await?;
        Ok(true)
    }

    pub(super) async fn put_config(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        config: Value,
    ) -> Result<(), DomainError> {
        let req = self
            .http
            .put(format!("{}/configurations", self.tunnel_url(tunnel)))
            .json(&json!({ "config": config }));
        let _: Value = self.call_resource(req, token, MissingResource::Tunnel).await?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct Configuration {
    config: Option<Value>,
}

pub(super) fn rules_from(config: &Value) -> Result<&[Value], DomainError> {
    match config.get("ingress") {
        Some(Value::Array(rules)) => Ok(rules),
        None => Ok(&[]),
        Some(_) => Err(DomainError::external("cloudflare", "invalid ingress list")),
    }
}
