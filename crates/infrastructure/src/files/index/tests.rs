//! The SQLite index against a real database: folders replaced, trees forgotten, searches.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lar_domain::files::{
    Entry, EntryKind, FileIndexStore, RelativePath, ScannedFolder, SearchKind, SearchQuery,
};

use super::SqliteFileIndex;
use crate::db;

fn entry(path: &str, kind: EntryKind, size: u64) -> Entry {
    let path = RelativePath::parse(path).unwrap();
    Entry {
        name: path.name().unwrap().to_owned(),
        path,
        kind,
        size_bytes: size,
        modified: UNIX_EPOCH + Duration::from_secs(1_000),
    }
}

fn dir(raw: &str) -> RelativePath {
    RelativePath::parse(raw).unwrap()
}

fn query(dir_: &str, text: &str, kind: Option<SearchKind>) -> SearchQuery {
    SearchQuery::new(dir(dir_), text, kind, None, None, SystemTime::now()).unwrap()
}

async fn filled() -> SqliteFileIndex {
    let index = SqliteFileIndex::new(db::memory().await.unwrap());
    let root = ScannedFolder {
        stamp: 1,
        entries: vec![
            entry("Docs", EntryKind::Dir, 0),
            entry("Relatório.pdf", EntryKind::File, 10),
        ],
    };
    let docs = ScannedFolder {
        stamp: 2,
        entries: vec![
            entry("Docs/Old", EntryKind::Dir, 0),
            entry("Docs/relatorio 2025.pdf", EntryKind::File, 20),
            entry("Docs/ab.txt", EntryKind::File, 1),
        ],
    };
    let old = ScannedFolder {
        stamp: 3,
        entries: vec![entry("Docs/Old/relatorio antigo.jpg", EntryKind::File, 30)],
    };
    index.replace_folder(&dir(""), &root).await.unwrap();
    index.replace_folder(&dir("Docs"), &docs).await.unwrap();
    index.replace_folder(&dir("Docs/Old"), &old).await.unwrap();
    index
}

fn paths(found: &lar_domain::files::SearchResult) -> Vec<&str> {
    found.entries.iter().map(|e| e.path.as_str()).collect()
}

#[tokio::test]
async fn finds_names_ignoring_case_and_accents_nearest_first() {
    let index = filled().await;
    let found = index.search(&query("", "RELATORIO", None)).await.unwrap();
    assert_eq!(
        paths(&found),
        [
            "Relatório.pdf",
            "Docs/relatorio 2025.pdf",
            "Docs/Old/relatorio antigo.jpg"
        ]
    );
    let below = index.search(&query("Docs", "relat", None)).await.unwrap();
    assert_eq!(
        paths(&below),
        ["Docs/relatorio 2025.pdf", "Docs/Old/relatorio antigo.jpg"]
    );
    let images = index
        .search(&query("", "relat", Some(SearchKind::Image)))
        .await
        .unwrap();
    assert_eq!(paths(&images), ["Docs/Old/relatorio antigo.jpg"]);
    // Two letters are too short for trigrams and use LIKE; `_` is not a wildcard.
    assert_eq!(
        paths(&index.search(&query("", "ab", None)).await.unwrap()),
        ["Docs/ab.txt"]
    );
    assert!(
        index
            .search(&query("", "b_", None))
            .await
            .unwrap()
            .entries
            .is_empty()
    );
}

#[tokio::test]
async fn a_folder_gone_from_its_parent_takes_its_tree_along() {
    let index = filled().await;
    assert_eq!(index.count().await.unwrap(), 6);
    let docs = ScannedFolder {
        stamp: 9,
        entries: vec![entry("Docs/ab.txt", EntryKind::File, 5)],
    };
    index.replace_folder(&dir("Docs"), &docs).await.unwrap();
    assert_eq!(index.count().await.unwrap(), 3);
    assert_eq!(index.folder_stamp(&dir("Docs/Old")).await.unwrap(), None);
    assert_eq!(index.folder_stamp(&dir("Docs")).await.unwrap(), Some(9));
    assert!(index.child_folders(&dir("Docs")).await.unwrap().is_empty());
    assert_eq!(index.child_folders(&dir("")).await.unwrap(), [dir("Docs")]);
    index.remove_folder(&dir("Docs")).await.unwrap();
    assert_eq!(
        index.count().await.unwrap(),
        2,
        "the folder's own row stays in its parent"
    );
}

#[tokio::test]
async fn off_forgets_everything_and_passes_make_it_ready() {
    let index = filled().await;
    assert!(index.settings().await.unwrap().enabled);
    assert!(!index.settings().await.unwrap().usable());
    let at = UNIX_EPOCH + Duration::from_secs(5_000);
    index.finish_pass(at, true).await.unwrap();
    let settings = index.settings().await.unwrap();
    assert!(settings.usable());
    assert_eq!(settings.last_full_pass, Some(at));
    index.set_enabled(false).await.unwrap();
    assert_eq!(index.count().await.unwrap(), 0);
    index.finish_pass(at, false).await.unwrap();
    assert!(
        !index.settings().await.unwrap().ready,
        "a pass ending after off does not mark it ready"
    );
}
