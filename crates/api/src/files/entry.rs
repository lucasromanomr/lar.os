use std::time::{SystemTime, UNIX_EPOCH};

use lar_domain::files::{Entry, EntryKind};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

/// One item of a folder, as every files endpoint returns it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EntryDto {
    pub name: String,
    /// Relative to the files root, `/`-separated.
    pub path: String,
    pub kind: EntryKindDto,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// RFC 3339, UTC.
    pub modified: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum EntryKindDto {
    File,
    Dir,
    Symlink,
}

impl From<EntryKind> for EntryKindDto {
    fn from(kind: EntryKind) -> Self {
        match kind {
            EntryKind::File => Self::File,
            EntryKind::Dir => Self::Dir,
            EntryKind::Symlink => Self::Symlink,
        }
    }
}

impl From<Entry> for EntryDto {
    fn from(e: Entry) -> Self {
        Self {
            name: e.name,
            path: e.path.to_string(),
            kind: e.kind.into(),
            size_bytes: e.size_bytes,
            modified: rfc3339(e.modified),
        }
    }
}

/// Whole seconds in UTC; times before 1970 or past year 9999 clamp to the epoch.
pub(super) fn rfc3339(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    OffsetDateTime::from_unix_timestamp(secs)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn formats_utc_seconds() {
        let t = UNIX_EPOCH + Duration::from_millis(1_700_000_000_500);
        assert_eq!(rfc3339(t), "2023-11-14T22:13:20Z");
        assert_eq!(
            rfc3339(UNIX_EPOCH - Duration::from_secs(5)),
            "1970-01-01T00:00:00Z"
        );
    }
}
