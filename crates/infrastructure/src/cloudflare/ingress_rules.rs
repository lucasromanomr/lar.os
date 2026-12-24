//! Whole-document ingress edits preserve fields and rules managed elsewhere.

use lar_domain::DomainError;
use serde_json::{Value, json};

const CATCH_ALL: &str = "http_status:404";

pub(super) fn hostname_of(rule: &Value) -> Option<&str> {
    rule.get("hostname")
        .and_then(Value::as_str)
        .filter(|host| !host.is_empty())
}

fn is_named(rule: &Value, hostname: &str) -> bool {
    hostname_of(rule).is_some_and(|h| h.eq_ignore_ascii_case(hostname))
}

/// Specific publications take precedence over wildcard and path rules.
pub(super) fn add_specific(rules: &mut Vec<Value>, hostname: &str, service: &str) {
    remove_specific(rules, hostname);
    rules.insert(0, rule(hostname, service));
    if rules.iter().all(|r| hostname_of(r).is_some()) {
        rules.push(json!({"service": CATCH_ALL}));
    }
}

pub(super) fn remove_specific(rules: &mut Vec<Value>, hostname: &str) {
    rules.retain(|r| !is_named(r, hostname));
}

pub(super) fn ensure_wildcard(
    rules: &mut Vec<Value>,
    hostname: &str,
    service: &str,
) -> Result<bool, DomainError> {
    let conflict = || {
        DomainError::conflict(
            "app_addresses_ingress_conflict",
            "the wildcard ingress rule does not send all requests to LarOS after the specific rules",
        )
        .with("host", hostname)
    };
    let catch_all = rules
        .iter()
        .position(|r| hostname_of(r).is_none())
        .ok_or_else(|| {
            DomainError::conflict(
                "app_addresses_ingress_no_catch_all",
                "the tunnel needs a catch-all ingress rule before app addresses can be enabled",
            )
        })?;
    let existing = rules.iter().position(|r| is_named(r, hostname));
    if let Some(index) = existing {
        let existing = &rules[index];
        let later = &rules[index + 1..];
        let shadows_specific = later.iter().filter_map(hostname_of).any(|h| !h.starts_with("*."));
        let duplicate = later.iter().any(|r| is_named(r, hostname));
        let compatible = existing
            .get("service")
            .and_then(Value::as_str)
            .is_some_and(|current| current.trim_end_matches('/') == service.trim_end_matches('/'))
            && empty_text(existing.get("path"))
            && empty_text(existing.pointer("/originRequest/httpHostHeader"));
        if index >= catch_all || shadows_specific || duplicate || !compatible {
            return Err(conflict());
        }
        return Ok(false);
    }
    if rules[catch_all + 1..].iter().any(|r| hostname_of(r).is_some()) {
        return Err(conflict());
    }
    rules.insert(catch_all, rule(hostname, service));
    Ok(true)
}

pub(super) fn remove_wildcard(rules: &mut Vec<Value>, hostname: &str, service: &str) -> bool {
    remove_owned_rule(rules, hostname, service, false).unwrap_or(false)
}

/// Remove only one matching rule with the settings LarOS writes, ignoring API metadata.
pub(super) fn remove_owned_rule(
    rules: &mut Vec<Value>,
    hostname: &str,
    service: &str,
    ignore_paths: bool,
) -> Result<bool, ()> {
    let mut named = rules.iter().enumerate().filter(|(_, rule)| {
        // Publication cleanup leaves separately authored path rules alone.
        let has_path = rule
            .get("path")
            .and_then(Value::as_str)
            .is_some_and(|p| !p.is_empty());
        !(ignore_paths && has_path) && hostname_of(rule).is_some_and(|host| same_name(host, hostname))
    });
    let Some((index, found)) = named.next() else {
        return Ok(false);
    };
    let has_edits = found.get("service").and_then(Value::as_str) != Some(service)
        || found.as_object().is_none_or(|fields| {
            fields.iter().any(|(key, value)| match key.as_str() {
                "hostname" | "service" | "id" => false,
                "path" => !empty_text(Some(value)),
                "originRequest" => !value.is_null() && !value.as_object().is_some_and(|v| v.is_empty()),
                _ => true,
            })
        });
    if has_edits || named.next().is_some() {
        return Err(());
    }
    rules.remove(index);
    Ok(true)
}

pub(super) fn same_name(left: &str, right: &str) -> bool {
    left.trim_end_matches('.')
        .eq_ignore_ascii_case(right.trim_end_matches('.'))
}

fn empty_text(value: Option<&Value>) -> bool {
    value.is_none_or(|value| value.is_null() || value.as_str() == Some(""))
}

