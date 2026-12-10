//! Making a Home io compose file run under Lar's own project name without losing data.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::homeio_env::interpolate;

/// Fills the variables the app's `.env` gave Compose, then pins every named volume
/// to the volume Docker already made for `project`, so data carries over.
pub fn adapt(compose: &str, project: &str, vars: &HashMap<String, String>) -> Result<String, String> {
    let text = interpolate(compose, vars);
    let mut doc: Value = serde_saphyr::from_str(&text).map_err(|e| e.to_string())?;
    if !doc.is_object() {
        return Err("compose file is not a mapping".into());
    }
    if let Some(volumes) = doc.get_mut("volumes").and_then(Value::as_object_mut) {
        let project = project.to_lowercase();
        for (key, definition) in volumes.iter_mut() {
            let empty = Map::new();
            let fields = definition.as_object().unwrap_or(&empty);
            if fields.get("external").is_some_and(|v| v != &Value::Bool(false)) {
                continue;
            }
            let name = fields
                .get("name")
                .and_then(Value::as_str)
                .map_or_else(|| format!("{project}_{key}"), str::to_owned);
            *definition = json!({ "external": true, "name": name });
        }
    }
    serde_saphyr::to_string(&doc).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn keeps_named_volumes_and_fills_variables() {
        let compose = "\
services:
  app:
    image: jellyfin/jellyfin:${TAG}
    ports: ['${PORT:-8096}:8096']
    volumes:
      - config:/config
      - /DATA/AppData/jellyfin/cache:/cache
volumes:
  config:
  shared:
    name: media-shared
  outside:
    external: true
";
        let vars = HashMap::from([("TAG".to_owned(), "10.11".to_owned())]);
        let out = adapt(compose, "Jellyfin", &vars).unwrap();
        let doc: Value = serde_saphyr::from_str(&out).unwrap();
        assert_eq!(doc["services"]["app"]["image"], "jellyfin/jellyfin:10.11");
        assert_eq!(doc["services"]["app"]["ports"][0], "${PORT:-8096}:8096");
        assert_eq!(
            doc["services"]["app"]["volumes"][1],
            "/DATA/AppData/jellyfin/cache:/cache"
        );
        assert_eq!(
            doc["volumes"]["config"],
            json!({ "external": true, "name": "jellyfin_config" })
        );
        assert_eq!(
            doc["volumes"]["shared"],
            json!({ "external": true, "name": "media-shared" })
        );
        assert_eq!(doc["volumes"]["outside"], json!({ "external": true }));
    }

    #[test]
    fn rejects_what_is_not_a_compose_file() {
        assert!(adapt("- just\n- a list\n", "p", &HashMap::new()).is_err());
        assert!(adapt("services: [unclosed\n", "p", &HashMap::new()).is_err());
    }
}
