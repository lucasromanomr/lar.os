//! Making a previous installation compose file run under LarOS's own project name without losing data.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::homeio_env::interpolate;

/// Fills the variables the app's `.env` gave Compose, pins every named volume
/// to the volume Docker already made for `project`, and anchors relative paths
/// to `base` (the old compose folder), so data carries over when the file moves.
///
/// Errors never quote the file: compose files often hold passwords, and errors reach the log.
pub fn adapt(
    compose: &str,
    project: &str,
    vars: &HashMap<String, String>,
    base: Option<&Path>,
) -> Result<String, String> {
    let mut doc: Value = serde_saphyr::from_str(compose).map_err(|e| match e.location() {
        Some(at) => format!("invalid YAML at line {}, column {}", at.line(), at.column()),
        None => "invalid YAML".to_owned(),
    })?;
    if !doc.is_object() {
        return Err("compose file is not a mapping".into());
    }
    // Filled after parsing, so a value with quotes or colons cannot break the YAML.
    // shortcut: filled values stay strings; a field Compose types as a number (e.g. `replicas: ${N}`)
    // then reaches it quoted. Convert by field if an app ever needs it.
    // A filled value's own `$` is doubled, so Compose does not expand it again.
    let escaped: HashMap<String, String> = vars
        .iter()
        .map(|(k, v)| (k.clone(), v.replace('$', "$$")))
        .collect();
    fill(&mut doc, &escaped);
    if let (Some(base), Some(services)) = (base, doc.get_mut("services").and_then(Value::as_object_mut)) {
        services
            .values_mut()
            .for_each(|service| anchor_paths(service, base));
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
    serde_saphyr::to_string(&doc).map_err(|_| "could not write the compose file".to_owned())
}

/// `./config:/config` → `<base>/config:/config`, in bind mounts and `env_file`.
/// shortcut: `build`, `configs` and `secrets` paths are left relative; imported apps use images.
fn anchor_paths(service: &mut Value, base: &Path) {
    if let Some(volumes) = service.get_mut("volumes").and_then(Value::as_array_mut) {
        for volume in volumes {
            match volume {
                Value::String(short) => {
                    let (host, rest) = short.split_once(':').unwrap_or((short.as_str(), ""));
                    if let Some(path) = anchored(host, base) {
                        *short = if rest.is_empty() {
                            path
                        } else {
                            format!("{path}:{rest}")
                        };
                    }
                }
                Value::Object(long) => {
                    if let Some(Value::String(source)) = long.get_mut("source")
                        && let Some(path) = anchored(source, base)
                    {
                        *source = path;
                    }
                }
                _ => {}
            }
        }
    }
    match service.get_mut("env_file") {
        Some(Value::String(file)) => {
            if let Some(path) = anchored(file, base).or_else(|| bare(file, base)) {
                *file = path;
            }
        }
        Some(Value::Array(files)) => {
            for file in files {
                let slot = match file {
                    Value::Object(long) => long.get_mut("path"),
                    other => Some(other),
                };
                if let Some(Value::String(file)) = slot
                    && let Some(path) = anchored(file, base).or_else(|| bare(file, base))
                {
                    *file = path;
                }
            }
        }
        _ => {}
    }
}

/// A path Compose reads relative to the compose folder (`.`, `./x`, `../x`).
fn anchored(path: &str, base: &Path) -> Option<String> {
    (path == "." || path.starts_with("./") || path.starts_with("../"))
        .then(|| base.join(path).to_string_lossy().into_owned())
}

/// An `env_file` given as a bare name (`.env`, `app.env`) is relative too.
fn bare(path: &str, base: &Path) -> Option<String> {
    (!path.starts_with('/') && !path.starts_with('~')).then(|| base.join(path).to_string_lossy().into_owned())
}

fn fill(value: &mut Value, vars: &HashMap<String, String>) {
    match value {
        Value::String(text) => *text = interpolate(text, vars),
        Value::Array(items) => items.iter_mut().for_each(|v| fill(v, vars)),
        Value::Object(fields) => fields.values_mut().for_each(|v| fill(v, vars)),
        _ => {}
    }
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
        let out = adapt(compose, "Jellyfin", &vars, None).unwrap();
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
    fn values_with_quotes_stay_valid_yaml() {
        let compose = "services:\n  db:\n    environment:\n      PASSWORD: \"${PASSWORD}\"\n";
        let vars = HashMap::from([("PASSWORD".to_owned(), "a\"b: c".to_owned())]);
        let doc: Value = serde_saphyr::from_str(&adapt(compose, "p", &vars, None).unwrap()).unwrap();
        assert_eq!(doc["services"]["db"]["environment"]["PASSWORD"], "a\"b: c");
    }

    #[test]
    fn rejects_what_is_not_a_compose_file_without_quoting_it() {
        assert!(adapt("- just\n- a list\n", "p", &HashMap::new(), None).is_err());
        let error = adapt("services:\n  db: [secret-value\n", "p", &HashMap::new(), None).unwrap_err();
        assert!(!error.contains("secret-value"), "{error}");
    }

    #[test]
    fn relative_paths_point_at_the_old_folder() {
        let compose = "\
services:
  hass:
    image: ha:1
    env_file: .env
    volumes:
      - ./config:/config
      - type: bind
        source: ../shared
        target: /shared
      - /DATA/Apps/x:/x
";
        let base = Path::new("/var/lib/home-server/stacks/hass");
        let out = adapt(compose, "hass", &HashMap::new(), Some(base)).unwrap();
        let doc: Value = serde_saphyr::from_str(&out).unwrap();
        let hass = &doc["services"]["hass"];
        assert_eq!(hass["env_file"], "/var/lib/home-server/stacks/hass/.env");
        assert_eq!(
            hass["volumes"][0],
            "/var/lib/home-server/stacks/hass/./config:/config"
        );
        assert_eq!(
            hass["volumes"][1]["source"],
            "/var/lib/home-server/stacks/hass/../shared"
        );
        assert_eq!(hass["volumes"][2], "/DATA/Apps/x:/x");
    }

    #[test]
    fn a_dollar_inside_a_value_is_not_expanded_again() {
        let compose = "services:\n  pihole:\n    environment:\n      WEBPASSWORD: ${PW}\n";
        let vars = HashMap::from([("PW".to_owned(), "a$b".to_owned())]);
        let doc: Value = serde_saphyr::from_str(&adapt(compose, "p", &vars, None).unwrap()).unwrap();
        assert_eq!(doc["services"]["pihole"]["environment"]["WEBPASSWORD"], "a$$b");
    }
}
