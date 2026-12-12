//! Which of the previous installation's optional features are set up, read from its `settings` row.
//! Only names and counts are kept; tokens and passwords are never read.

use lar_domain::migration::{FeatureKind, SourceFeature};
use serde_json::Value;

/// The `settings` columns this looks at, as text (JSON columns cast to text).
#[derive(Debug, Default, sqlx::FromRow)]
pub struct FeatureRow {
    pub cloudflare_tunnel_enabled: Option<bool>,
    pub cloudflare_tunnel_domain: Option<String>,
    pub smtp_json: Option<String>,
    pub has_webhooks: Option<bool>,
    pub offsite_json: Option<String>,
    pub domains_json: Option<String>,
    pub wake_devices_json: Option<String>,
}

pub const QUERY: &str = "SELECT cloudflare_tunnel_enabled, cloudflare_tunnel_domain, \
     smtp_json::text AS smtp_json, (webhooks_secret IS NOT NULL) AS has_webhooks, \
     offsite_json::text AS offsite_json, domains_json::text AS domains_json, \
     wake_devices_json::text AS wake_devices_json FROM settings LIMIT 1";

pub fn features(row: &FeatureRow, store_url: Option<&str>) -> Vec<SourceFeature> {
    let mut out = Vec::new();
    let mut push = |kind, detail: &str, count| {
        out.push(SourceFeature {
            kind,
            detail: detail.to_owned(),
            count,
        });
    };

    if row.cloudflare_tunnel_enabled == Some(true) {
        push(
            FeatureKind::RemoteAccess,
            row.cloudflare_tunnel_domain.as_deref().unwrap_or(""),
            None,
        );
    }
    let smtp = json(row.smtp_json.as_deref());
    if !is_empty(&smtp) || row.has_webhooks == Some(true) {
        push(
            FeatureKind::Notifications,
            smtp["host"].as_str().unwrap_or(""),
            None,
        );
    }
    if !is_empty(&json(row.offsite_json.as_deref())) {
        push(FeatureKind::BackupSettings, "", None);
    }
    if let Value::Array(domains) = json(row.domains_json.as_deref())
        && let Some(first) = domains.first()
    {
        let name = first.as_str().or_else(|| first["domain"].as_str()).unwrap_or("");
        push(FeatureKind::Domains, name, Some(domains.len()));
    }
    if let Value::Array(devices) = json(row.wake_devices_json.as_deref())
        && !devices.is_empty()
    {
        push(FeatureKind::WakeDevices, "", Some(devices.len()));
    }
    if let Some(url) = store_url.filter(|u| !u.is_empty()) {
        push(FeatureKind::ExtraStores, url, None);
    }
    out
}

fn json(text: Option<&str>) -> Value {
    text.and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or(Value::Null)
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Object(fields) => fields.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_set_up_means_no_features() {
        let row = FeatureRow {
            smtp_json: Some("{}".into()),
            offsite_json: Some("{}".into()),
            domains_json: Some("[]".into()),
            wake_devices_json: Some("[]".into()),
            ..FeatureRow::default()
        };
        assert!(features(&row, None).is_empty());
    }

    #[test]
    fn reports_names_and_counts_without_secrets() {
        let row = FeatureRow {
            cloudflare_tunnel_enabled: Some(true),
            cloudflare_tunnel_domain: Some("casa.example.com".into()),
            smtp_json: Some(r#"{"host":"smtp.example.com","port":587}"#.into()),
            has_webhooks: Some(true),
            offsite_json: Some(r#"{"path":"//nas/backup"}"#.into()),
            domains_json: Some(r#"[{"domain":"lar.example.com"},{"domain":"b.example.com"}]"#.into()),
            wake_devices_json: Some(r#"[{"name":"pc","mac":"aa"}]"#.into()),
        };
        let found = features(&row, Some("https://example.com/store.json"));
        let kinds: Vec<_> = found
            .iter()
            .map(|f| (f.kind, f.detail.as_str(), f.count))
            .collect();
        assert_eq!(
            kinds,
            [
                (FeatureKind::RemoteAccess, "casa.example.com", None),
                (FeatureKind::Notifications, "smtp.example.com", None),
                (FeatureKind::BackupSettings, "", None),
                (FeatureKind::Domains, "lar.example.com", Some(2)),
                (FeatureKind::WakeDevices, "", Some(1)),
                (FeatureKind::ExtraStores, "https://example.com/store.json", None),
            ]
        );
    }
}
