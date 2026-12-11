use super::*;
use crate::automations::{Action, AutomationName, Metric, Outcome, Weekdays};

fn auto(trigger: Trigger) -> Automation {
    Automation {
        id: 1,
        name: AutomationName::new("test").unwrap(),
        trigger,
        action: Action::Notify,
        enabled: true,
        last: None,
    }
}

fn at(now: i64, local_minute: u16, weekday: u8) -> Moment {
    Moment {
        now,
        local_minute,
        weekday,
        readings: Readings::default(),
        apps: vec![],
    }
}

#[test]
fn daily_fires_once_at_its_minute_even_when_a_check_slips() {
    let mut w = Watch::default();
    let mut a = auto(Trigger::daily(8 * 60, Weekdays::new(1).unwrap()).unwrap());
    assert!(!w.due(&a, &at(0, 8 * 60 - 1, 0)));
    // The check landed a minute late: still due.
    assert!(w.due(&a, &at(120, 8 * 60 + 1, 0)));
    a.last = Some(Outcome { at: 120, error: None });
    assert!(!w.due(&a, &at(150, 8 * 60 + 1, 0)));
    // Tuesday is not picked.
    a.last = None;
    assert!(!w.due(&a, &at(86_400, 8 * 60, 1)));
}

#[test]
fn just_before_midnight_counts_for_the_day_it_was() {
    let mut w = Watch::default();
    let a = auto(Trigger::daily(23 * 60 + 59, Weekdays::new(1).unwrap()).unwrap());
    // 00:00 on Tuesday is one minute after 23:59 on Monday.
    assert!(w.due(&a, &at(0, 0, 1)));
}

#[test]
fn every_counts_from_the_first_check_then_from_each_run() {
    let mut w = Watch::default();
    let a = auto(Trigger::every(1).unwrap());
    assert!(!w.due(&a, &at(1000, 0, 0)));
    assert!(!w.due(&a, &at(4000, 0, 0)));
    assert!(w.due(&a, &at(4600, 0, 0)));
    assert!(!w.due(&a, &at(4660, 0, 0)));
}

#[test]
fn above_waits_for_the_hold_and_rearms_after_dropping() {
    let mut w = Watch::default();
    let a = auto(Trigger::above(Metric::Cpu, 80.0, 2).unwrap());
    let cpu = |now, v| Moment {
        readings: Readings {
            cpu: v,
            ..Readings::default()
        },
        ..at(now, 0, 0)
    };
    assert!(!w.due(&a, &cpu(0, 90.0)));
    assert!(!w.due(&a, &cpu(60, 95.0)));
    assert!(w.due(&a, &cpu(120, 95.0)));
    assert!(!w.due(&a, &cpu(180, 95.0)));
    assert!(!w.due(&a, &cpu(240, 10.0)));
    assert!(!w.due(&a, &cpu(300, 90.0)));
    assert!(w.due(&a, &cpu(420, 90.0)));
}

#[test]
fn temperature_without_a_sensor_never_fires() {
    let mut w = Watch::default();
    let a = auto(Trigger::above(Metric::Temperature, 30.0, 1).unwrap());
    assert!(!w.due(&a, &at(0, 0, 0)));
    assert!(!w.due(&a, &at(600, 0, 0)));
}

#[test]
fn app_down_fires_on_the_change_only() {
    let mut w = Watch::default();
    let app = AppId::parse("immich").unwrap();
    let a = auto(Trigger::AppDown { app: app.clone() });
    let with = |now, s| Moment {
        apps: vec![(app.clone(), s)],
        ..at(now, 0, 0)
    };
    assert!(!w.due(&a, &with(0, AppStatus::Stopped)));
    assert!(!w.due(&a, &with(60, AppStatus::Running)));
    // Docker not answering is not "down".
    assert!(!w.due(&a, &with(120, AppStatus::Unknown)));
    assert!(w.due(&a, &with(180, AppStatus::Restarting)));
    assert!(!w.due(&a, &with(240, AppStatus::Stopped)));
}

#[test]
fn disabled_automations_keep_watching_without_firing() {
    let mut w = Watch::default();
    let mut a = auto(Trigger::above(Metric::Disk, 90.0, 1).unwrap());
    a.enabled = false;
    let disk = |now| Moment {
        readings: Readings {
            disk: 95.0,
            ..Readings::default()
        },
        ..at(now, 0, 0)
    };
    assert!(!w.due(&a, &disk(0)));
    assert!(!w.due(&a, &disk(60)));
    a.enabled = true;
    // The stretch over the limit was already seen: no fire on old news.
    assert!(!w.due(&a, &disk(120)));
}
