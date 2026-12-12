//! Private, per-installation environment bindings for bundled Store recipes.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::{ComposeFile, EnvNeed, EnvVar};
use crate::DomainError;
use crate::apps::{EnvOverride, SecretSource};

const MARKER: &str = "LAROS_RANDOM_";
const TOKENS: [&str; 5] = [
    "LAROS_RANDOM_DB",
    "LAROS_RANDOM_SECRET",
    "LAROS_RANDOM_KEY",
    "LAROS_RANDOM_32",
    "LAROS_RANDOM_BASE64",
];

fn generate(secrets: &dyn SecretSource, token: &str) -> Result<String, DomainError> {
    let raw = secrets.new_secret()?;
    match token {
        "LAROS_RANDOM_32" => raw
            .get(..32)
            .map(str::to_owned)
            .ok_or(DomainError::Unavailable("secret")),
        "LAROS_RANDOM_BASE64" => {
            let mut bytes = [0; 32];
            if raw.len() != 64 || !raw.is_ascii() {
                return Err(DomainError::Unavailable("secret"));
            }
            for (i, byte) in bytes.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&raw[2 * i..2 * i + 2], 16)
                    .map_err(|_| DomainError::Unavailable("secret"))?;
            }
            Ok(STANDARD.encode(bytes))
        }
        _ => Ok(raw),
    }
}

fn required(name: &str) -> DomainError {
    DomainError::invalid("app_env_required", "the app needs this setting").with("name", name)
}

impl ComposeFile {
    /// A linked password must not appear as several independently editable fields.
    pub fn recipe_inputs(&self) -> Vec<EnvVar> {
        self.env_vars()
            .into_iter()
            .filter(|row| !row.value.contains(MARKER))
            .collect()
    }

    /// Internal fields are left out of the settings editor and retained on save.
    pub fn managed_fields(&self) -> std::collections::BTreeSet<(String, String)> {
        let mut fields = std::collections::BTreeSet::new();
        for row in self.env_vars().into_iter().filter(|r| r.value.contains(MARKER)) {
            for service in row.services {
                fields.insert((service, row.name.clone()));
            }
        }
        fields
    }

    /// Each token is resolved once for the whole project. Persist the results in the
    /// same service overrides as user input, so a restart or tag change reuses them.
    pub fn prepare_recipe(
        &self,
        secrets: &dyn SecretSource,
        env: &mut Vec<EnvOverride>,
    ) -> Result<(), DomainError> {
        let mut values = BTreeMap::new();
        for row in self.env_vars() {
            let private = row.value.contains(MARKER);
            for service in row.services {
                let edit = env.iter().find(|v| v.service == service && v.name == row.name);
                if !private {
                    if row.need == EnvNeed::Missing && edit.is_none_or(|v| v.value.trim().is_empty()) {
                        return Err(required(&row.name));
                    }
                    continue;
                }
                if edit.is_some() {
                    return Err(DomainError::invalid(
                        "app_env_managed",
                        "this value is managed by LarOS",
                    ));
                }
                let mut value = row.value.clone();
                for token in TOKENS {
                    if value.contains(token) {
                        if let std::collections::btree_map::Entry::Vacant(e) = values.entry(token) {
                            e.insert(generate(secrets, token)?);
                        }
                        value = value.replace(token, &values[token]);
                    }
                }
                if value.contains(MARKER) {
                    return Err(required(&row.name));
                }
                env.push(EnvOverride {
                    service,
                    name: row.name.clone(),
                    value,
                });
            }
        }
        Ok(())
    }

    /// Refuse to launch a template after an override was cleared or a recipe changed.
    pub fn check_recipe(&self) -> Result<(), DomainError> {
        for row in self.env_vars() {
            if row.need != EnvNeed::Set || row.value.contains(MARKER) {
                return Err(required(&row.name));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::{AppSettings, GpuDevices};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Keys(AtomicUsize);
    impl SecretSource for Keys {
        fn new_secret(&self) -> Result<String, DomainError> {
            Ok(format!("{:064x}", self.0.fetch_add(1, Ordering::Relaxed) + 1))
        }
    }

    const FILE: &str = "services:
  app:
    image: app:1
    environment:
      DATABASE_URL: postgres://app:LAROS_RANDOM_DB@db/app
      SESSION: LAROS_RANDOM_SECRET
      KEY: LAROS_RANDOM_BASE64
      SIGNING: LAROS_RANDOM_32
  db:
    image: postgres:17
    environment: [POSTGRES_PASSWORD=LAROS_RANDOM_DB]";

    #[test]
    fn related_services_share_one_password_per_installation_only() {
        let file = ComposeFile::parse(FILE).unwrap();
        let keys = Keys::default();
        assert!(file.recipe_inputs().is_empty());
        assert!(file.check_recipe().is_err());
        let mut settings = AppSettings::default();
        file.prepare_recipe(&keys, &mut settings.overrides.env).unwrap();
        let values = &settings.overrides.env;
        let get = |key: &str| values.iter().find(|e| e.name == key).unwrap().value.as_str();
        let password = get("POSTGRES_PASSWORD");
        assert_eq!(get("DATABASE_URL"), format!("postgres://app:{password}@db/app"));
        assert_ne!(get("SESSION"), password);
        assert_eq!(STANDARD.decode(get("KEY")).unwrap().len(), 32);
        assert_eq!(get("SIGNING").len(), 32);
        file.with_settings(&settings, &GpuDevices::default())
            .check_recipe()
            .unwrap();
        let mut other = vec![];
        file.prepare_recipe(&keys, &mut other).unwrap();
        assert_ne!(&other, values);
        assert!(file.prepare_recipe(&keys, &mut other).is_err());
    }

    #[test]
    fn unknown_markers_and_missing_inputs_never_launch() {
        let keys = Keys::default();
        for source in ["LAROS_RANDOM_UNKNOWN", "''"] {
            let file = ComposeFile::parse(&format!(
                "services:\n  web:\n    image: demo:1\n    environment: {{PASSWORD: {source}}}"
            ))
            .unwrap();
            assert!(file.prepare_recipe(&keys, &mut vec![]).is_err());
            assert!(file.check_recipe().is_err());
        }
    }
}
