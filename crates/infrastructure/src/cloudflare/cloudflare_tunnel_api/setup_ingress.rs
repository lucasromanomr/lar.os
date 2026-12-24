//! Preflight and conditional writes for app-address setup.

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{NewIngress, TunnelToken};
use lar_domain::gateway::Hostname;
use serde_json::Value;

use super::CloudflareTunnelApi;
use super::configuration::rules_from;
use crate::cloudflare::ingress_rules::{
    add_specific, ensure_wildcard, hostname_of, remove_owned_rule, same_name,
};

pub(super) fn plan(
    config: &Value,
    name: Option<&Hostname>,
    wildcard_name: &str,
    service: &str,
) -> Result<Option<NewIngress>, DomainError> {
    let mut rules = rules_from(config)?.to_vec();
    let named_edit = if let Some(name) = name {
        if rules
            .iter()
            .filter_map(hostname_of)
            .any(|h| h.trim_end_matches('.').eq_ignore_ascii_case(name.as_str()))
        {
            return Err(ingress_taken(name));
        }
        add_specific(&mut rules, name.as_str(), service);
        Some(edit(config, &rules)?)
    } else {
        None
    };
    wildcard(config, &mut rules, wildcard_name, service)?;
    Ok(named_edit)
}

fn edit(config: &Value, rules: &[Value]) -> Result<NewIngress, DomainError> {
    Ok(NewIngress {
        before: config.get("ingress").map(Value::to_string),
        after: serde_json::to_string(rules).map_err(|e| DomainError::external("cloudflare ingress", e))?,
    })
}

fn ingress_taken(name: &Hostname) -> DomainError {
    DomainError::conflict(
        "app_addresses_name_ingress_taken",
        "remove the Cloudflare ingress rule for this name or choose another name",
    )
    .with("host", name)
}

pub(super) fn wildcard(
    config: &Value,
    rules: &mut Vec<Value>,
    name: &str,
    service: &str,
) -> Result<bool, DomainError> {
    if config
        .pointer("/originRequest/httpHostHeader")
        .and_then(Value::as_str)
        .is_some_and(|host| !host.is_empty())
    {
        return Err(DomainError::conflict(
            "app_addresses_ingress_host_override",
            "the tunnel overrides the origin host header",
        ));
    }
    ensure_wildcard(rules, name, service)
}

impl CloudflareTunnelApi {
    pub(super) async fn apply_setup_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
        undo: bool,
    ) -> Result<(), DomainError> {
        let _guard = self.ingress_lock.lock().await;
        let mut config = self.config(token, tunnel).await?;
        if !apply(&mut config, edit, undo)? {
            return Ok(());
        }
        if undo {
            self.put_config(token, tunnel, config).await
        } else {
            self.put_setup_ingress(token, tunnel, config, edit).await
        }
    }

    pub(super) async fn apply_setup_wildcard(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        name: &str,
        service: &str,
    ) -> Result<bool, DomainError> {
        let _guard = self.ingress_lock.lock().await;
        let mut config = self.config(token, tunnel).await?;
        let mut rules = rules_from(&config)?.to_vec();
        if !wildcard(&config, &mut rules, name, service)? {
            return Ok(false);
        }
        let edit = edit(&config, &rules)?;
        config["ingress"] = Value::Array(rules);
        self.put_setup_ingress(token, tunnel, config, &edit).await?;
        Ok(true)
    }

    async fn put_setup_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        config: Value,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        let result = self.put_config(token, tunnel, config).await;
        // A failed response can follow an applied PUT. The same ownership check applies.
        if result
            .as_ref()
            .err()
            .is_some_and(|error| error.code() == Some("cloudflare_unreachable"))
            && self.restore_setup_ingress(token, tunnel, edit).await.is_err()
        {
            tracing::error!("could not verify or restore the ingress after a failed Cloudflare PUT");
        }
        result
    }

    async fn restore_setup_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        let mut current = self.config(token, tunnel).await?;
        if apply(&mut current, edit, true)? {
            self.put_config(token, tunnel, current).await?;
        }
        Ok(())
    }
}

fn apply(config: &mut Value, edit: &NewIngress, undo: bool) -> Result<bool, DomainError> {
    let (expected, replacement) = if undo {
        (Some(edit.after.as_str()), edit.before.as_deref())
    } else {
        (edit.before.as_deref(), Some(edit.after.as_str()))
    };
    let current = config.get("ingress").map(Value::to_string);
    if undo && current.as_deref() == replacement {
        return Ok(false);
    }
    if current.as_deref() != expected {
        return if undo {
            remove_created_rule(config, edit)
        } else {
            Err(changed())
        };
    }
    if let Some(replacement) = replacement {
        config["ingress"] =
            serde_json::from_str(replacement).map_err(|e| DomainError::external("cloudflare ingress", e))?;
    } else if let Some(config) = config.as_object_mut() {
        config.remove("ingress");
    }
    Ok(true)
}

