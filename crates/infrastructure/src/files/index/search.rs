//! Searching the file index: FTS5 trigram match on folded names, nearest folders first.

use std::time::{Duration, UNIX_EPOCH};

use lar_domain::DomainError;
use lar_domain::files::{Entry, EntryKind, MAX_SEARCH_RESULTS, RelativePath, SearchQuery, SearchResult};
use sqlx::SqlitePool;

use super::sqlite_file_index::{below, db};

// shortcut: kind, size and age filters run on at most this many name matches; a search whose
// name matches more says `truncated`, like the walk at its limits.
const MAX_CANDIDATES: i64 = 5_000;

/// Name matches through the FTS5 index (three letters or more).
const BY_TRIGRAMS: &str = "SELECT path, kind, size_bytes, modified FROM files_index_items
     WHERE id IN (SELECT rowid FROM files_index_names WHERE files_index_names MATCH ?1)
       AND (?2 IS NULL OR (path >= ?2 AND path < ?3))
     ORDER BY depth, parent, folded LIMIT ?4";

/// Name matches by scanning the names (two letters).
const BY_LIKE: &str = "SELECT path, kind, size_bytes, modified FROM files_index_items
     WHERE folded LIKE ?1 ESCAPE '\\'
       AND (?2 IS NULL OR (path >= ?2 AND path < ?3))
     ORDER BY depth, parent, folded LIMIT ?4";

/// A double-quoted FTS5 phrase: with the trigram tokenizer it matches any name containing it.
fn phrase(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// `%text%` for LIKE, with `\` escaping the wildcards (two-letter searches, too short for trigrams).
fn pattern(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{escaped}%")
}

/// Items matching `query` below its folder, in the walk's order (depth, then folder, then name).
pub(super) async fn search(pool: &SqlitePool, query: &SearchQuery) -> Result<SearchResult, DomainError> {
    let text = query.text();
    let trigrams = text.chars().count() >= 3;
    let range = below(&query.dir);
    let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(if trigrams { BY_TRIGRAMS } else { BY_LIKE })
        .bind(if trigrams { phrase(text) } else { pattern(text) })
        .bind(range.as_ref().map(|r| r.0.as_str()))
        .bind(range.as_ref().map(|r| r.1.as_str()))
        .bind(MAX_CANDIDATES)
        .fetch_all(pool)
        .await
        .map_err(db)?;
    let mut result = SearchResult {
        truncated: rows.len() as i64 >= MAX_CANDIDATES,
        ..SearchResult::default()
    };
    for (path, kind, size, modified) in rows {
        let Some(entry) = entry(&path, &kind, size, modified) else {
            continue;
        };
        if !query.accepts(&entry) {
            continue;
        }
        if result.entries.len() == MAX_SEARCH_RESULTS {
            result.truncated = true;
            break;
        }
        result.entries.push(entry);
    }
    Ok(result)
}

fn entry(path: &str, kind: &str, size: i64, modified: i64) -> Option<Entry> {
    let path = RelativePath::parse(path).ok()?;
    Some(Entry {
        name: path.name()?.to_owned(),
        kind: EntryKind::parse(kind)?,
        size_bytes: u64::try_from(size).unwrap_or(0),
        modified: UNIX_EPOCH + Duration::from_secs(u64::try_from(modified).unwrap_or(0)),
        path,
    })
}
