//! Checks that SQLite invalidates routing views when any input changes.

use super::*;

const ROUTING_UPDATES: &[(&str, &str)] = &[
    ("settings.laros_name", "UPDATE cloudflare_app_addresses SET laros_name = 'portal.example.com'"),
    ("settings.zone", "UPDATE cloudflare_app_addresses SET zone = 'portal.example.com'"),
    ("settings.zone_id", "UPDATE cloudflare_app_addresses SET zone_id = 'new-zone'"),
    ("settings.tunnel_id", "UPDATE cloudflare_app_addresses SET tunnel_id = 'new-tunnel'"),
    ("app.id", "UPDATE apps_installed SET id = 'media' WHERE id = 'music'"),
    ("app.web_port", "UPDATE apps_installed SET web_port = 8081 WHERE id = 'notes'"),
    ("app.web_scheme", "UPDATE apps_installed SET web_scheme = 'https' WHERE id = 'notes'"),
    ("route.id", "UPDATE gateway_routes SET id = 20"),
    ("route.hostname", "UPDATE gateway_routes SET hostname = 'screen.example.com'"),
    ("route.target", "UPDATE gateway_routes SET target = 'http://127.0.0.1:8081'"),
    ("route.gate", "UPDATE gateway_routes SET gate = 0"),
    ("route.app_id", "UPDATE gateway_routes SET app_id = 'media'"),
    ("route.enabled", "UPDATE gateway_routes SET enabled = 0"),
    ("publication.id", "UPDATE cloudflare_publications SET id = 20"),
    ("publication.hostname", "UPDATE cloudflare_publications SET hostname = 'screen.example.com'"),
    ("publication.zone_id", "UPDATE cloudflare_publications SET zone_id = 'new-zone'"),
    ("publication.route_id", "UPDATE cloudflare_publications SET route_id = 20"),
    ("preference.app_id", "UPDATE cloudflare_app_address_names SET app_id = 'media'"),
    ("preference.label", "UPDATE cloudflare_app_address_names SET label = 'radio'"),
    ("preference.enabled", "UPDATE cloudflare_app_address_names SET enabled = 0"),
    ("preference removed", "DELETE FROM cloudflare_app_address_names"),
    ("publication removed", "DELETE FROM cloudflare_publications"),
    ("route removed", "DELETE FROM gateway_routes"),
    ("app uninstalled", "DELETE FROM apps_installed WHERE id = 'notes'"),
    ("feature off", "DELETE FROM cloudflare_app_addresses"),
    (
        "feature on",
        "INSERT INTO cloudflare_app_addresses (id, laros_name, zone, zone_id, tunnel_id, origin, created_ingress)
         VALUES (1, 'home.example.com', 'example.com', 'zone', 'tunnel', 'http://127.0.0.1:3000', 0)",
    ),
    (
        "app installed",
        "INSERT INTO apps_installed (id, name, source_kind, installed_at) VALUES ('notes', 'Notes', 'custom', 0)",
    ),
    (
        "route added",
        "INSERT INTO gateway_routes (id, hostname, target) VALUES (30, 'published.example.com', 'http://127.0.0.1:8080')",
    ),
    (
        "publication added",
        "INSERT INTO cloudflare_publications (hostname, zone_id, route_id) VALUES ('published.example.com', 'zone', 30)",
    ),
    (
        "preference added",
        "INSERT INTO cloudflare_app_address_names (app_id, label, enabled) VALUES ('notes', 'tv', 1)",
    ),
];

#[tokio::test]
async fn every_routing_field_and_row_insertion_or_removal_advances_the_revision() {
    let f = Fixture::new().await;
    let notes = app("notes");
    f.apps.save(&notes).await.unwrap();
    f.apps.save(&app("music")).await.unwrap();
    f.name(&notes.id, Some("tv")).await;
    sqlx::query(
        "INSERT INTO gateway_routes (id, hostname, target, app_id)
         VALUES (10, 'published.example.com', 'http://127.0.0.1:8080', 'notes')",
    )
    .execute(&f.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO cloudflare_publications (id, hostname, zone_id, route_id)
         VALUES (10, 'published.example.com', 'zone', 10)",
    )
    .execute(&f.pool)
    .await
    .unwrap();

    let mut before = f.names.revision().await.unwrap();
    for &(field, sql) in ROUTING_UPDATES {
        let result = sqlx::query(sql).execute(&f.pool).await.unwrap();
        assert_eq!(result.rows_affected(), 1, "{field}");
        let after = f.names.revision().await.unwrap();
        assert!(after > before, "{field} left the revision at {before}");
        assert_eq!(f.names.snapshot().await.unwrap().revision, after, "{field}");
        before = after;
    }
}

#[tokio::test]
async fn replace_and_uninstall_cascade_invalidate_the_same_revision() {
    let f = Fixture::new().await;
    let notes = app("notes");
    let music = app("music");
    f.apps.save(&notes).await.unwrap();
    f.apps.save(&music).await.unwrap();
    f.name(&notes.id, Some("tv")).await;
    let before = f.names.revision().await.unwrap();
    {
        let mut conn = f.pool.acquire().await.unwrap();
        // With recursive triggers off, REPLACE skips the implicit deletion's trigger.
        sqlx::query("PRAGMA recursive_triggers = OFF")
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query(
            "INSERT OR REPLACE INTO cloudflare_app_address_names (app_id, label, enabled)
             VALUES ('music', 'tv', 1)",
        )
        .execute(&mut *conn)
        .await
        .unwrap();
    }
    let replaced = f.names.snapshot().await.unwrap();
    assert_eq!(replaced.revision, before + 1);
    assert!(!replaced.names.contains_key(&notes.id));
    assert_eq!(replaced.names[&music.id].label.as_deref(), Some("tv"));

    assert!(f.apps.delete(&music.id).await.unwrap());
    let uninstalled = f.names.snapshot().await.unwrap();
    assert!(uninstalled.revision > replaced.revision);
    assert!(uninstalled.names.is_empty());
}

#[tokio::test]
async fn fresh_snapshots_see_metadata_changes_at_the_same_revision() {
    let f = Fixture::new().await;
    let mut notes = app("notes");
    f.apps.save(&notes).await.unwrap();
    let before = f.names.revision().await.unwrap();
    notes.name = "New name".into();
    notes.icon = Some("https://example.com/notes.png".into());
    f.apps.save(&notes).await.unwrap();
    let settings = AppAddressSettings {
        origin: "http://127.0.0.1:3001".into(),
        dns_record_id: Some("record".into()),
        created_ingress: true,
        ..settings()
    };
    f.settings.save(&settings).await.unwrap();
    let snapshot = f.names.snapshot().await.unwrap();
    assert_eq!(snapshot.revision, before);
    assert_eq!(snapshot.apps[0].name, notes.name);
    assert_eq!(snapshot.apps[0].icon, notes.icon);
    assert_eq!(snapshot.settings.as_ref(), Some(&settings));
    assert_eq!(f.names.revision().await.unwrap(), before);
}
