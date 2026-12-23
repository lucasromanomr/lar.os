//! Compare and replace one ingress rule without rebuilding the surrounding configuration.

use lar_domain::DomainError;
use lar_domain::cloudflare::IngressSnapshot;
use lar_domain::gateway::Hostname;
use serde_json::{Value, json};

use super::super::ingress_rules::hostname_of;

pub(super) fn rewrites_host(config: &Value, rule: &Value) -> bool {
    [config, rule].iter().any(|value| {
        value
            .pointer("/originRequest/httpHostHeader")
            .is_some_and(|host| !host.is_null() && host.as_str() != Some(""))
    })
}

pub(super) fn replace(
    config: &Value,
    rules: &mut [Value],
    hostname: &Hostname,
    snapshot: &IngressSnapshot,
    loopback: &str,
) -> Result<bool, DomainError> {
    let original = original(snapshot)?;
    let matches = |rule: &Value| {
        hostname_of(rule)
            .and_then(|name| Hostname::parse(name).ok())
            .as_ref()
            == Some(hostname)
    };
    let mut named = rules.iter().enumerate().filter(|(_, rule)| matches(rule));
    let Some((index, current)) = named.next() else {
        return Err(changed());
    };
    if index != snapshot.position || *current != original || named.next().is_some() {
        return Err(changed());
    }
    if rewrites_host(config, current) {
        return Err(DomainError::conflict(
            "app_addresses_ingress_host_override",
            "the LarOS ingress rule overrides the origin host header",
        )
        .with("host", hostname));
    }
    let adoption = with_service(original, loopback)?;
    if *current == adoption {
        return Ok(false);
    }
    rules[index] = adoption;
    Ok(true)
}

pub(super) fn restore(
    rules: &mut [Value],
    snapshot: &IngressSnapshot,
    loopback: &str,
) -> Result<bool, DomainError> {
    let original = original(snapshot)?;
    let current = rules.get_mut(snapshot.position).ok_or_else(changed)?;
    if *current == original {
        return Ok(false);
    }
    if *current != with_service(original.clone(), loopback)? {
        return Err(changed());
    }
    *current = original;
    Ok(true)
}

fn with_service(mut rule: Value, service: &str) -> Result<Value, DomainError> {
    let fields = rule.as_object_mut().ok_or_else(changed)?;
    fields.insert("service".into(), json!(service));
    Ok(rule)
}

fn original(snapshot: &IngressSnapshot) -> Result<Value, DomainError> {
    serde_json::from_str(&snapshot.original)
        .map_err(|_| DomainError::external("cloudflare", "invalid original ingress rule"))
}

fn changed() -> DomainError {
    DomainError::conflict(
        "app_addresses_ingress_changed",
        "the LarOS ingress rule changed while app addresses were being enabled",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_and_restore_compare_the_complete_rule_at_its_position() {
        let host = Hostname::parse("lar.example.com").unwrap();
        let rule = json!({
            "hostname": "lar.example.com",
            "service": "http://192.168.1.12",
            "path": "^/settings",
            "originRequest": {"access": {"required": true}, "connectTimeout": 3}
        });
        let first = json!({"hostname": "pihole.example.com", "service": "http://192.168.1.12:8080"});
        let last = json!({"service": "http_status:404"});
        let mut rules = vec![first, rule.clone(), last];
        let original = rules.clone();
        let snapshot = IngressSnapshot {
            position: 1,
            original: rule.to_string(),
        };
        let loopback = "http://127.0.0.1:80";

        assert!(replace(&json!({}), &mut rules, &host, &snapshot, loopback).unwrap());
        assert_eq!(rules[1]["service"], loopback);
        assert_eq!(rules[1]["path"], rule["path"]);
        assert_eq!(rules[1]["originRequest"], rule["originRequest"]);
        assert_eq!((&rules[0], &rules[2]), (&original[0], &original[2]));

        let adopted = rules.clone();
        rules[1]["originRequest"]["connectTimeout"] = json!(8);
        assert_eq!(
            restore(&mut rules, &snapshot, loopback).unwrap_err().code(),
            Some("app_addresses_ingress_changed")
        );
        assert_eq!(rules[1]["originRequest"]["connectTimeout"], 8);
        rules = adopted;
        assert!(restore(&mut rules, &snapshot, loopback).unwrap());
        assert_eq!(rules, original);
        assert!(!restore(&mut rules, &snapshot, loopback).unwrap());
        assert_eq!(
            replace(
                &json!({"originRequest":{"httpHostHeader":"rewritten.example.com"}}),
                &mut rules,
                &host,
                &snapshot,
                loopback,
            )
            .unwrap_err()
            .code(),
            Some("app_addresses_ingress_host_override")
        );
        assert_eq!(rules, original);
    }
}
