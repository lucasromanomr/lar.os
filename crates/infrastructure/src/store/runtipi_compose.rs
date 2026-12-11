//! Turns a Runtipi dynamic compose file (`docker-compose.json`, schema
//! version 2: a list of services in Runtipi's own field names) into a Compose
//! file LarOS installs like a CasaOS store file. Pure: no I/O.

use serde_json::{Map, Value, json};

use super::compose_vars;
use super::umbrel_compose::{Adapted, LAR_VARS};

/// What the app's install form asks for, by variable (`form_fields`).
pub(crate) struct FormVar {
    pub name: String,
    /// The form's default, when it has one.
    pub default: Option<String>,
}

/// Fields whose value moves over as it is, under the Compose name.
const SAME: [(&str, &str); 24] = [
    ("image", "image"),
    ("command", "command"),
    ("entrypoint", "entrypoint"),
    ("workingDir", "working_dir"),
    ("user", "user"),
    ("networkMode", "network_mode"),
    ("dns", "dns"),
    ("extraHosts", "extra_hosts"),
    ("privileged", "privileged"),
    ("readOnly", "read_only"),
    ("capAdd", "cap_add"),
    ("capDrop", "cap_drop"),
    ("securityOpt", "security_opt"),
    ("pid", "pid"),
    ("sysctls", "sysctls"),
    ("ulimits", "ulimits"),
    ("devices", "devices"),
    ("shmSize", "shm_size"),
    ("stopGracePeriod", "stop_grace_period"),
    ("stopSignal", "stop_signal"),
    ("stdinOpen", "stdin_open"),
    ("tty", "tty"),
    ("extraLabels", "labels"),
    ("logging", "logging"),
];

/// `port` is the host port the store gives the app's page. The error says
/// why the app is left out of the store.
pub(crate) fn adapt(json_text: &str, port: Option<u16>, form: &[FormVar]) -> Result<Adapted, String> {
    let doc: Value =
        serde_json::from_str(json_text).map_err(|e| format!("invalid docker-compose.json: {e}"))?;
    if doc.get("schemaVersion").and_then(Value::as_u64) != Some(2) {
        return Err("not a schema version 2 dynamic compose".into());
    }
    if doc
        .get("overrides")
        .and_then(Value::as_array)
        .is_some_and(|o| !o.is_empty())
    {
        return Err("changes per processor (overrides)".into());
    }
    let list = doc
        .get("services")
        .and_then(Value::as_array)
        .ok_or("no services")?;
    let mut services = Map::new();
    let mut main_service = None;
    let mut web_port = None;
    for s in list {
        let name = s
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
            .ok_or("service without a name")?;
        let mut out = convert_service(s)?;
        if s.get("isMain").and_then(Value::as_bool) == Some(true) {
            main_service = Some(name.to_owned());
            if let Some(inner) = s.get("internalPort").and_then(number) {
                let host = port.unwrap_or(inner);
                push(&mut out, "ports", json!(format!("{host}:{inner}")));
                web_port = Some(host);
            }
        }
        services.insert(name.to_owned(), out);
    }
    let main_service = main_service
        .or_else(|| services.keys().next().cloned())
        .ok_or("no services")?;
    let mut doc = json!({ "services": services });
    fill_variables(&mut doc, port, form)?;
    let compose = serde_saphyr::to_string(&doc).map_err(|_| "could not write the compose file".to_owned())?;
    Ok(Adapted {
        compose,
        main_service,
        web_port,
    })
}

