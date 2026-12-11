use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{
    FileIndexStore, FileSearcher, IndexControl, MAX_SEARCH_RESULTS, SearchQuery, SearchResult,
};

/// Use case: find items by name below a folder, for the Files search field and the global
/// search. Uses the file index once it finished a pass (and asks it to catch up, so a file
/// added a moment ago shows up on the next search); otherwise, or if the index fails, it walks
/// the disk.
#[derive(Clone)]
pub struct SearchFiles {
    searcher: Arc<dyn FileSearcher>,
    index: Option<(Arc<dyn FileIndexStore>, Arc<dyn IndexControl>)>,
}

impl std::fmt::Debug for SearchFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchFiles").finish_non_exhaustive()
    }
}

impl SearchFiles {
    pub fn new(
        searcher: Arc<dyn FileSearcher>,
        index: Arc<dyn FileIndexStore>,
        control: Arc<dyn IndexControl>,
    ) -> Self {
        Self {
            searcher,
            index: Some((index, control)),
        }
    }

    /// A search that always walks the disk: for a root the index does not cover (a member's home).
    pub fn walking(searcher: Arc<dyn FileSearcher>) -> Self {
        Self {
            searcher,
            index: None,
        }
    }

    /// Runs the search; an adapter that returns too much is cut to [`MAX_SEARCH_RESULTS`].
    pub async fn execute(&self, query: &SearchQuery) -> Result<SearchResult, DomainError> {
        let mut result = match self.indexed(query).await {
            Some(result) => result,
            None => self.searcher.search(query).await?,
        };
        if result.entries.len() > MAX_SEARCH_RESULTS {
            result.entries.truncate(MAX_SEARCH_RESULTS);
            result.truncated = true;
        }
        Ok(result)
    }

    /// The index's answer, or `None` when it is off, not ready yet or failing.
    async fn indexed(&self, query: &SearchQuery) -> Option<SearchResult> {
        let (index, control) = self.index.as_ref()?;
        let usable = index.settings().await.is_ok_and(|s| s.usable());
        if !usable {
            return None;
        }
        control.request_pass();
        match index.search(query).await {
            Ok(result) => Some(result),
            Err(e) => {
                tracing::warn!(error = %e, "file index search failed; walking the disk");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use async_trait::async_trait;
    use lar_domain::files::{Entry, EntryKind, RelativePath};

    use super::*;
    use crate::files::fake::entry;
    use crate::files::fake_index::{FakeControl, MemoryIndex};
    use lar_domain::files::ScannedFolder;

    struct Many;

    #[async_trait]
    impl FileSearcher for Many {
        async fn search(&self, _: &SearchQuery) -> Result<SearchResult, DomainError> {
            let one = |i: usize| Entry {
                name: format!("a{i}"),
                path: RelativePath::parse(&format!("a{i}")).unwrap(),
                kind: EntryKind::File,
                size_bytes: 0,
                modified: SystemTime::UNIX_EPOCH,
            };
            Ok(SearchResult {
                entries: (0..MAX_SEARCH_RESULTS + 3).map(one).collect(),
                truncated: false,
            })
        }
    }

    #[tokio::test]
    async fn caps_the_results() {
        let query = SearchQuery::new(
            RelativePath::parse("").unwrap(),
            "ab",
            None,
            None,
            None,
            SystemTime::now(),
        )
        .unwrap();
        let index = Arc::new(MemoryIndex::new(true, false));
        let result = SearchFiles::new(Arc::new(Many), index, Arc::new(FakeControl::default()))
            .execute(&query)
            .await
            .unwrap();
        assert_eq!(
            (result.entries.len(), result.truncated),
            (MAX_SEARCH_RESULTS, true)
        );
    }

    fn query() -> SearchQuery {
        SearchQuery::new(
            RelativePath::parse("").unwrap(),
            "ab",
            None,
            None,
            None,
            SystemTime::now(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn uses_a_ready_index_and_asks_it_to_catch_up() {
        let index = Arc::new(MemoryIndex::new(true, true));
        let folder = ScannedFolder {
            stamp: 1,
            entries: vec![entry("ab.txt", EntryKind::File)],
        };
        index.folders.lock().unwrap().insert(String::new(), folder);
        let control = Arc::new(FakeControl::default());
        let result = SearchFiles::new(Arc::new(Many), index.clone(), control.clone())
            .execute(&query())
            .await
            .unwrap();
        assert_eq!(result.entries.len(), 1);
        assert_eq!(control.requests.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn walks_the_disk_while_the_index_is_off_or_not_ready() {
        for (enabled, ready) in [(false, true), (true, false)] {
            let index = Arc::new(MemoryIndex::new(enabled, ready));
            let result = SearchFiles::new(Arc::new(Many), index.clone(), Arc::new(FakeControl::default()))
                .execute(&query())
                .await
                .unwrap();
            assert_eq!(result.entries.len(), MAX_SEARCH_RESULTS);
            assert_eq!(index.searches.load(std::sync::atomic::Ordering::SeqCst), 0);
        }
    }
}
