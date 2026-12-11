//! The environment variables a Compose file gives its services, and which of
//! them still need a value from the user before the app works.

use serde_json::{Map, Value};

use super::ComposeFile;
use crate::store::LocalizedText;

/// Empty variables with these exact names are signing or session secrets the
/// app only needs to be random and stable: LarOS fills them with 32 random
/// bytes in hex at install. Kept short on purpose; keys that encrypt stored
/// data or that come from another service (API keys, tokens) are left to the user.
pub const GENERATED_SECRETS: [&str; 8] = [
    "JWT_SECRET",
    "SECRET_KEY",
    "SECRET_KEY_BASE",
    "SESSION_SECRET",
    "APP_SECRET",
    "AUTH_SECRET",
    "NEXTAUTH_SECRET",
    "COOKIE_SECRET",
];

/// Whether a variable's value is usable as the file writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvNeed {
    /// It has a value.
    Set,
    /// Blank, or it names a variable nothing defines: the user should fill it in.
    Missing,
    /// Blank, and LarOS makes a random value for it (see [`GENERATED_SECRETS`]).
    Generated,
}

/// One variable, with every service that declares it the same way.
#[derive(Clone, PartialEq, Eq)]
pub struct EnvVar {
    pub services: Vec<String>,
    pub name: String,
    /// The value as the container gets it (`$$` read as `$`); empty unless `Set`.
    pub value: String,
    pub need: EnvNeed,
    /// The catalog's description (`x-casaos.envs`); empty when none.
    pub description: LocalizedText,
}

/// Values may be passwords: they never reach a log through `Debug`.
impl std::fmt::Debug for EnvVar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvVar")
            .field("services", &self.services)
            .field("name", &self.name)
            .field("need", &self.need)
            .finish_non_exhaustive()
    }
}

impl ComposeFile {
    /// Every variable of every service, in file order; a variable several
    /// services declare alike is listed once.
    pub fn env_vars(&self) -> Vec<EnvVar> {
        let mut found: Vec<EnvVar> = Vec::new();
        for (service, s) in self.services() {
            for (name, raw) in entries(s) {
                let need = need_of(&name, &raw);
                let value = if need == EnvNeed::Set {
                    raw.replace("$$", "$")
                } else {
                    String::new()
                };
                if let Some(same) = found
                    .iter_mut()
                    .find(|v| v.name == name && v.value == value && v.need == need)
                {
                    same.services.push(service.to_owned());
                    continue;
                }
                found.push(EnvVar {
                    services: vec![service.to_owned()],
                    description: description(s, &name),
                    name,
                    value,
                    need,
                });
            }
        }
        found
    }
}

/// `(name, raw value)` of a map or `KEY=value` list; no value reads as empty.
fn entries(s: &Map<String, Value>) -> Vec<(String, String)> {
    match s.get("environment") {
        Some(Value::Object(map)) => map.iter().map(|(k, v)| (k.clone(), scalar(v))).collect(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(|t| {
                let (k, v) = t.split_once('=').unwrap_or((t, ""));
                (k.to_owned(), v.to_owned())
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn need_of(name: &str, raw: &str) -> EnvNeed {
    if raw.trim().is_empty() {
        if GENERATED_SECRETS.contains(&name) {
            EnvNeed::Generated
        } else {
            EnvNeed::Missing
        }
    } else if names_undefined(raw) {
        EnvNeed::Missing
    } else {
        EnvNeed::Set
    }
}

/// Whether `raw` still holds `$NAME` or `${NAME}` without a default
/// (`${NAME:-x}` and `${NAME-x}` have one). LarOS's own variables were
/// filled in before, so anything left is defined by nobody; `$$` is a plain `$`.
fn names_undefined(raw: &str) -> bool {
    let mut rest = raw;
    while let Some(at) = rest.find('$') {
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('$') {
            rest = tail;
            continue;
        }
        if let Some(braced) = after.strip_prefix('{') {
            let body = braced.split('}').next().unwrap_or_default();
            if !body.contains('-') && !body.contains('+') {
                return true;
            }
        } else if after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return true;
        }
        rest = after;
    }
    false
}

/// The `x-casaos.envs` description of `name` in `s`.
fn description(s: &Map<String, Value>, name: &str) -> LocalizedText {
    let entry = s
        .get("x-casaos")
        .and_then(|x| x.get("envs"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|e| e.get("container").and_then(Value::as_str) == Some(name));
    match entry.and_then(|e| e.get("description")) {
        Some(Value::Object(by_locale)) => {
            let get = |k: &str| {
                by_locale
                    .get(k)
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
            };
            let en = get("en_US").or_else(|| get("en_GB")).unwrap_or_default();
            LocalizedText::new(en, get("pt_BR").or_else(|| get("pt_PT")).map(str::to_owned))
        }
        Some(Value::String(text)) => LocalizedText::new(text.trim(), None),
        _ => LocalizedText::default(),
    }
}

#[cfg(test)]
#[path = "env_vars_tests.rs"]
mod tests;
