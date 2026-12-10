use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{FileSearcher, MAX_SEARCH_RESULTS, SearchQuery, SearchResult};

/// Use case: find items by name below a folder, for the Files search field.
#[derive(Clone)]
pub struct SearchFiles {
    searcher: Arc<dyn FileSearcher>,
}

impl std::fmt::Debug for SearchFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchFiles").finish_non_exhaustive()
    }
}

impl SearchFiles {
    pub fn new(searcher: Arc<dyn FileSearcher>) -> Self {
        Self { searcher }
    }

    /// Runs the search; an adapter that returns too much is cut to [`MAX_SEARCH_RESULTS`].
    pub async fn execute(&self, query: &SearchQuery) -> Result<SearchResult, DomainError> {
        let mut result = self.searcher.search(query).await?;
        if result.entries.len() > MAX_SEARCH_RESULTS {
            result.entries.truncate(MAX_SEARCH_RESULTS);
            result.truncated = true;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use async_trait::async_trait;
    use lar_domain::files::{Entry, EntryKind, RelativePath};

    use super::*;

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
        let result = SearchFiles::new(Arc::new(Many)).execute(&query).await.unwrap();
        assert_eq!(
            (result.entries.len(), result.truncated),
            (MAX_SEARCH_RESULTS, true)
        );
    }
}
