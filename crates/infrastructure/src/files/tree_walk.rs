//! The breadth-first walk shared by search and tags: inside one folder of the files root,
//! never following links, skipping hidden names, and stopping at fixed limits.

use std::collections::VecDeque;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lar_domain::files::{FileName, MAX_SEARCH_RESULTS, RelativePath, SearchResult};

use super::jail::entry_from;

// shortcut: no index; a walk visits at most 300k items or runs 8 s, then answers with what it
// found and `truncated`. Enough for a home server; build an index if searches get slow.
const MAX_VISITED: usize = 300_000;
const MAX_TIME: Duration = Duration::from_secs(8);

/// Walks below `start` (the real folder of `logical`) and keeps the items `keep` accepts.
/// `keep` gets the item's real path, name, metadata and path relative to the files root.
/// Blocking: run it in `spawn_blocking`.
pub(super) fn walk_tree(
    start: PathBuf,
    logical: RelativePath,
    mut keep: impl FnMut(&Path, &str, &Metadata, &RelativePath) -> bool,
) -> SearchResult {
    let deadline = Instant::now() + MAX_TIME;
    let mut result = SearchResult::default();
    let mut visited = 0usize;
    let mut queue = VecDeque::from([(start, logical)]);
    while let Some((dir, logical)) = queue.pop_front() {
        let Ok(children) = std::fs::read_dir(&dir) else {
            continue;
        };
        // Sorted by name within each folder, so the same walk lists the same order.
        let mut children: Vec<_> = children.flatten().collect();
        children.sort_by_cached_key(|child| child.file_name().to_string_lossy().to_lowercase());
        for child in children {
            visited += 1;
            if visited > MAX_VISITED
                || result.entries.len() >= MAX_SEARCH_RESULTS
                || Instant::now() > deadline
            {
                result.truncated = true;
                return result;
            }
            let Some(name) = child.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(file_name) = FileName::parse(&name) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let real = child.path();
            let Ok(meta) = std::fs::symlink_metadata(&real) else {
                continue;
            };
            let path = logical.child(&file_name);
            if keep(&real, &name, &meta, &path) {
                result.entries.push(entry_from(path.clone(), &meta));
            }
            if meta.is_dir() {
                queue.push_back((real, path));
            }
        }
    }
    result
}
