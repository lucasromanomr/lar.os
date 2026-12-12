#![allow(clippy::unwrap_used)]

use lar_domain::backups::BackupRepeat;

use std::time::Duration;

use lar_domain::apps::AppId;
use lar_domain::backups::{AppSelection, BackupPassword, BackupSchedule, Retention};
use lar_domain::files::RelativePath;
use lar_domain::power::TimeOfDay;
use time::Weekday;

use super::*;
use crate::db;

fn plan() -> NewPlan {
    NewPlan {
        settings: PlanSettings {
            profile: lar_domain::backups::BackupProfile::Legacy,
            name: "Daily".into(),
            system: true,
            apps: AppSelection::Only(vec![AppId::parse("jellyfin").unwrap()]),
            folders: vec![RelativePath::parse("Documents").unwrap()],
            retention: Retention::default(),
            stop_apps: false,
            schedule: BackupSchedule::default(),
            restore_test: true,
        },
        folder: RelativePath::parse("Volumes/Disk/Backups").unwrap(),
        password: BackupPassword::parse("a long secret phrase").unwrap(),
    }
}

#[tokio::test]
async fn keeps_plans() {
    let store = SqlitePlanStore::new(db::memory().await.unwrap());
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let saved = store.insert(&plan(), at).await.unwrap();
    assert_eq!(saved.settings, plan().settings);
    assert_eq!(saved.created_at, at);
    assert_eq!(saved.last_test, None);
    let err = store.insert(&plan(), at).await.unwrap_err();
    assert_eq!(err.code(), Some("backup_folder_in_use"));

    let mut settings = plan().settings;
    settings.apps = AppSelection::All;
    settings.retention = Retention::new(1, 0, 0, 0).unwrap();
    settings.schedule = BackupSchedule {
        enabled: true,
        repeat: BackupRepeat::Weekly(Weekday::Sunday),
        time: TimeOfDay::new(2, 30).unwrap(),
    };
    settings.restore_test = false;
    settings.profile = lar_domain::backups::BackupProfile::Full;
    settings.schedule.repeat = BackupRepeat::Monthly(31);
    let since = at + Duration::from_secs(50);
    store.update(saved.id, &settings, since).await.unwrap();
    let got = store.get(saved.id).await.unwrap().unwrap();
    assert_eq!(got.settings, settings);
    assert_eq!(got.password, plan().password);
    assert_eq!(got.schedule_since, since);
    assert_eq!(store.list().await.unwrap().len(), 1);
    assert!(store.delete(saved.id).await.unwrap());
    assert!(store.get(saved.id).await.unwrap().is_none());
    assert!(store.update(saved.id, &settings, since).await.is_err());
}

#[tokio::test]
async fn keeps_the_newest_test() {
    let store = SqlitePlanStore::new(db::memory().await.unwrap());
    let saved = store.insert(&plan(), SystemTime::UNIX_EPOCH).await.unwrap();
    let app = Subject::App(AppId::parse("jellyfin").unwrap());
    let test = RestoreTest {
        at: SystemTime::UNIX_EPOCH + Duration::from_secs(5000),
        outcome: TestOutcome::Failed {
            code: "backup_test_stale_items".into(),
        },
        restored: Some(Subject::System),
        stale: vec![app],
    };
    store.record_test(saved.id, &test).await.unwrap();
    assert_eq!(store.get(saved.id).await.unwrap().unwrap().last_test, Some(test));
}
