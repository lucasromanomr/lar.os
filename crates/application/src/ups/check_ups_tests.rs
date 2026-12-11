#![allow(clippy::unwrap_used)]

use lar_domain::power::PowerAction;

use super::super::fakes::World;
use super::super::{GetUps, NutState, SetUpUps, UpdateUpsSettings};
use super::*;
use crate::power::PowerActionGate;
use crate::power::fakes::FakePower;

fn check(world: &World) -> (CheckUps, Arc<FakePower>) {
    let power = Arc::new(FakePower::new(false));
    (
        CheckUps::new(
            world.deps(),
            RequestPowerAction::new(power.clone(), PowerActionGate::default()),
        ),
        power,
    )
}

#[tokio::test]
async fn warns_on_a_cut_and_powers_off_at_the_limit() {
    let w = World::default();
    let (check, power) = check(&w);
    check.execute().await.unwrap();
    w.reading(false, 100);
    check.execute().await.unwrap();
    w.reading(true, 80);
    check.execute().await.unwrap();
    assert!(power.runs().is_empty());
    w.reading(true, 30);
    check.execute().await.unwrap();
    check.execute().await.unwrap();
    assert_eq!(power.runs(), [PowerAction::Shutdown]);
    assert_eq!(w.notices(), ["ups_on_battery", "ups_shutting_down"]);
}

#[tokio::test]
async fn a_failed_power_off_is_retried_without_a_new_notice() {
    let w = World::default();
    let power = Arc::new(FakePower::new(true));
    let check = CheckUps::new(
        w.deps(),
        RequestPowerAction::new(power.clone(), PowerActionGate::default()),
    );
    w.reading(true, 10);
    for _ in 0..3 {
        check.execute().await.unwrap();
    }
    assert_eq!(power.runs(), [PowerAction::Shutdown, PowerAction::Shutdown]);
    assert_eq!(w.notices(), ["ups_on_battery", "ups_shutting_down"]);
}

#[tokio::test]
async fn screen_shows_nut_state_and_saves_settings() {
    let w = World::default();
    assert_eq!(
        GetUps::new(w.deps()).execute().await.unwrap().nut,
        NutState::Missing
    );
    let set_up = SetUpUps::new(w.deps()).execute().await.unwrap();
    assert!(matches!(set_up.nut, NutState::Ready(d) if d.name == "lar"));
    let update = UpdateUpsSettings::new(w.deps());
    assert_eq!(
        update.execute(true, 5).await.unwrap_err().code(),
        Some("ups_threshold_invalid")
    );
    update.execute(false, 40).await.unwrap();
    assert!(!GetUps::new(w.deps()).execute().await.unwrap().settings.shutdown);
}
