//! Reads a store archive of either supported layout into a catalog: an
//! `umbrel-app.yml` anywhere makes it a manifest-based store, an
//! `apps/<id>/docker-compose.json` a JSON store; otherwise it is read as a
//! Compose store. Blocking: call it from `spawn_blocking`.

use std::io::{Read, Seek};
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::store::{FetchedCatalog, SourceKind};

use super::{casaos_archive, runtipi_archive, store_archive, umbrel_archive};

/// Builds the catalog of the archive, its apps marked with `store_id`.
/// `source_url` is where it came from, used to link files the archive holds.
pub(crate) fn read_catalog<R: Read + Seek>(
    archive: R,
    store_id: &str,
    source_url: &str,
    etag: Option<String>,
    fetched_at: SystemTime,
) -> Result<FetchedCatalog, DomainError> {
    let found = store_archive::collect(archive, |p| {
        casaos_archive::wants(p) || umbrel_archive::wants(p) || runtipi_archive::wants(p)
    })?;
    if umbrel_archive::is_umbrel(&found.files) {
        let catalog = umbrel_archive::into_catalog(&found.files, store_id, source_url, etag, fetched_at)?;
        return Ok(FetchedCatalog {
            catalog,
            kind: SourceKind::Umbrel,
        });
    }
    if runtipi_archive::is_runtipi(&found.files) {
        let catalog = runtipi_archive::into_catalog(&found.files, store_id, source_url, etag, fetched_at)?;
        return Ok(FetchedCatalog {
            catalog,
            kind: SourceKind::Runtipi,
        });
    }
    let catalog = casaos_archive::into_catalog(&found.files, store_id, etag, fetched_at)?;
    Ok(FetchedCatalog {
        catalog,
        kind: SourceKind::Casaos,
    })
}
