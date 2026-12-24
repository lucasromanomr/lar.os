//! App installs and wildcard activation share SQLite transactions with address preferences.

use super::*;

#[tokio::test]
async fn install_default_applies_to_inserts_but_not_updates_conversions_or_rollbacks() {
    let f = Fixture::new().await;
    let mut record = app("notes");
    record.source = AppSource::Store {
        store_id: "notes".into(),
    };
    f.settings.set_auto_new_apps(false).await.unwrap();
    let before = f.names.snapshot().await.unwrap().revision;
    f.apps.save(&record).await.unwrap();
    let snapshot = f.names.snapshot().await.unwrap();
    assert!(snapshot.revision > before);
    assert_eq!(
        snapshot.names[&record.id],
        AppAddressPreference {
            label: None,
            enabled: false
        }
    );

    f.names
        .change(&record.id, &AppAddressChange::Enabled(true), None, 3000)
        .await
        .unwrap();
    let after_enable = f.names.snapshot().await.unwrap().revision;
    let mut update = record.clone();
    update.version = Some("2".into());
    f.apps.save(&update).await.unwrap();
    assert!(!f.names.snapshot().await.unwrap().names.contains_key(&record.id));
    let conversion = InstalledApp {
        source: AppSource::Custom,
        ..update
    };
    f.apps.save(&conversion).await.unwrap();
    assert!(!f.names.snapshot().await.unwrap().names.contains_key(&record.id));
    f.apps.save(&record).await.unwrap();
    let after_rollback = f.names.snapshot().await.unwrap();
    assert!(!after_rollback.names.contains_key(&record.id));
    assert_eq!(after_rollback.revision, after_enable);

    assert!(f.apps.delete(&record.id).await.unwrap());
    f.apps.save(&record).await.unwrap();
    assert!(!f.names.snapshot().await.unwrap().names[&record.id].enabled);
    assert!(f.apps.delete(&record.id).await.unwrap());
    assert!(f.names.snapshot().await.unwrap().names.is_empty());
    f.settings.set_auto_new_apps(true).await.unwrap();
    f.apps.save(&record).await.unwrap();
    assert!(f.names.snapshot().await.unwrap().names.is_empty());

    f.settings.clear().await.unwrap();
    f.apps.save(&app("radio")).await.unwrap();
    assert!(f.names.snapshot().await.unwrap().names.is_empty());
}

#[tokio::test]
async fn activation_keeps_labels_and_applies_manual_mode_only_at_activation() {
    let f = Fixture::new().await;
    let notes = app("notes");
    let radio = app("radio");
    f.apps.save(&notes).await.unwrap();
    f.apps.save(&radio).await.unwrap();
    f.name(&notes.id, Some("tv")).await;
    let active = f.names.snapshot().await.unwrap();
    f.settings.set_auto_new_apps(false).await.unwrap();
    let manual = f.names.snapshot().await.unwrap();
    assert_eq!(manual.names, active.names);
    assert_eq!(manual.revision, active.revision);

    f.settings.clear().await.unwrap();
    let error = f.settings.set_auto_new_apps(true).await.unwrap_err();
    assert_eq!(error.code(), Some("app_address_feature_off"));
    f.settings
        .activate(&AppAddressSettings {
            auto_new_apps: false,
            ..settings()
        })
        .await
        .unwrap();
    let after = f.names.snapshot().await.unwrap();
    assert_eq!(
        after.names[&notes.id],
        AppAddressPreference {
            label: Some("tv".into()),
            enabled: false
        }
    );
    assert!(!after.names[&radio.id].enabled);
    assert!(after.revision > manual.revision);

    f.settings.clear().await.unwrap();
    f.settings.activate(&settings()).await.unwrap();
    assert_eq!(f.names.snapshot().await.unwrap().names, after.names);
}

#[tokio::test]
async fn failed_manual_activation_keeps_prior_preferences_and_leaves_no_settings() {
    let f = Fixture::new().await;
    let notes = app("notes");
    f.apps.save(&notes).await.unwrap();
    f.apps.save(&app("radio")).await.unwrap();
    f.name(&notes.id, Some("tv")).await;
    f.settings.clear().await.unwrap();
    let before = f.names.snapshot().await.unwrap();
    sqlx::query(
        "CREATE TRIGGER reject_radio_preference BEFORE INSERT ON cloudflare_app_address_names
         WHEN NEW.app_id = 'radio'
         BEGIN SELECT RAISE(ABORT, 'fixture write failure'); END",
    )
    .execute(&f.pool)
    .await
    .unwrap();

    let manual = AppAddressSettings {
        auto_new_apps: false,
        ..settings()
    };
    assert!(f.settings.activate(&manual).await.is_err());
    let after = f.names.snapshot().await.unwrap();
    assert_eq!(after.settings, None);
    assert_eq!(after.names, before.names);
    assert_eq!(after.revision, before.revision);
}

#[tokio::test]
async fn install_preserves_the_name_foreign_key_and_checks() {
    let f = Fixture::new().await;
    f.settings.set_auto_new_apps(false).await.unwrap();
    f.apps.save(&app("notes")).await.unwrap();

    for (statement, expected) in [
        (
            "INSERT INTO cloudflare_app_address_names VALUES ('missing', NULL, 0)",
            "787", // SQLITE_CONSTRAINT_FOREIGNKEY
        ),
        ("UPDATE cloudflare_app_address_names SET enabled = 1", "275"), // SQLITE_CONSTRAINT_CHECK
        ("UPDATE cloudflare_app_address_names SET enabled = 2", "275"),
        ("UPDATE cloudflare_app_addresses SET auto_new_apps = 2", "275"),
    ] {
        let error = sqlx::query(statement).execute(&f.pool).await.unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().code().as_deref(),
            Some(expected)
        );
    }
}
