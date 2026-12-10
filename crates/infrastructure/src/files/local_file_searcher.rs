//! Search by name below a folder of the files root, walking the disk breadth first.

use std::path::Path;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{FileSearcher, SearchQuery, SearchResult};

use super::jail::{Jail, entry_from};
use super::tree_walk::walk_tree;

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
        tokio::task::spawn_blocking(move || {
            walk_tree(start, owned.dir.clone(), |_, name, meta, path| {
                owned.matches_name(name) && owned.accepts(&entry_from(path.clone(), meta))
            })
        })
        .await
        .map_err(|e| DomainError::external("files search", e))
    }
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
