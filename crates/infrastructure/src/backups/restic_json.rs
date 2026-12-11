//! Reads what `restic --json` prints.

use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::backups::{CopyStats, Snapshot, SnapshotId, Subject};
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

fn bad(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("restic", format!("unexpected output: {e}"))
}

#[derive(Deserialize)]
struct Summary {
    message_type: String,
    snapshot_id: Option<String>,
    #[serde(default)]
    data_added: u64,
}

/// The `summary` line `restic backup --json` ends with.
pub(super) fn copy_stats(stdout: &str) -> Result<CopyStats, DomainError> {
    let summary = stdout
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Summary>(line).ok())
        .find(|s| s.message_type == "summary")
        .ok_or_else(|| bad("no summary"))?;
    let id = summary.snapshot_id.ok_or_else(|| bad("no snapshot id"))?;
    Ok(CopyStats {
        snapshot: SnapshotId::parse(&id).map_err(bad)?,
        added_bytes: summary.data_added,
    })
}

#[derive(Deserialize)]
struct RawSnapshot {
    id: String,
    time: String,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    summary: Option<RawSummary>,
}

#[derive(Deserialize)]
struct RawSummary {
    total_bytes_processed: Option<u64>,
}

/// `restic snapshots --json`: the snapshots LarOS tagged, newest first.
pub(super) fn snapshots(stdout: &str) -> Result<Vec<Snapshot>, DomainError> {
    let raw: Vec<RawSnapshot> = serde_json::from_str(stdout.trim()).map_err(bad)?;
    let mut list = Vec::new();
    for s in raw {
        let Some(subject) = s.tags.iter().find_map(|t| Subject::from_tag(t)) else {
            continue;
        };
        let time: SystemTime = OffsetDateTime::parse(&s.time, &Rfc3339).map_err(bad)?.into();
        list.push(Snapshot {
            id: SnapshotId::parse(&s.id).map_err(bad)?,
            subject,
            time,
            paths: s.paths,
            size_bytes: s.summary.and_then(|m| m.total_bytes_processed),
        });
    }
    list.sort_by_key(|s| std::cmp::Reverse(s.time));
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_backup_summary() {
        let out = "{\"message_type\":\"status\",\"percent_done\":0.5}\n\
            {\"message_type\":\"summary\",\"data_added\":1053,\"snapshot_id\":\"f71adb4c3114c53e3a9be6438f9035167b9177c3d41fbddfc596af238627c559\"}\n";
        let stats = copy_stats(out).unwrap();
        assert_eq!(stats.added_bytes, 1053);
        assert!(stats.snapshot.as_str().starts_with("f71adb4c"));
        assert!(copy_stats("{\"message_type\":\"status\"}").is_err());
    }

    #[test]
    fn keeps_our_snapshots_newest_first() {
        let out = r#"[
          {"time":"2026-12-11T04:29:34.19500474Z","paths":["/var/lib/lar"],"tags":["lar-system"],"id":"aaaaaaaa11","short_id":"aaaaaaaa"},
          {"time":"2026-12-12T04:00:00Z","paths":["/DATA/AppData/a"],"tags":["lar-app=a"],"id":"bbbbbbbb22","summary":{"total_bytes_processed":42}},
          {"time":"2026-12-12T05:00:00Z","paths":["/x"],"tags":["other"],"id":"cccccccc33"}
        ]"#;
        let list = snapshots(out).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id.as_str(), "bbbbbbbb22");
        assert_eq!(list[0].size_bytes, Some(42));
        assert_eq!(list[1].subject, Subject::System);
        assert_eq!(list[1].size_bytes, None);
    }
}
