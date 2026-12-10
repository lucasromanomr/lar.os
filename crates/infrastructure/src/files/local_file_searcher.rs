//! Search by name below a folder of the files root, walking the disk breadth first.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{FileName, FileSearcher, MAX_SEARCH_RESULTS, SearchQuery, SearchResult};

use super::jail::{Jail, entry_from, io_error};

// shortcut: no index; a walk visits at most 300k items or runs 8 s, then answers with what it
// found and `truncated`. Enough for a home server; build an index if searches get slow.
const MAX_VISITED: usize = 300_000;
const MAX_TIME: Duration = Duration::from_secs(8);

/// Walks folders without following links and skips hidden items (names starting with `.`).
#[derive(Debug, Clone)]
pub struct LocalFileSearcher {
    jail: Jail,
}

impl LocalFileSearcher {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

#[async_trait]
impl FileSearcher for LocalFileSearcher {
    async fn search(&self, query: &SearchQuery) -> Result<SearchResult, DomainError> {
        let start = self.jail.real_dir(&query.dir).await?;
        let owned = query.clone();
        tokio::task::spawn_blocking(move || walk(start, &owned))
            .await
            .map_err(|e| DomainError::external("files search", e))?
            .map_err(|e| io_error(e, &query.dir))
    }
}

/// Breadth first, so items near the starting folder come first.
fn walk(start: PathBuf, query: &SearchQuery) -> std::io::Result<SearchResult> {
    let deadline = Instant::now() + MAX_TIME;
    let mut result = SearchResult::default();
    let mut visited = 0usize;
    let mut queue = VecDeque::from([(start, query.dir.clone())]);
    while let Some((dir, logical)) = queue.pop_front() {
        let Ok(children) = std::fs::read_dir(&dir) else {
            continue;
        };
        for child in children.flatten() {
            visited += 1;
            if visited > MAX_VISITED
                || result.entries.len() >= MAX_SEARCH_RESULTS
                || Instant::now() > deadline
            {
                result.truncated = true;
                return Ok(result);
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
            let Ok(meta) = std::fs::symlink_metadata(child.path()) else {
                continue;
            };
            let path = logical.child(&file_name);
            if meta.is_dir() {
                queue.push_back((child.path(), path.clone()));
            }
            if query.matches_name(&name) {
                let entry = entry_from(path, &meta);
                if query.accepts(&entry) {
                    result.entries.push(entry);
                }
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::SystemTime;

    use lar_domain::files::{EntryKind, RelativePath};

    use super::*;

    fn query(dir: &str, text: &str) -> SearchQuery {
        SearchQuery::new(
            RelativePath::parse(dir).unwrap(),
            text,
            None,
            None,
            None,
            SystemTime::now(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn finds_by_name_nearest_first_without_leaving_the_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        fs::create_dir_all(root.join("Docs/Old/Deep")).unwrap();
        fs::write(root.join("Docs/Old/Deep/relatório antigo.pdf"), "x").unwrap();
        fs::write(root.join("Docs/Relatorio.pdf"), "x").unwrap();
        fs::write(root.join("Docs/.relatorio-oculto"), "x").unwrap();
        fs::create_dir_all(tmp.path().join("outside")).unwrap();
        fs::write(tmp.path().join("outside/relatorio secreto"), "x").unwrap();
        std::os::unix::fs::symlink(tmp.path().join("outside"), root.join("Docs/link-relatorio")).unwrap();
        let searcher = LocalFileSearcher::open(&root).unwrap();

        let found = searcher.search(&query("", "RELATORIO")).await.unwrap();
        let paths: Vec<&str> = found.entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "Docs/link-relatorio",
                "Docs/Relatorio.pdf",
                "Docs/Old/Deep/relatório antigo.pdf"
            ]
        );
        assert_eq!(found.entries[0].kind, EntryKind::Symlink);
        assert!(!found.truncated);

        let below = searcher.search(&query("Docs/Old", "antigo")).await.unwrap();
        assert_eq!(
            below.entries[0].path.as_str(),
            "Docs/Old/Deep/relatório antigo.pdf"
        );
        assert!(searcher.search(&query("nope", "ab")).await.is_err());
    }
}