fn convert_service(s: &Value) -> Result<Value, String> {
    let mut out = Map::new();
    for (from, to) in SAME {
        if let Some(v) = s.get(from) {
            out.insert(to.into(), v.clone());
        }
    }
    let mut out = Value::Object(out);
    for p in s.get("addPorts").and_then(Value::as_array).into_iter().flatten() {
        let (Some(host), Some(inner)) = (
            p.get("hostPort").and_then(number),
            p.get("containerPort").and_then(number),
        ) else {
            return Err("port without numbers".into());
        };
        let (tcp, udp) = (flag(p, "tcp"), flag(p, "udp"));
        if tcp || !udp {
            push(&mut out, "ports", json!(format!("{host}:{inner}")));
        }
        if udp {
            push(&mut out, "ports", json!(format!("{host}:{inner}/udp")));
        }
    }
    for v in s.get("volumes").and_then(Value::as_array).into_iter().flatten() {
        let host = v
            .get("hostPath")
            .and_then(Value::as_str)
            .ok_or("volume without hostPath")?;
        let inside = v
            .get("containerPath")
            .and_then(Value::as_str)
            .ok_or("volume without containerPath")?;
        let ro = if flag(v, "readOnly") { ":ro" } else { "" };
        push(&mut out, "volumes", json!(format!("{host}:{inside}{ro}")));
    }
    if let Some(env) = s.get("environment").and_then(Value::as_array) {
        let mut map = Map::new();
        for e in env {
            let key = e
                .get("key")
                .and_then(Value::as_str)
                .ok_or("variable without a key")?;
            let value = match e.get("value") {
                Some(Value::String(v)) => v.clone(),
                Some(other @ (Value::Number(_) | Value::Bool(_))) => other.to_string(),
                _ => String::new(),
            };
            map.insert(key.into(), Value::String(value));
        }
        out["environment"] = Value::Object(map);
    }
    if let Some(deps) = s.get("dependsOn") {
        out["depends_on"] = deps.clone();
    }
    if let Some(h) = s.get("healthCheck").and_then(Value::as_object) {
        let mut check = Map::new();
        for (from, to) in [
            ("test", "test"),
            ("interval", "interval"),
            ("timeout", "timeout"),
            ("retries", "retries"),
            ("startPeriod", "start_period"),
            ("startInterval", "start_interval"),
        ] {
            if let Some(v) = h.get(from) {
                check.insert(to.into(), v.clone());
            }
        }
        out["healthcheck"] = Value::Object(check);
    }
    if let Some(deploy) = s.get("deploy") {
        out["deploy"] = deploy.clone();
    }
    Ok(out)
}

/// Fills Runtipi's variables in every string. An environment value that is
/// exactly one form variable (or `${APP_DOMAIN}`) becomes the form's default
/// or blank, so the install dialog asks for it; anything else LarOS cannot
/// give leaves the app out.
fn fill_variables(doc: &mut Value, port: Option<u16>, form: &[FormVar]) -> Result<(), String> {
    let services = doc["services"].as_object_mut().ok_or("no services")?;
    for service in services.values_mut() {
        if let Some(env) = service.get_mut("environment").and_then(Value::as_object_mut) {
            for value in env.values_mut() {
                if let Value::String(v) = value
                    && let Some(asked) = whole_form_value(v, form)
                {
                    *v = asked;
                }
            }
        }
        rewrite_strings(service, port)?;
    }
    Ok(())
}

fn whole_form_value(v: &str, form: &[FormVar]) -> Option<String> {
    let name = v.strip_prefix("${")?.strip_suffix('}')?;
    if name == "APP_DOMAIN" {
        return Some(String::new());
    }
    let field = form.iter().find(|f| f.name == name)?;
    Some(field.default.clone().unwrap_or_default().replace('$', "$$"))
}

fn rewrite_strings(value: &mut Value, port: Option<u16>) -> Result<(), String> {
    match value {
        Value::String(s) => *s = rewrite(s, port)?,
        Value::Array(items) => items.iter_mut().try_for_each(|v| rewrite_strings(v, port))?,
        Value::Object(fields) => fields.values_mut().try_for_each(|v| rewrite_strings(v, port))?,
        _ => {}
    }
    Ok(())
}

fn rewrite(s: &str, port: Option<u16>) -> Result<String, String> {
    let filled = compose_vars::replace(s, |name, whole, has_default| match name {
        "APP_DATA_DIR" => Ok("/DATA/AppData/$AppID".into()),
        "ROOT_FOLDER_HOST" => Ok("/DATA/runtipi".into()),
        "APP_PORT" => port
            .map(|p| p.to_string())
            .ok_or_else(|| "uses APP_PORT without a port".into()),
        "APP_DOMAIN" => Ok(format!("localhost:{}", port.unwrap_or(80))),
        "NETWORK_INTERFACE" => Ok("0.0.0.0".into()),
        n if LAR_VARS.contains(&n) || has_default => Ok(whole.into()),
        n => Err(format!("uses the Runtipi variable {n}")),
    })?;
    let text = filled.replace("/DATA/runtipi/media", "/DATA/Media");
    if text.contains("/DATA/runtipi") {
        return Err("uses Runtipi's own folders".into());
    }
    Ok(text)
}

fn push(service: &mut Value, key: &str, item: Value) {
    if let Some(fields) = service.as_object_mut()
        && let Value::Array(items) = fields.entry(key).or_insert_with(|| Value::Array(Vec::new()))
    {
        items.push(item);
    }
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool) == Some(true)
}