fn rule(hostname: &str, service: &str) -> Value {
    json!({"hostname": hostname, "service": service})
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "http://127.0.0.1:3000";
    const WILDCARD: &str = "*.example.com";

    #[test]
    fn rules_keep_the_catch_all_last() {
        let mut rules = Vec::new();
        add_specific(&mut rules, "a.example.com", "http://127.0.0.1:3000");
        assert_eq!(
            rules,
            vec![
                json!({"hostname": "a.example.com", "service": "http://127.0.0.1:3000"}),
                json!({"service": CATCH_ALL}),
            ]
        );
        let custom =
            json!({"hostname": "ssh.example.com", "service": "ssh://localhost:22", "originRequest": {}});
        let mut rules = vec![custom.clone(), json!({"service": "http_status:503"})];
        add_specific(&mut rules, "b.example.com", "http://127.0.0.1:3000");
        assert_eq!(hostname_of(&rules[0]), Some("b.example.com"));
        assert_eq!(rules[1], custom);
        assert_eq!(rules[2], json!({"service": "http_status:503"}));
        assert_eq!(rules.len(), 3);

        add_specific(&mut rules, "B.example.com", "http://127.0.0.1:4000");
        assert_eq!(rules.len(), 3);
        remove_specific(&mut rules, "b.example.com");
        assert_eq!(rules, vec![custom, json!({"service": "http_status:503"})]);
    }

    #[test]
    fn specific_rules_and_catch_all_keep_their_order_around_the_wildcard() {
        let specific = json!({"hostname": "home.example.com", "service": ORIGIN, "originRequest": {}});
        let fallback = json!({"service": "http_status:503"});
        let mut rules = vec![specific.clone(), fallback.clone()];
        assert!(ensure_wildcard(&mut rules, WILDCARD, ORIGIN).unwrap());
        add_specific(&mut rules, "other.example.com", ORIGIN);
        assert_eq!(rules[1..], [specific, rule(WILDCARD, ORIGIN), fallback]);
        assert!(!ensure_wildcard(&mut rules, WILDCARD, ORIGIN).unwrap());
        assert!(remove_wildcard(&mut rules, WILDCARD, ORIGIN));
        assert_eq!(rules.len(), 3);
    }

    #[test]
    fn an_incompatible_wildcard_is_never_replaced_or_removed() {
        for existing in [
            rule(WILDCARD, "http://localhost:4000"),
            json!({"hostname": WILDCARD, "service": ORIGIN, "path": "^/only"}),
            json!({"hostname": WILDCARD, "service": ORIGIN, "originRequest": {"httpHostHeader": "home.example.com"}}),
        ] {
            let mut rules = vec![existing, json!({"service": CATCH_ALL})];
            let original = rules.clone();
            assert!(matches!(
                ensure_wildcard(&mut rules, WILDCARD, ORIGIN),
                Err(DomainError::Rule { .. })
            ));
            assert!(!remove_wildcard(&mut rules, WILDCARD, ORIGIN));
            assert_eq!(rules, original);
        }
    }

    #[test]
    fn publication_removal_keeps_path_rules_and_preserves_edited_or_duplicate_rules() {
        let host = "app.example.com";
        let owned = rule(host, ORIGIN);
        let path = json!({"hostname": host, "service": ORIGIN, "path": "^/only"});
        let fallback = json!({"service": CATCH_ALL});
        let mut rules = vec![owned.clone(), path.clone(), fallback.clone()];
        assert_eq!(remove_owned_rule(&mut rules, host, ORIGIN, false), Err(()));
        assert_eq!(remove_owned_rule(&mut rules, host, ORIGIN, true), Ok(true));
        assert_eq!(rules, [path.clone(), fallback.clone()]);

        for exact in [
            vec![rule(host, "http://127.0.0.1:4000")],
            vec![json!({"hostname": host, "service": ORIGIN, "originRequest": {"httpHostHeader": host}})],
            vec![owned.clone(), owned],
        ] {
            let mut original = exact;
            original.extend([path.clone(), fallback.clone()]);
            let mut rules = original.clone();
            assert_eq!(remove_owned_rule(&mut rules, host, ORIGIN, true), Err(()));
            assert_eq!(rules, original);
        }
    }

    #[test]
    fn accepts_empty_defaults_returned_for_an_unchanged_rule() {
        let mut rules = vec![
            json!({"hostname": WILDCARD, "service": ORIGIN, "path": "", "originRequest": {}}),
            json!({"service": CATCH_ALL}),
        ];
        assert!(remove_wildcard(&mut rules, WILDCARD, ORIGIN));
        assert_eq!(rules, [json!({"service": CATCH_ALL})]);
    }

    #[test]
    fn refuses_to_reuse_a_wildcard_that_shadows_a_specific_rule() {
        let mut rules = vec![
            rule(WILDCARD, ORIGIN),
            rule("home.example.com", ORIGIN),
            json!({"service": CATCH_ALL}),
        ];
        assert!(ensure_wildcard(&mut rules, WILDCARD, ORIGIN).is_err());
    }
}
