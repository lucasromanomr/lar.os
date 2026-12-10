use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::settings::{
    Accent, Language, ServerName, Settings, SettingsPatch, SettingsStore, Theme, Timezone, UpdateChannel,
    Wallpaper,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

/// Settings in the `settings_values` table: one row per setting, the value as JSON.
#[derive(Debug, Clone)]
pub struct SqliteSettingsStore {
    pool: SqlitePool,
}

impl SqliteSettingsStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl SettingsStore for SqliteSettingsStore {
    async fn load(&self) -> Result<Settings, DomainError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings_values")
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
        Ok(decode(rows))
    }

    async fn save(&self, patch: &SettingsPatch) -> Result<Settings, DomainError> {
        // Writes come first in the transaction, so it takes the write lock (waiting
        // on busy) before reading; concurrent saves run one after the other and each
        // only touches its own keys.
        let mut tx = self.pool.begin().await.map_err(db)?;
        for (key, value) in encode(patch) {
            sqlx::query(
                "INSERT INTO settings_values (key, value, updated_at) VALUES (?, ?, unixepoch())
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            )
            .bind(key)
            .bind(value.to_string())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings_values")
            .fetch_all(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(decode(rows))
    }
}

/// The patch as `(key, JSON value)` rows, only for the fields it carries.
fn encode(patch: &SettingsPatch) -> Vec<(&'static str, Value)> {
    let SettingsPatch {
        name,
        language,
        theme,
        accent,
        wallpaper,
        timezone,
        update_channel,
        auto_install_updates,
        reduce_transparency,
        dock_magnification,
    } = patch;
    [
        ("name", name.as_ref().map(|v| json!(v.as_str()))),
        ("language", language.map(|v| json!(v.as_str()))),
        ("theme", theme.map(|v| json!(v.as_str()))),
        ("accent", accent.map(|v| json!(v.as_str()))),
        ("wallpaper", wallpaper.as_ref().map(wallpaper_json)),
        ("timezone", timezone.as_ref().map(|v| json!(v.as_str()))),
        ("updateChannel", update_channel.map(|v| json!(v.as_str()))),
        ("autoInstallUpdates", auto_install_updates.map(Value::Bool)),
        ("reduceTransparency", reduce_transparency.map(Value::Bool)),
        ("dockMagnification", dock_magnification.map(Value::Bool)),
    ]
    .into_iter()
    .filter_map(|(key, value)| Some((key, value?)))
    .collect()
}

fn wallpaper_json(w: &Wallpaper) -> Value {
    match w {
        Wallpaper::Builtin(id) => json!({ "kind": "builtin", "id": id }),
        Wallpaper::Custom => json!({ "kind": "custom" }),
    }
}

/// Rows over the defaults. A row that no longer parses (hand-edited, or from a
/// newer version) falls back to the default instead of breaking every read.
fn decode(rows: Vec<(String, String)>) -> Settings {
    let mut patch = SettingsPatch::default();
    for (key, raw) in rows {
        let applied = serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|value| set(&mut patch, &key, &value));
        if applied.is_none() {
            tracing::warn!(key, "ignoring unreadable stored setting");
        }
    }
    let mut settings = Settings::default();
    patch.apply_to(&mut settings);
    settings
}

/// Sets the field named `key`; `None` if the key is unknown or the value invalid.
fn set(patch: &mut SettingsPatch, key: &str, value: &Value) -> Option<()> {
    let text = || value.as_str();
    match key {
        "name" => patch.name = ServerName::parse(text()?).ok(),
        "language" => patch.language = Language::parse(text()?).ok(),
        "theme" => patch.theme = Theme::parse(text()?).ok(),
        "accent" => patch.accent = Accent::parse(text()?).ok(),
        "timezone" => patch.timezone = Timezone::parse(text()?).ok(),
        "updateChannel" => patch.update_channel = UpdateChannel::parse(text()?).ok(),
        "autoInstallUpdates" => patch.auto_install_updates = Some(value.as_bool()?),
        "reduceTransparency" => patch.reduce_transparency = Some(value.as_bool()?),
        "dockMagnification" => patch.dock_magnification = Some(value.as_bool()?),
        "wallpaper" => {
            patch.wallpaper = match value.get("kind")?.as_str()? {
                "custom" => Some(Wallpaper::Custom),
                "builtin" => Wallpaper::builtin(value.get("id")?.as_str()?).ok(),
                _ => None,
            }
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::db;

    fn full_patch() -> SettingsPatch {
        SettingsPatch {
            name: Some(ServerName::parse("Casa do Lucas").unwrap()),
            language: Some(Language::En),
            theme: Some(Theme::Dark),
            accent: Some(Accent::Graphite),
            wallpaper: Some(Wallpaper::Custom),
            timezone: Some(Timezone::parse("America/Sao_Paulo").unwrap()),
            update_channel: Some(UpdateChannel::Beta),
            auto_install_updates: Some(true),
            reduce_transparency: Some(true),
            dock_magnification: Some(false),
        }
    }

    #[tokio::test]
    async fn empty_table_reads_as_defaults() {
        let store = SqliteSettingsStore::new(db::memory().await.unwrap());
        assert_eq!(store.load().await.unwrap(), Settings::default());
    }

    #[tokio::test]
    async fn every_field_round_trips() {
        let store = SqliteSettingsStore::new(db::memory().await.unwrap());
        let mut expected = Settings::default();
        full_patch().apply_to(&mut expected);
        assert_eq!(store.save(&full_patch()).await.unwrap(), expected);
        assert_eq!(store.load().await.unwrap(), expected);

        let builtin = SettingsPatch {
            wallpaper: Some(Wallpaper::builtin("dunes").unwrap()),
            ..SettingsPatch::default()
        };
        let saved = store.save(&builtin).await.unwrap();
        assert_eq!(saved.wallpaper, Wallpaper::Builtin("dunes".into()));
        assert_eq!(saved.accent, Accent::Graphite);
    }

    #[tokio::test]
    async fn only_patched_keys_are_written() {
        let pool = db::memory().await.unwrap();
        let store = SqliteSettingsStore::new(pool.clone());
        store
            .save(&SettingsPatch {
                theme: Some(Theme::Light),
                ..SettingsPatch::default()
            })
            .await
            .unwrap();
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings_values")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(rows, [("theme".to_owned(), "\"light\"".to_owned())]);
    }

    #[tokio::test]
    async fn unreadable_rows_fall_back_to_defaults() {
        let pool = db::memory().await.unwrap();
        for (key, value) in [
            ("theme", "\"sepia\""),
            ("accent", "not json"),
            ("name", "42"),
            ("dockMagnification", "\"yes\""),
            ("wallpaper", r#"{"kind":"builtin","id":"../x"}"#),
            ("somethingNew", "1"),
            ("language", "\"en\""),
        ] {
            sqlx::query("INSERT INTO settings_values (key, value) VALUES (?, ?)")
                .bind(key)
                .bind(value)
                .execute(&pool)
                .await
                .unwrap();
        }
        let loaded = SqliteSettingsStore::new(pool).load().await.unwrap();
        let expected = Settings {
            language: Language::En,
            ..Settings::default()
        };
        assert_eq!(loaded, expected);
    }

    /// Many patches of different fields at once, over a real file database with
    /// several connections: every field must end up saved.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_patches_of_different_fields_all_survive() {
        let dir = tempfile::tempdir().unwrap();
        let pool = db::open(&dir.path().join("lar.db")).await.unwrap();
        let store = Arc::new(SqliteSettingsStore::new(pool));
        let patches = [
            SettingsPatch {
                name: Some(ServerName::parse("Pi").unwrap()),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                theme: Some(Theme::Dark),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                accent: Some(Accent::Pink),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                reduce_transparency: Some(true),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                language: Some(Language::En),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                dock_magnification: Some(false),
                ..SettingsPatch::default()
            },
        ];
        let tasks: Vec<_> = (0..5)
            .flat_map(|_| patches.clone())
            .map(|patch| {
                let store = store.clone();
                tokio::spawn(async move { store.save(&patch).await })
            })
            .collect();
        for task in tasks {
            task.await.unwrap().unwrap();
        }
        let s = store.load().await.unwrap();
        assert_eq!(s.name.as_str(), "Pi");
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.accent, Accent::Pink);
        assert!(s.reduce_transparency);
        assert_eq!(s.language, Language::En);
        assert!(!s.dock_magnification);
    }
}
