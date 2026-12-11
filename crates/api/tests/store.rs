#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the store source tests
mod support {
    pub mod store_world;
}

use axum::http::StatusCode;
use lar_domain::store::CatalogCache;
use support::store_world::{FakeSource, World, ids, loaded, send};

#[tokio::test]
async fn home_lists_picks_for_this_server() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&json["featured"]), ["jellyfin"]);
    assert_eq!(ids(&json["recommended"]), ["pihole"]);
    assert_eq!(ids(&json["recentlyUpdated"]), ["jellyfin", "pihole"]);
    assert_eq!(json["featured"][0]["tagline"], "Jellyfin em português");
    assert_eq!(json["featured"][0]["webPort"], 8096);
    assert_eq!(json["categories"][0]["name"], "Media");
    assert_eq!(json["categories"][0]["icon"], "play-circle-outline");
    assert_eq!(json["categories"][0]["count"], 1);
    assert_eq!(json["categories"][1]["icon"], serde_json::Value::Null);
    assert_eq!(json["appCount"], 2);
    assert_eq!(json["fetchedAt"], "2023-11-14T22:13:20Z");
}

#[tokio::test]
async fn home_without_catalog_is_empty() {
    let (status, json) = send(World::empty().router(FakeSource(None)), "GET", "/api/v1/store").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["appCount"], 0);
    assert_eq!(json["fetchedAt"], serde_json::Value::Null);
}

#[tokio::test]
async fn list_filters_and_stays_light() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/apps").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
    assert!(json[0].get("description").is_none());
    assert!(json[0].get("compose").is_none());

    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?category=networking").await;
    assert_eq!(ids(&json), ["pihole"]);
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?q=PORTUGU%C3%8AS&lang=en").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
    assert_eq!(json[0]["tagline"], "Jellyfin in English");
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?q=hole&category=").await;
    assert_eq!(ids(&json), ["pihole"]);
    assert_eq!(json[0]["runsHere"], true);
}

#[tokio::test]
async fn list_can_show_every_architecture_and_sort_by_update() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/apps?arch=all&sort=updated").await;
    assert_eq!(status, StatusCode::OK);
    // Same date everywhere: the name order stays.
    assert_eq!(ids(&json), ["jellyfin", "pihole", "plex"]);
    assert_eq!(json[2]["runsHere"], false);
    assert_eq!(json[2]["updatedAt"], "2026-10-09");
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?arch=here&sort=name").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?source=casaos").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps?source=bigbear").await;
    assert!(ids(&json).is_empty());
}

#[tokio::test]
async fn list_marks_and_can_hide_apps_that_ask_for_system_access() {
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps").await;
    assert_eq!(json[0]["systemAccess"], false);
    assert_eq!(json[1]["systemAccess"], true);
    let (status, json) = send(loaded(), "GET", "/api/v1/store/apps?access=none").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&json), ["jellyfin"]);
    let (_, json) = send(loaded(), "GET", "/api/v1/store/apps/pihole").await;
    assert_eq!(json["systemAccess"], true);
}

#[tokio::test]
async fn detail_has_everything_in_the_chosen_language() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/apps/plex?lang=pt-BR").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["name"], "Plex");
    assert_eq!(json["storeId"], "casaos");
    assert_eq!(json["description"], "Long text");
    assert_eq!(json["releaseNotes"], "Correções");
    assert_eq!(json["mainService"], "plex");
    assert_eq!(json["webPath"], "/web");
    assert_eq!(json["updatedAt"], "2026-10-09");
    assert_eq!(json["runsHere"], false);
    assert_eq!(json["screenshots"][0], "https://cdn.example/1.png");
    assert!(json["compose"].as_str().unwrap().contains("image: acme/plex"));
}

#[tokio::test]
async fn bad_input_is_rejected() {
    for uri in [
        "/api/v1/store/apps/nope",
        "/api/v1/store/apps/Bad_Id",
        "/api/v1/store/apps?lang=de",
        "/api/v1/store/apps?arch=riscv",
        "/api/v1/store/apps?sort=stars",
        "/api/v1/store/apps?access=root",
        "/api/v1/store?lang=xx",
    ] {
        let (status, json) = send(loaded(), "GET", uri).await;
        let expected = if uri.ends_with("nope") {
            "not_found"
        } else if uri.ends_with("Bad_Id") {
            "app_id_invalid"
        } else {
            "invalid"
        };
        assert_eq!(json["code"], expected, "{uri}");
        assert!(status.is_client_error(), "{uri}");
    }
}

#[tokio::test]
async fn categories_count_apps_for_this_server() {
    let (status, json) = send(loaded(), "GET", "/api/v1/store/categories").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json.as_array().unwrap().len(), 2);
    assert_eq!(json[1]["name"], "Networking");
    assert_eq!(json[1]["count"], 1);
}

#[tokio::test]
async fn refresh_downloads_then_reports_unchanged() {
    let world = World::empty();
    let (status, json) = send(
        world.router(FakeSource(Some("\"v2\""))),
        "POST",
        "/api/v1/store/refresh",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["changed"], true);
    assert_eq!(json["appCount"], 3);
    assert_eq!(json["failed"], serde_json::json!([]));
    let fetched_at = json["fetchedAt"].clone();
    assert!(fetched_at.is_string());
    let (_, json) = send(
        world.router(FakeSource(Some("\"v2\""))),
        "POST",
        "/api/v1/store/refresh",
    )
    .await;
    assert_eq!(json["changed"], false);
    assert_eq!(json["fetchedAt"], fetched_at);
}

#[tokio::test]
async fn failed_refresh_hides_details_and_keeps_the_catalog() {
    let world = World::loaded();
    let (status, json) = send(world.router(FakeSource(None)), "POST", "/api/v1/store/refresh").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!json["error"].as_str().unwrap().contains("refused"));
    assert_eq!(world.cache.current().unwrap().source_etag(), Some("\"v1\""));
    let (_, json) = send(world.router(FakeSource(None)), "GET", "/api/v1/store/apps").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);
}
