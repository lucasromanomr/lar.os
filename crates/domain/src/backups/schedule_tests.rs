#![allow(clippy::unwrap_used)]

use std::time::{Duration, SystemTime};

use time::macros::datetime;
use time::{UtcOffset, Weekday};

use super::*;
use crate::backups::SnapshotId;

const BRT: UtcOffset = match UtcOffset::from_hms(-3, 0, 0) {
    Ok(o) => o,
    Err(_) => UtcOffset::UTC,
};

fn daily(h: u8) -> BackupSchedule {
    BackupSchedule {
        enabled: true,
        repeat: BackupRepeat::Daily,
        time: TimeOfDay::new(h, 0).unwrap(),
    }
}

fn at(t: time::OffsetDateTime) -> SystemTime {
    t.into()
}

#[test]
fn finds_the_last_scheduled_moment_in_local_time() {
    // 2026-12-11 is a Friday.
    let now = datetime!(2026-12-11 12:00 UTC);
    assert_eq!(
        daily(3).last_occurrence(now, BRT),
        Some(datetime!(2026-12-11 06:00 UTC))
    );
    assert_eq!(
        daily(10).last_occurrence(now, BRT),
        Some(datetime!(2026-12-10 13:00 UTC))
    );
    let weekly = BackupSchedule {
        repeat: BackupRepeat::Weekly(Weekday::Sunday),
        ..daily(3)
    };
    assert_eq!(
        weekly.last_occurrence(now, BRT),
        Some(datetime!(2026-12-06 06:00 UTC))
    );
    assert_eq!(BackupSchedule::default().last_occurrence(now, BRT), None);
    assert_eq!(
        weekly.next_occurrence(now, BRT),
        Some(datetime!(2026-12-13 06:00 UTC))
    );
    assert_eq!(
        daily(10).next_occurrence(now, BRT),
        Some(datetime!(2026-12-11 13:00 UTC))
    );
}

#[test]
fn is_due_once_per_occurrence_and_catches_up() {
    let s = daily(3);
    let created = at(datetime!(2026-12-01 00:00 UTC));
    let now = at(datetime!(2026-12-11 12:00 UTC));
    assert!(s.is_due(created, None, now, BRT));
    assert!(s.is_due(created, Some(at(datetime!(2026-12-10 06:00 UTC))), now, BRT));
    assert!(!s.is_due(created, Some(at(datetime!(2026-12-11 06:00 UTC))), now, BRT));
    // A plan made after today's moment waits for tomorrow's.
    assert!(!s.is_due(at(datetime!(2026-12-11 07:00 UTC)), None, now, BRT));
}

#[test]
fn flags_missing_and_old_copies() {
    let app = Subject::App(crate::apps::AppId::parse("a").unwrap());
    let now = at(datetime!(2026-12-11 12:00 UTC));
    let snap = |subject: Subject, age_days: u64| Snapshot {
        id: SnapshotId::parse("abcdef12").unwrap(),
        subject,
        time: now - Duration::from_secs(age_days * 86_400),
        paths: vec![],
        size_bytes: None,
    };
    let snaps = [
        snap(Subject::System, 1),
        snap(app.clone(), 3),
        snap(app.clone(), 10),
    ];
    let subjects = [
        Subject::System,
        app.clone(),
        Subject::Folder(crate::files::RelativePath::parse("D").unwrap()),
    ];
    let stale = stale_items(&subjects, &snaps, now, daily(3).max_age());
    assert_eq!(stale.len(), 2);
    assert_eq!(stale[0], app);
    assert_eq!(stale_items(&subjects[..2], &snaps, now, None), vec![]);
}

#[test]
fn monthly_uses_the_last_day_of_short_months() {
    let schedule = BackupSchedule {
        repeat: BackupRepeat::Monthly(31),
        ..daily(3)
    };
    assert_eq!(
        schedule.next_occurrence(datetime!(2027-02-01 00:00 UTC), UtcOffset::UTC),
        Some(datetime!(2027-02-28 03:00 UTC))
    );
    assert_eq!(
        schedule.next_occurrence(datetime!(2028-02-01 00:00 UTC), UtcOffset::UTC),
        Some(datetime!(2028-02-29 03:00 UTC))
    );
    assert_eq!(
        schedule.last_occurrence(datetime!(2027-03-01 00:00 UTC), UtcOffset::UTC),
        Some(datetime!(2027-02-28 03:00 UTC))
    );
    assert_eq!(schedule.max_age(), Some(Duration::from_secs(32 * 86_400)));
}