/// A port given as a number or a numeric string.
fn number(v: &Value) -> Option<u16> {
    match v {
        Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
    .filter(|p| *p != 0)
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppId, ComposeFile, InstallDefaults};

    use super::*;

    const NEXT: &str = r#"{
      "$schema": "https://schemas.runtipi.io/v2/dynamic-compose.json",
      "schemaVersion": 2,
      "services": [
        {
          "name": "nextcloud", "image": "nextcloud:35", "isMain": true, "internalPort": 80,
          "environment": [
            {"key": "POSTGRES_HOST", "value": "db-nextcloud"},
            {"key": "ADMIN_USER", "value": "${ADMIN_USER}"},
            {"key": "ADMIN_ROLE", "value": "${ADMIN_ROLE}"},
            {"key": "TRUSTED", "value": "${APP_DOMAIN}"},
            {"key": "URL", "value": "${APP_PROTOCOL:-http}://${APP_DOMAIN}/"},
            {"key": "WORKERS", "value": 4}
          ],
          "volumes": [
            {"hostPath": "${APP_DATA_DIR}/data/nextcloud", "containerPath": "/var/www/html"},
            {"hostPath": "${ROOT_FOLDER_HOST}/media/data", "containerPath": "/media", "readOnly": true}
          ],
          "addPorts": [{"hostPort": 3478, "containerPort": "3478", "tcp": true, "udp": true}],
          "dependsOn": ["db-nextcloud"],
          "healthCheck": {"test": "curl -f localhost", "startPeriod": "30s"}
        },
        {"name": "db-nextcloud", "image": "postgres:14", "user": "1000:1000"}
      ]
    }"#;

    fn form() -> Vec<FormVar> {
        vec![
            FormVar {
                name: "ADMIN_USER".into(),
                default: None,
            },
            FormVar {
                name: "ADMIN_ROLE".into(),
                default: Some("admin".into()),
            },
        ]
    }

    #[test]
    fn converts_services_ports_volumes_and_variables() {
        let a = adapt(NEXT, Some(8083), &form()).unwrap();
        assert_eq!((a.main_service.as_str(), a.web_port), ("nextcloud", Some(8083)));
        let doc: Value = serde_saphyr::from_str(&a.compose).unwrap();
        let next = &doc["services"]["nextcloud"];
        assert_eq!(next["ports"], json!(["3478:3478", "3478:3478/udp", "8083:80"]));
        assert_eq!(
            next["volumes"],
            json!([
                "/DATA/AppData/$AppID/data/nextcloud:/var/www/html",
                "/DATA/Media/data:/media:ro"
            ])
        );
        let env = &next["environment"];
        assert_eq!(env["ADMIN_USER"], "");
        assert_eq!(env["ADMIN_ROLE"], "admin");
        assert_eq!(env["TRUSTED"], "");
        assert_eq!(env["URL"], "${APP_PROTOCOL:-http}://localhost:8083/");
        assert_eq!(env["WORKERS"], "4");
        assert_eq!(next["depends_on"], json!(["db-nextcloud"]));
        assert_eq!(next["healthcheck"]["start_period"], "30s");
        assert_eq!(doc["services"]["db-nextcloud"]["user"], "1000:1000");
    }

    #[test]
    fn renders_like_a_store_file_at_install() {
        let defaults = InstallDefaults {
            arch: "arm64".into(),
            puid: 1000,
            pgid: 1000,
            tz: "UTC".into(),
            files_root: "/srv/files".into(),
        };
        let a = adapt(NEXT, Some(8083), &form()).unwrap();
        let id = AppId::parse("tipi-nextcloud").unwrap();
        let file = ComposeFile::render(&a.compose, &defaults.store_render(&id, Default::default())).unwrap();
        let out = file.to_yaml().unwrap();
        assert!(
            out.contains("/srv/files/AppData/tipi-nextcloud/data/nextcloud:/var/www/html"),
            "{out}"
        );
        assert!(
            file.published_ports()
                .iter()
                .any(|p| p.published == 8083 && p.target == 80)
        );
    }

    #[test]
    fn leaves_out_what_lar_cannot_give() {
        let wrap = |services: &str| format!(r#"{{"schemaVersion": 2, "services": [{services}]}}"#);
        for json_text in [
            wrap(r#"{"name": "a", "image": "x", "environment": [{"key": "K", "value": "pre-${ADMIN_USER}"}]}"#),
            wrap(r#"{"name": "a", "image": "x", "volumes": [{"hostPath": "${ROOT_FOLDER_HOST}/state", "containerPath": "/s"}]}"#),
            wrap(r#"{"name": "a", "image": "x", "environment": [{"key": "K", "value": "${APP_PORT}"}]}"#),
            r#"{"schemaVersion": 1, "services": [{"name": "a", "image": "x"}]}"#.into(),
            r#"{"schemaVersion": 2, "services": [{"name": "a", "image": "x"}], "overrides": [{"architecture": "arm64", "services": []}]}"#.into(),
            "not json".into(),
        ] {
            assert!(adapt(&json_text, None, &form()).is_err(), "{json_text}");
        }
    }
}
