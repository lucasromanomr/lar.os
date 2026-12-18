//! Disk round trips and the in-memory selection across restarts.

use std::io::Cursor;

use super::super::archive_catalog::read_catalog;
use super::super::casaos_archive::tests::sample_files;
use super::super::store_archive::tests::zip_of;
use super::*;

fn sample(etag: &str) -> Catalog {
    let zip = zip_of(&sample_files(""));
    let at = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    read_catalog(
        Cursor::new(zip),
        "casaos",
        "https://example.com/s.zip",
        Some(etag.into()),
        at,
    )
    .unwrap()
    .catalog
}

#[tokio::test]
async fn selection_is_available_before_refresh_and_never_saved_to_the_archive_cache() {
    let dir = tempfile::tempdir().unwrap();
    let cache = FileCatalogCache::with_selection(dir.path()).unwrap();
    let local = cache.current().unwrap();
    assert!(!local.apps().is_empty());
    assert!(cache.load().await.unwrap().is_none());
    assert_eq!(cache.current().unwrap().downloaded_at(), None);

    let external = sample("v1");
    let merged = cache.save(external.clone()).await.unwrap();
    assert_eq!(merged.apps().len(), local.apps().len() + external.apps().len());
    assert!(merged.featured().starts_with(local.featured()));
    let disk = FileCatalogCache::new(dir.path()).load().await.unwrap().unwrap();
    assert_eq!(disk.apps(), external.apps());
    assert_eq!(disk.featured(), external.featured());
    let reopened = FileCatalogCache::with_selection(dir.path()).unwrap();
    assert_eq!(reopened.load().await.unwrap().unwrap().apps(), merged.apps());

    tokio::fs::write(dir.path().join("catalog.json"), b"broken")
        .await
        .unwrap();
    let restarted = FileCatalogCache::with_selection(dir.path()).unwrap();
    assert!(restarted.load().await.unwrap().is_none());
    assert_eq!(restarted.current().unwrap().apps(), local.apps());
}

#[tokio::test]
async fn empty_until_saved() {
    let dir = tempfile::tempdir().unwrap();
    let cache = FileCatalogCache::new(dir.path().join("store"));
    assert!(cache.current().is_none());
    assert!(cache.load().await.unwrap().is_none());
}

#[tokio::test]
async fn round_trips_through_disk() {
    let dir = tempfile::tempdir().unwrap();
    let original = sample("\"v1\"");
    let saved = FileCatalogCache::new(dir.path().join("store"))
        .save(original.clone())
        .await
        .unwrap();
    assert_eq!(saved.source_etag(), Some("\"v1\""));

    let reopened = FileCatalogCache::new(dir.path().join("store"));
    assert!(reopened.current().is_none());
    let loaded = reopened.load().await.unwrap().unwrap();
    assert!(reopened.current().is_some());
    assert_eq!(loaded.fetched_at(), original.fetched_at());
    assert_eq!(loaded.source_etag(), Some("\"v1\""));
    assert_eq!(loaded.featured(), original.featured());
    assert_eq!(loaded.categories(), original.categories());
    let pairs = loaded.apps().iter().zip(original.apps());
    assert_eq!(loaded.apps().len(), original.apps().len());
    for (a, b) in pairs {
        assert_eq!(**a, **b);
    }
    let names: Vec<_> = std::fs::read_dir(dir.path().join("store"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["catalog.json"]);
}

#[tokio::test]
async fn save_replaces_the_current_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let cache = FileCatalogCache::new(dir.path());
    cache.save(sample("\"v1\"")).await.unwrap();
    cache.save(sample("\"v2\"")).await.unwrap();
    assert_eq!(cache.current().unwrap().source_etag(), Some("\"v2\""));
    let again = FileCatalogCache::new(dir.path());
    assert_eq!(again.load().await.unwrap().unwrap().source_etag(), Some("\"v2\""));
}

#[tokio::test]
async fn ignores_broken_or_old_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("catalog.json");
    for content in ["{not json", r#"{"format": 0}"#, r#"{"format": 1}"#] {
        std::fs::write(&path, content).unwrap();
        let cache = FileCatalogCache::new(dir.path());
        assert!(cache.load().await.unwrap().is_none(), "{content}");
        assert!(cache.current().is_none());
    }
}

#[tokio::test]
async fn drops_apps_with_bad_ids() {
    let dir = tempfile::tempdir().unwrap();
    let cache = FileCatalogCache::new(dir.path());
    cache.save(sample("\"v1\"")).await.unwrap();
    let path = dir.path().join("catalog.json");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\"id\":\"qui\"", "\"id\":\"../qui\"");
    std::fs::write(&path, text).unwrap();
    let loaded = FileCatalogCache::new(dir.path()).load().await.unwrap().unwrap();
    assert_eq!(loaded.apps().len(), 3);
    assert!(loaded.featured().iter().all(|id| id.as_str() != "qui"));
}

#[tokio::test]
async fn a_cache_left_with_no_valid_app_is_a_miss() {
    let dir = tempfile::tempdir().unwrap();
    let cache = FileCatalogCache::new(dir.path());
    cache.save(sample("\"v1\"")).await.unwrap();
    let path = dir.path().join("catalog.json");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\"id\":\"", "\"id\":\"../");
    std::fs::write(&path, text).unwrap();
    let again = FileCatalogCache::new(dir.path());
    assert!(again.load().await.unwrap().is_none());
    assert!(again.current().is_none());
}

#[tokio::test]
async fn an_unreadable_cache_is_a_miss() {
    let dir = tempfile::tempdir().unwrap();
    // A directory where the file should be cannot be read as one.
    std::fs::create_dir(dir.path().join("catalog.json")).unwrap();
    assert!(FileCatalogCache::new(dir.path()).load().await.unwrap().is_none());
}
