//! A simple app form (image, ports, folders, variables) → a one-service Compose file.

use serde_json::Value;

use crate::service::{Service, is_name, name_from_image};
use crate::{Conversion, ConvertError};

/// What a user fills in to run one container.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Form {
    /// Service name; taken from the image when empty.
    pub name: String,
    /// Image reference, such as `nginx:1.27`.
    pub image: String,
    /// Published ports.
    pub ports: Vec<FormPort>,
    /// Host folders or named volumes mounted in the container.
    pub volumes: Vec<FormVolume>,
    /// Environment variables, in order.
    pub env: Vec<(String, String)>,
    /// Restart policy: `no`, `always`, `unless-stopped` or `on-failure`.
    pub restart: Option<String>,
    /// Memory limit in MiB.
    pub memory_mib: Option<u32>,
}

/// A port on the host published to a port in the container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormPort {
    /// Port on the host.
    pub host: u16,
    /// Port inside the container.
    pub container: u16,
    /// UDP instead of TCP.
    pub udp: bool,
}

/// A host folder (absolute path) or named volume mounted at `container`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormVolume {
    /// Host path or volume name.
    pub host: String,
    /// Absolute path inside the container.
    pub container: String,
    /// Mount read only.
    pub read_only: bool,
}

/// Builds the Compose file for a form, checking every field.
pub fn from_form(form: &Form) -> Result<Conversion, ConvertError> {
    let image = form.image.trim();
    if image.is_empty() {
        return Err(ConvertError::MissingImage);
    }
    if image.contains(char::is_whitespace) {
        return invalid(format!("{image} is not a valid image"));
    }
    let name = match form.name.trim() {
        "" => name_from_image(image),
        n if is_name(n) => n.to_owned(),
        n => return invalid(format!("{n} is not a valid name")),
    };
    let mut service = Service {
        image: image.to_owned(),
        ..Service::default()
    };
    for p in &form.ports {
        if p.host == 0 || p.container == 0 {
            return invalid("ports must be between 1 and 65535".into());
        }
        let proto = if p.udp { "/udp" } else { "" };
        service.ports.push(format!("{}:{}{proto}", p.host, p.container));
    }
    for v in &form.volumes {
        volume(&mut service, v)?;
    }
    for (key, value) in &form.env {
        if key.is_empty() || key.contains(|c: char| c.is_whitespace() || c == '=') {
            return invalid(format!("{key} is not a valid environment variable"));
        }
        service
            .environment
            .insert(key.clone(), Value::String(value.clone()));
    }
    if let Some(policy) = &form.restart {
        if !matches!(policy.as_str(), "no" | "always" | "unless-stopped" | "on-failure") {
            return invalid(format!("{policy} is not a restart policy"));
        }
        service.restart = Some(policy.clone());
    }
    if let Some(mib) = form.memory_mib {
        if mib < 6 {
            return invalid("the memory limit must be at least 6 MiB".into());
        }
        service.mem_limit = Some(format!("{mib}m"));
    }
    Ok(Conversion {
        yaml: service.to_yaml(&name)?,
        name: Some(name),
        warnings: Vec::new(),
    })
}

fn volume(service: &mut Service, v: &FormVolume) -> Result<(), ConvertError> {
    if !v.container.starts_with('/') || v.container.contains(':') {
        return invalid(format!(
            "{} must be an absolute path in the container",
            v.container
        ));
    }
    let host = v.host.trim();
    if host.contains(':') {
        return invalid(format!("{host} cannot contain ':'"));
    }
    if !host.starts_with('/') {
        if !is_name(host) {
            return invalid(format!("{host} must be an absolute path or a volume name"));
        }
        service.named_volumes.push(host.to_owned());
    }
    let ro = if v.read_only { ":ro" } else { "" };
    service.volumes.push(format!("{host}:{}{ro}", v.container));
    Ok(())
}

fn invalid<T>(message: String) -> Result<T, ConvertError> {
    Err(ConvertError::Invalid(message))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn form() -> Form {
        Form {
            name: String::new(),
            image: "ghcr.io/acme/notes:2".into(),
            ports: vec![FormPort {
                host: 8080,
                container: 80,
                udp: false,
            }],
            volumes: vec![
                FormVolume {
                    host: "/DATA/notes".into(),
                    container: "/data".into(),
                    read_only: true,
                },
                FormVolume {
                    host: "cache".into(),
                    container: "/cache".into(),
                    read_only: false,
                },
            ],
            env: vec![("TZ".into(), "UTC".into())],
            restart: Some("always".into()),
            memory_mib: Some(256),
        }
    }

    #[test]
    fn builds_the_service() {
        let c = from_form(&form()).unwrap();
        assert_eq!(c.name.as_deref(), Some("notes"));
        let doc: Value = serde_saphyr::from_str(&c.yaml).unwrap();
        let s = &doc["services"]["notes"];
        assert_eq!(s["ports"], json!(["8080:80"]));
        assert_eq!(s["volumes"], json!(["/DATA/notes:/data:ro", "cache:/cache"]));
        assert_eq!(s["environment"], json!({"TZ": "UTC"}));
        assert_eq!(s["restart"], "always");
        assert_eq!(s["mem_limit"], "256m");
        assert_eq!(doc["volumes"], json!({"cache": {}}));
    }

    #[test]
    fn rejects_bad_fields() {
        let cases: [fn(&mut Form); 8] = [
            |f| f.image = " ".into(),
            |f| f.image = "a b".into(),
            |f| f.name = "bad name".into(),
            |f| f.ports[0].host = 0,
            |f| f.volumes[0].container = "data".into(),
            |f| f.volumes[0].host = "../etc".into(),
            |f| f.env[0].0 = "A=B".into(),
            |f| f.memory_mib = Some(1),
        ];
        for change in cases {
            let mut f = form();
            change(&mut f);
            assert!(from_form(&f).is_err(), "{f:?}");
        }
        let mut f = form();
        f.restart = Some("sometimes".into());
        assert!(from_form(&f).is_err());
    }
}
