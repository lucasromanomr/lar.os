#![allow(clippy::unwrap_used)]

use std::time::{Duration, SystemTime};

use super::*;
use crate::apps::AppId;
use crate::backups::{
    AppSelection, BackupPassword, BackupSchedule, PlanId, PlanSettings, Retention, SnapshotId,
};
use crate::files::RelativePath;

const DAY: Duration = Duration::from_secs(86_400);

fn t0() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

fn plan(restore_test: bool, last_test: Option<SystemTime>) -> BackupPlan {
    BackupPlan {
        id: PlanId(1),
        settings: PlanSettings {
            profile: crate::backups::BackupProfile::Legacy,
            name: "P".into(),
            system: true,
            apps: AppSelection::All,
            folders: vec![],
            retention: Retention::default(),
            stop_apps: true,
            schedule: BackupSchedule::default(),
            restore_test,
        },
        folder: RelativePath::parse("B").unwrap(),
        password: BackupPassword::parse("twelve chars").unwrap(),
        created_at: t0(),
        schedule_since: t0(),
        last_test: last_test.map(|at| RestoreTest {
            at,
            outcome: TestOutcome::Passed,
            restored: None,
            stale: vec![],
        }),
    }
}

#[test]
fn a_test_is_due_monthly_when_turned_on() {
    assert!(!plan(true, None).settings.schedule.enabled);
    assert!(!test_due(&plan(true, None), t0() + 29 * DAY));
    assert!(test_due(&plan(true, None), t0() + 30 * DAY));
    assert!(!test_due(&plan(true, Some(t0() + 20 * DAY)), t0() + 31 * DAY));
    assert!(!test_due(&plan(false, None), t0() + 90 * DAY));
}

fn snap(id: &str, subject: Subject, days: u64, size: Option<u64>) -> Snapshot {
    Snapshot {
        id: SnapshotId::parse(id).unwrap(),
        subject,
        time: t0() + DAY * u32::try_from(days).unwrap(),
        paths: vec![],
        size_bytes: size,
    }
}

#[test]
fn prefers_the_newest_settings_copy() {
    let app = Subject::App(AppId::parse("a").unwrap());
    let snaps = [
        snap("aaaaaaa1", Subject::System, 1, None),
        snap("aaaaaaa2", Subject::System, 2, None),
        snap("aaaaaaa3", app, 3, Some(10)),
    ];
    assert_eq!(pick_test_snapshot(&snaps).unwrap().id.to_string(), "aaaaaaa2");
}

#[test]
fn otherwise_the_smallest_newest_copy_that_fits() {
    let a = Subject::App(AppId::parse("a").unwrap());
    let b = Subject::App(AppId::parse("b").unwrap());
    let snaps = [
        snap("bbbbbbb1", a.clone(), 1, Some(5)),
        snap("bbbbbbb2", a, 2, Some(500)),
        snap("bbbbbbb3", b.clone(), 2, Some(MAX_TEST_RESTORE_BYTES + 1)),
    ];
    assert_eq!(pick_test_snapshot(&snaps).unwrap().id.to_string(), "bbbbbbb2");
    assert!(pick_test_snapshot(&[snap("ccccccc1", b, 1, None)]).is_none());
}