fn changed() -> DomainError {
    DomainError::conflict(
        "app_addresses_ingress_changed",
        "the Cloudflare ingress changed while setting up app addresses",
    )
}

fn remove_created_rule(config: &mut Value, edit: &NewIngress) -> Result<bool, DomainError> {
    let before: Vec<Value> =
        serde_json::from_str(edit.before.as_deref().unwrap_or("[]")).map_err(|_| changed())?;
    let after: Vec<Value> = serde_json::from_str(&edit.after).map_err(|_| changed())?;
    let mut added = after
        .iter()
        .filter_map(|rule| Some((hostname_of(rule)?, rule.get("service")?.as_str()?)))
        .filter(|(host, _)| {
            !before
                .iter()
                .filter_map(hostname_of)
                .any(|old| same_name(old, host))
        });
    let (hostname, service) = added.next().ok_or_else(changed)?;
    if added.next().is_some() {
        return Err(changed());
    }
    let Some(current) = config.get_mut("ingress") else {
        return Ok(false);
    };
    let rules = current.as_array_mut().ok_or_else(changed)?;
    remove_owned_rule(rules, hostname, service, false).map_err(|()| changed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ORIGIN: &str = "http://127.0.0.1:3000";
    const WILDCARD: &str = "*.example.com";

    #[test]
    fn refuses_any_existing_named_rule_and_checks_wildcard_before_creating() {
        let name = Hostname::parse("laros.example.com").unwrap();
        for rule in [
            json!({"hostname": "LAROS.example.com", "path": "^/app", "service": ORIGIN}),
            json!({"hostname": "laros.example.com", "service": "http://localhost:5555"}),
            json!({"hostname": "laros.example.com.", "service": ORIGIN}),
        ] {
            let config = json!({"ingress":[rule, {"service":"http_status:404"}]});
            let error = plan(&config, Some(&name), WILDCARD, ORIGIN).unwrap_err();
            assert_eq!(error.code(), Some("app_addresses_name_ingress_taken"));
        }
        let config = json!({"ingress":[{"hostname": WILDCARD, "path": "^/app", "service": ORIGIN}, {"service":"http_status:404"}]});
        let error = plan(&config, Some(&name), WILDCARD, ORIGIN).unwrap_err();
        assert_eq!(error.code(), Some("app_addresses_ingress_conflict"));
    }

    #[test]
    fn reverses_the_exact_edit_including_a_synthetic_catch_all() {
        let name = Hostname::parse("laros.example.com").unwrap();
        for original in [
            json!({"originRequest":{"connectTimeout":10}}),
            json!({"ingress":[]}),
            json!({"ingress":[{"hostname":"app.example.com","path":"^/app","service":"http://localhost:5555"},{"service":"http_status:503"}]}),
        ] {
            let mut config = original.clone();
            let edit = plan(&config, Some(&name), WILDCARD, ORIGIN).unwrap().unwrap();
            assert!(apply(&mut config, &edit, false).unwrap());
            assert_eq!(config["ingress"][0]["hostname"], "laros.example.com");
            assert!(apply(&mut config, &edit, true).unwrap());
            assert_eq!(config, original);
        }
    }

    #[test]
    fn refuses_a_concurrent_edit_in_either_direction() {
        let name = Hostname::parse("laros.example.com").unwrap();
        let mut config = json!({"ingress":[{"service":"http_status:404"}]});
        let edit = plan(&config, Some(&name), WILDCARD, ORIGIN).unwrap().unwrap();
        let mut changed = json!({"ingress":[{"hostname":"laros.example.com","service":"http://localhost:9000"},{"service":"http_status:404"}]});
        let original = changed.clone();
        assert!(apply(&mut changed, &edit, false).is_err());
        assert_eq!(changed, original);
        assert!(apply(&mut config, &edit, false).unwrap());
        config["ingress"][0]["path"] = json!("^/new");
        let original = config.clone();
        assert!(apply(&mut config, &edit, true).is_err());
        assert_eq!(config, original);
    }
    #[test]
    fn normalized_rollback_removes_only_the_new_rule() {
        let name = Hostname::parse("laros.example.com").unwrap();
        let fallback = json!({"service":"http_status:404", "id":"catch"});
        let concurrent =
            json!({"hostname":"app.example.com","service":"http://localhost:5555","path":"^/app"});
        let mut config = json!({"ingress": [fallback]});
        let edit = plan(&config, Some(&name), WILDCARD, ORIGIN).unwrap().unwrap();
        let new_rule = json!({"hostname":"laros.example.com","service":ORIGIN,"id":"new","originRequest":{}});
        config["ingress"] = json!([concurrent, new_rule, fallback]);
        let mut duplicate = config.clone();
        duplicate["ingress"].as_array_mut().unwrap().insert(1, new_rule);
        assert!(apply(&mut duplicate, &edit, true).is_err());
        assert!(apply(&mut config, &edit, true).unwrap());
        assert_eq!(config["ingress"], json!([concurrent, fallback]));
    }
}
