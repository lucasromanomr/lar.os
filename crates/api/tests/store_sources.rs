#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the store tests
mod support {
    pub mod store_world;
}

use axum::http::StatusCode;
use serde_json::json;
use support::store_world::{FakeSource, World, ids, send, send_json};

#[tokio::test]
async fn lists_the_builtin_source_with_its_app_count() {
    let world = World::loaded();
    let (status, json) = send(world.router(FakeSource(None)), "GET", "/api/v1/store/sources").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json[0]["id"], "casaos");
    assert_eq!(json[0]["builtin"], true);
    assert_eq!(json[0]["enabled"], true);
    assert_eq!(json[0]["kind"], "casaos");
    assert_eq!(json[0]["appCount"], 3);
}

#[tokio::test]
async fn added_store_brings_its_apps_with_a_prefix_until_removed() {
    let world = World::loaded();
    let app = || world.router(FakeSource(Some("\"b1\"")));
    let body = json!({ "name": "Big Bear", "url": "https://bear.example/main.zip" });
    let (status, json) = send_json(app(), "POST", "/api/v1/store/sources", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["id"], "bigbear");
    assert_eq!(json["appCount"], 3);

    let (_, json) = send(app(), "GET", "/api/v1/store/apps").await;
    let got = ids(&json);
    assert_eq!(got.len(), 4, "{got:?}");
    assert!(got.contains(&"jellyfin") && got.contains(&"bigbear-jellyfin"));
    let store_ids: Vec<&str> = json
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["storeId"].as_str().unwrap())
        .collect();
    assert!(store_ids.contains(&"bigbear") && store_ids.contains(&"casaos"));

    let (status, _) = send_json(
        app(),
        "PATCH",
        "/api/v1/store/sources/bigbear",
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, json) = send(app(), "GET", "/api/v1/store/apps").await;
    assert_eq!(ids(&json), ["jellyfin", "pihole"]);

    let (status, _) = send(app(), "DELETE", "/api/v1/store/sources/bigbear").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, json) = send(app(), "GET", "/api/v1/store/sources").await;
    assert_eq!(json.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn bad_sources_are_refused_with_their_codes() {
    let world = World::loaded();
    let offline = || world.router(FakeSource(None));
    let cases = [
        (
            json!({ "name": "A", "url": "http://a.example/s.zip" }),
            "store_source_url_invalid",
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": " ", "url": "https://a.example/s.zip" }),
            "store_source_name_invalid",
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "A", "url": "https://casaos.example/store.zip" }),
            "store_source_exists",
            StatusCode::CONFLICT,
        ),
        (
            json!({ "name": "A", "url": "https://a.example/s.zip" }),
            "store_source_unreachable",
            StatusCode::BAD_REQUEST,
        ),
    ];
    for (body, code, status) in cases {
        let (got, json) = send_json(offline(), "POST", "/api/v1/store/sources", Some(body)).await;
        assert_eq!((got, json["code"].as_str()), (status, Some(code)));
    }
    let (status, json) = send(offline(), "DELETE", "/api/v1/store/sources/casaos").await;
    assert_eq!(
        (status, json["code"].as_str()),
        (StatusCode::CONFLICT, Some("store_source_builtin"))
    );
    let (status, _) = send_json(
        offline(),
        "PATCH",
        "/api/v1/store/sources/nope",
        Some(json!({ "enabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(offline(), "DELETE", "/api/v1/store/sources/Bad-Id").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
