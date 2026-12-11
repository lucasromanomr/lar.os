//! Fills environment variables a store file leaves blank with the server's own
//! value, as if the file had written `$Name` (an empty `TZ:` gets the time zone).

use serde_json::{Map, Value, json};

/// Sets every variable of `fills` that `service` declares without a value
/// (`TZ:`, `TZ: ""`, `- TZ=` or a bare `- TZ`). Values already written stay.
pub(super) fn fill_empty_env(service: &mut Map<String, Value>, fills: &[(String, String)]) {
    let escaped = |v: &str| v.replace('$', "$$");
    match service.get_mut("environment") {
        Some(Value::Object(map)) => {
            for (name, value) in fills {
                if map.get(name).is_some_and(is_blank) {
                    map.insert(name.clone(), json!(escaped(value)));
                }
            }
        }
        Some(Value::Array(items)) => {
            for item in items.iter_mut() {
                let Some(text) = item.as_str() else { continue };
                let (name, value) = text.split_once('=').unwrap_or((text, ""));
                if !value.trim().is_empty() {
                    continue;
                }
                if let Some((name, fill)) = fills.iter().find(|(n, _)| n == name) {
                    *item = json!(format!("{name}={}", escaped(fill)));
                }
            }
        }
        _ => {}
    }
}

fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fills() -> Vec<(String, String)> {
        vec![("TZ".into(), "America/Sao_Paulo".into())]
    }

    #[test]
    fn fills_blank_map_values_only() {
        for blank in [json!(null), json!(""), json!("  ")] {
            let mut s = json!({ "environment": { "TZ": blank, "A": "" } });
            fill_empty_env(s.as_object_mut().unwrap(), &fills());
            assert_eq!(s["environment"], json!({ "TZ": "America/Sao_Paulo", "A": "" }));
        }
        let mut set = json!({ "environment": { "TZ": "UTC" } });
        fill_empty_env(set.as_object_mut().unwrap(), &fills());
        assert_eq!(set["environment"]["TZ"], json!("UTC"));
    }

    #[test]
    fn fills_blank_list_entries_only() {
        let mut s = json!({ "environment": ["TZ=", "TZX=", "A=1"] });
        fill_empty_env(s.as_object_mut().unwrap(), &fills());
        assert_eq!(s["environment"], json!(["TZ=America/Sao_Paulo", "TZX=", "A=1"]));
        let mut bare = json!({ "environment": ["TZ"] });
        fill_empty_env(bare.as_object_mut().unwrap(), &fills());
        assert_eq!(bare["environment"], json!(["TZ=America/Sao_Paulo"]));
        let mut kept = json!({ "environment": ["TZ=UTC"] });
        fill_empty_env(kept.as_object_mut().unwrap(), &fills());
        assert_eq!(kept["environment"], json!(["TZ=UTC"]));
    }
}
