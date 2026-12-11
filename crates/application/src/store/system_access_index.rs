//! Which apps of the joined catalog ask for system access, worked out once per
//! catalog: reading every Compose file costs too much to repeat on each listing.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use lar_domain::store::{AppId, Catalog};

/// Ids of the apps that ask for system access.
type AccessIds = Arc<HashSet<AppId>>;

/// Remembers the answer for the last catalog it saw; a new catalog (after a
/// refresh or a source change) is read again.
#[derive(Debug, Default)]
pub struct SystemAccessIndex {
    memo: Mutex<Option<(Arc<Catalog>, AccessIds)>>,
}

impl SystemAccessIndex {
    /// Ids of the apps in `catalog` that ask for system access.
    pub fn of(&self, catalog: &Arc<Catalog>) -> AccessIds {
        // shortcut: the first listing after a catalog change reads every file
        // (a few hundred milliseconds for two thousand apps on the Pi) while holding the
        // lock, so concurrent listings wait instead of repeating the work.
        let mut memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((seen, ids)) = memo.as_ref()
            && Arc::ptr_eq(seen, catalog)
        {
            return ids.clone();
        }
        let ids: AccessIds = Arc::new(
            catalog
                .apps()
                .iter()
                .filter(|a| a.asks_for_system_access())
                .map(|a| a.id.clone())
                .collect(),
        );
        *memo = Some((catalog.clone(), ids.clone()));
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::catalog;
    use super::*;

    #[test]
    fn reads_a_catalog_once_and_a_new_one_again() {
        let index = SystemAccessIndex::default();
        let first = Arc::new(catalog("v1"));
        let a = index.of(&first);
        assert!(Arc::ptr_eq(&a, &index.of(&first)));
        assert_eq!(a.iter().map(AppId::as_str).collect::<Vec<_>>(), ["pihole"]);
        let b = index.of(&Arc::new(catalog("v2")));
        assert!(!Arc::ptr_eq(&a, &b));
    }
}
