#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::power::{self, PowerState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::power::{
    AddWolDevice, EnergyLedger, GetEnergySettings, GetEnergyUsage, GetPowerNow, GetPowerSchedule,
    ListWolDevices, PowerActionGate, RecordEnergySample, RemoveWolDevice, RequestPowerAction,
    UpdateEnergySettings, UpdatePowerSchedule, WakeWolDevice,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::power::{
    EnergySettings, EnergySettingsStore, EnergyStore, HourEnergy, LocalOffset, MacAddress, MeterValue,
    NewWolDevice, PowerAction, PowerControl, PowerMeter, PowerSchedule, PowerScheduleStore, PowerSource,
    WakeSender, WolDevice, WolDeviceStore,
};
use serde_json::{Value, json};
use time::UtcOffset;
use tower::ServiceExt;

/// Thursday 2026-12-10T12:00:00Z.
const NOW: u64 = 1_796_904_000;

// ---- fake power ports -------------------------------------------------------

/// Records actions; never touches the machine.
#[derive(Default)]
struct Power {
    runs: Mutex<Vec<PowerAction>>,
    fail: bool,
}

#[async_trait]
impl PowerControl for Power {
    async fn run(&self, action: PowerAction) -> Result<(), DomainError> {
        self.runs.lock().unwrap().push(action);
        if self.fail {
            Err(DomainError::Unavailable("systemctl"))
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
struct Schedule(Mutex<PowerSchedule>);

#[async_trait]
impl PowerScheduleStore for Schedule {
    async fn load(&self) -> Result<PowerSchedule, DomainError> {
        Ok(*self.0.lock().unwrap())
    }
    async fn save(&self, s: &PowerSchedule) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = *s;
        Ok(())
    }
}

struct SaoPaulo;

#[async_trait]
impl LocalOffset for SaoPaulo {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        Ok(UtcOffset::from_hms(-3, 0, 0).unwrap())
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
    }
}

#[derive(Default)]
struct Devices(Mutex<Vec<WolDevice>>);

#[async_trait]
impl WolDeviceStore for Devices {
    async fn list(&self) -> Result<Vec<WolDevice>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn add(&self, d: &NewWolDevice) -> Result<WolDevice, DomainError> {
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|x| x.mac == d.mac) {
            return Err(DomainError::Conflict(format!("{} is already saved", d.mac)));
        }
        let saved = WolDevice {
            id: i64::try_from(all.len()).unwrap() + 1,
            name: d.name.clone(),
            mac: d.mac,
            created_at: SystemTime::UNIX_EPOCH,
        };
        all.push(saved.clone());
        Ok(saved)
    }
    async fn get(&self, id: i64) -> Result<WolDevice, DomainError> {
        let all = self.0.lock().unwrap();
        all.iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| DomainError::NotFound(format!("device {id}")))
    }
    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let n = all.len();
        all.retain(|d| d.id != id);
        if all.len() == n {
            return Err(DomainError::NotFound(format!("device {id}")));
        }
        Ok(())
    }
}

#[derive(Default)]
struct Sender(Mutex<Vec<MacAddress>>);

#[async_trait]
impl WakeSender for Sender {
    async fn send(&self, mac: &MacAddress) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(*mac);
        Ok(())
    }
}

struct Meter;

#[async_trait]
impl PowerMeter for Meter {
    fn source(&self) -> PowerSource {
        PowerSource::PiPmic
    }
    async fn read(&self) -> Result<MeterValue, DomainError> {
        Ok(MeterValue::Watts(6.428))
    }
}

#[derive(Default)]
struct Energy(Mutex<Vec<HourEnergy>>);

#[async_trait]
impl EnergyStore for Energy {
    async fn add_hours(&self, hours: &[HourEnergy]) -> Result<(), DomainError> {
        self.0.lock().unwrap().extend_from_slice(hours);
        Ok(())
    }
    async fn hours_between(&self, from: i64, to: i64) -> Result<Vec<HourEnergy>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|h| (from..to).contains(&h.hour_start))
            .copied()
            .collect())
    }
    async fn prune_before(&self, _before: i64) -> Result<u64, DomainError> {
        Ok(0)
    }
}

#[derive(Default)]
struct Settings(Mutex<Option<EnergySettings>>);

#[async_trait]
impl EnergySettingsStore for Settings {
    async fn load(&self) -> Result<EnergySettings, DomainError> {
        Ok(self.0.lock().unwrap().clone().unwrap_or_default())
    }
    async fn save(&self, s: &EnergySettings) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(s.clone());
        Ok(())
    }
}

struct Fakes {
    power: Arc<Power>,
    sender: Arc<Sender>,
    energy: Arc<Energy>,
    record: RecordEnergySample,
}

fn state_with(power: Power) -> (PowerState, Fakes) {
    let power = Arc::new(power);
    let schedule = Arc::new(Schedule::default());
    let devices = Arc::new(Devices::default());
    let sender = Arc::new(Sender::default());
    let energy = Arc::new(Energy::default());
    let settings = Arc::new(Settings::default());
    let meter = Arc::new(Meter);
    let ledger = EnergyLedger::default();
    let get_schedule = GetPowerSchedule::new(schedule.clone(), Arc::new(SaoPaulo), Arc::new(Fixed));
    let state = PowerState {
        request: RequestPowerAction::new(power.clone(), PowerActionGate::default()),
        action_delay: Duration::ZERO,
        get_schedule: get_schedule.clone(),
        update_schedule: UpdatePowerSchedule::new(schedule, get_schedule),
        list_devices: ListWolDevices::new(devices.clone()),
        add_device: AddWolDevice::new(devices.clone()),
        remove_device: RemoveWolDevice::new(devices.clone()),
        wake_device: WakeWolDevice::new(devices, sender.clone()),
        now: GetPowerNow::new(ledger.clone()),
        energy: GetEnergyUsage::new(
            energy.clone(),
            settings.clone(),
            Arc::new(SaoPaulo),
            meter.clone(),
            Arc::new(Fixed),
            ledger.clone(),
        ),
        get_energy_settings: GetEnergySettings::new(settings.clone()),
        update_energy_settings: UpdateEnergySettings::new(settings.clone()),
    };
    let record = RecordEnergySample::new(meter, settings, energy.clone(), Arc::new(Fixed), ledger);
    (
        state,
        Fakes {
            power,
            sender,
            energy,
            record,
        },
    )
}

fn app(state: PowerState) -> axum::Router {
    axum::Router::new().nest("/api/v1/power", power::routes(state))
}

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Waits until the background action ran (it runs after the response).
async fn runs_after_answer(power: &Power, count: usize) -> Vec<PowerAction> {
    for _ in 0..200 {
        let runs = power.runs.lock().unwrap().clone();
        if runs.len() >= count {
            return runs;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    power.runs.lock().unwrap().clone()
}

// ---- restart and shutdown ---------------------------------------------------

#[tokio::test]
async fn restart_needs_confirmation_then_runs_once() {
    let (state, fakes) = state_with(Power::default());
    let app = app(state);
    for body in [json!({}), json!({ "confirm": false })] {
        let (status, json) = send(&app, "POST", "/api/v1/power/restart", Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(json["code"], "invalid");
    }
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/power/restart",
        Some(json!({ "confirm": true })),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(runs_after_answer(&fakes.power, 1).await, [PowerAction::Restart]);

    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/power/shutdown",
        Some(json!({ "confirm": true })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "the restart is still pending");
    assert_eq!(json["code"], "conflict");
}

#[tokio::test]
async fn a_failed_shutdown_can_be_tried_again() {
    let (state, fakes) = state_with(Power {
        fail: true,
        ..Power::default()
    });
    let app = app(state);
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/power/shutdown",
        Some(json!({ "confirm": true })),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    runs_after_answer(&fakes.power, 1).await;
    // The failed run frees the slot right after recording the call.
    let mut status = StatusCode::CONFLICT;
    for _ in 0..200 {
        (status, _) = send(
            &app,
            "POST",
            "/api/v1/power/shutdown",
            Some(json!({ "confirm": true })),
        )
        .await;
        if status != StatusCode::CONFLICT {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(runs_after_answer(&fakes.power, 2).await.len(), 2);
}

// ---- schedule ---------------------------------------------------------------

#[tokio::test]
async fn schedule_round_trip_with_next_run() {
    let (state, _) = state_with(Power::default());
    let app = app(state);
    let (status, json) = send(&app, "GET", "/api/v1/power/schedule", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        json!({ "enabled": false, "action": "restart", "repeat": "daily", "weekday": null,
                "time": "04:00", "nextRun": null, "utcOffset": -10800 })
    );
    let body = json!({ "enabled": true, "action": "shutdown", "repeat": "weekly",
                       "weekday": "sunday", "time": "04:00" });
    let (status, json) = send(&app, "PUT", "/api/v1/power/schedule", Some(body)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["action"], "shutdown");
    assert_eq!(json["weekday"], "sunday");
    // Sunday 04:00 in Sao Paulo is 07:00 UTC.
    assert_eq!(json["nextRun"], "2026-12-13T07:00:00Z");
    let (_, again) = send(&app, "GET", "/api/v1/power/schedule", None).await;
    assert_eq!(again, json);
}

#[tokio::test]
async fn schedule_rejects_bad_input() {
    let (state, _) = state_with(Power::default());
    let app = app(state);
    for body in [
        json!({ "enabled": true, "action": "restart", "repeat": "weekly", "time": "04:00" }),
        json!({ "enabled": true, "action": "restart", "repeat": "weekly", "weekday": "Sun", "time": "04:00" }),
        json!({ "enabled": true, "action": "restart", "repeat": "monthly", "time": "04:00" }),
        json!({ "enabled": true, "action": "reboot", "repeat": "daily", "time": "04:00" }),
        json!({ "enabled": true, "action": "restart", "repeat": "daily", "time": "4:00" }),
        json!({ "enabled": true, "action": "restart", "repeat": "daily", "time": "24:00" }),
    ] {
        let (status, json) = send(&app, "PUT", "/api/v1/power/schedule", Some(body.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(json["code"], "invalid");
    }
}

// ---- Wake-on-LAN --------------------------------------------------------------

#[tokio::test]
async fn saves_wakes_and_forgets_devices() {
    let (state, fakes) = state_with(Power::default());
    let app = app(state);
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/power/wol/devices",
        Some(json!({ "name": " Desktop ", "mac": "aa-bb-cc-00-11-22" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        json,
        json!({ "id": 1, "name": "Desktop", "mac": "AA:BB:CC:00:11:22", "createdAt": "1970-01-01T00:00:00Z" })
    );
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/power/wol/devices",
        Some(json!({ "name": "Again", "mac": "AABBCC001122" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["code"], "conflict");

    let (_, list) = send(&app, "GET", "/api/v1/power/wol/devices", None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);

    let (status, _) = send(&app, "POST", "/api/v1/power/wol/devices/1/wake", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(fakes.sender.0.lock().unwrap().len(), 1);
    let (status, _) = send(&app, "POST", "/api/v1/power/wol/devices/9/wake", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send(&app, "DELETE", "/api/v1/power/wol/devices/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(&app, "DELETE", "/api/v1/power/wol/devices/1", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rejects_bad_devices() {
    let (state, _) = state_with(Power::default());
    let app = app(state);
    for body in [
        json!({ "name": "", "mac": "aa:bb:cc:00:11:22" }),
        json!({ "name": "x".repeat(65), "mac": "aa:bb:cc:00:11:22" }),
        json!({ "name": "Desk", "mac": "ff:ff:ff:ff:ff:ff" }),
        json!({ "name": "Desk", "mac": "aa:bb:cc:00:11" }),
        json!({ "name": "Desk", "mac": "aa:bb:cc:00:11:zz" }),
    ] {
        let (status, json) = send(&app, "POST", "/api/v1/power/wol/devices", Some(body.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(json["code"], "invalid");
    }
}

// ---- energy -----------------------------------------------------------------

#[tokio::test]
async fn now_waits_for_the_first_sample() {
    let (state, fakes) = state_with(Power::default());
    let app = app(state);
    let (status, json) = send(&app, "GET", "/api/v1/power/now", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
    fakes.record.execute().await.unwrap();
    let (status, json) = send(&app, "GET", "/api/v1/power/now", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        json!({ "watts": 6.43, "source": "piPmic", "includesPeripherals": false,
                "measuredAt": "2026-12-10T12:00:00Z" })
    );
}

#[tokio::test]
async fn energy_series_and_cost() {
    let (state, fakes) = state_with(Power::default());
    let h = i64::try_from(NOW).unwrap();
    fakes
        .energy
        .add_hours(&[
            HourEnergy {
                hour_start: h - 3600,
                wh: 1500.0,
            },
            HourEnergy {
                hour_start: h - 30 * 3600,
                wh: 500.0,
            },
        ])
        .await
        .unwrap();
    let app = app(state);
    let (status, json) = send(&app, "GET", "/api/v1/power/energy", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["range"], "day");
    assert_eq!(json["points"].as_array().unwrap().len(), 24);
    assert_eq!(json["points"][23]["start"], "2026-12-10T12:00:00Z");
    assert_eq!(json["points"][22]["kwh"], 1.5);
    assert_eq!(json["totalKwh"], 1.5);
    assert_eq!(json["cost"], 1.2);
    assert_eq!(json["currency"], "BRL");
    assert_eq!(json["tariffPerKwh"], 0.8);
    assert_eq!(json["source"], "piPmic");
    assert_eq!(json["includesPeripherals"], false);
    assert_eq!(json["utcOffset"], -3 * 3600);

    let (status, json) = send(&app, "GET", "/api/v1/power/energy?range=week", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["points"].as_array().unwrap().len(), 7);
    // Local days in Sao Paulo start at 03:00 UTC.
    assert_eq!(json["points"][6]["start"], "2026-12-10T03:00:00Z");
    assert_eq!(json["totalKwh"], 2.0);

    let (status, json) = send(&app, "GET", "/api/v1/power/energy?range=decade", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["code"], "invalid");
}

#[tokio::test]
async fn energy_settings_round_trip_and_validation() {
    let (state, _) = state_with(Power::default());
    let app = app(state);
    let (status, json) = send(&app, "GET", "/api/v1/power/energy/settings", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        json!({ "tariffPerKwh": 0.8, "currency": "BRL", "estimateIdleWatts": 4.0, "estimateMaxWatts": 12.0 })
    );
    let new = json!({ "tariffPerKwh": 1.1, "currency": "EUR", "estimateIdleWatts": 20.0, "estimateMaxWatts": 60.0 });
    let (status, json) = send(&app, "PUT", "/api/v1/power/energy/settings", Some(new.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json, new);
    for bad in [
        json!({ "tariffPerKwh": -1.0, "currency": "EUR", "estimateIdleWatts": 2.0, "estimateMaxWatts": 6.0 }),
        json!({ "tariffPerKwh": 1.0, "currency": "eur", "estimateIdleWatts": 2.0, "estimateMaxWatts": 6.0 }),
        json!({ "tariffPerKwh": 1.0, "currency": "EUR", "estimateIdleWatts": 9.0, "estimateMaxWatts": 6.0 }),
    ] {
        let (status, json) = send(&app, "PUT", "/api/v1/power/energy/settings", Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(json["code"], "invalid");
    }
    let (_, json) = send(&app, "GET", "/api/v1/power/energy/settings", None).await;
    assert_eq!(json, new, "rejected updates change nothing");
}

// ---- session ----------------------------------------------------------------

/// Auth ports with no users and no sessions: every protected request is anonymous.
struct NoOne;

#[async_trait]
impl UserRepository for NoOne {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}

#[async_trait]
impl SessionStore for NoOne {
    async fn create(
        &self,
        _: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn find_user(&self, _: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(None)
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl PasswordHasher for NoOne {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

impl Clock for NoOne {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

impl TokenSource for NoOne {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([1; 32]))
    }
}

#[tokio::test]
async fn needs_a_session() {
    let no = Arc::new(NoOne);
    let authenticate = Authenticate::new(no.clone(), no.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(no.clone(), authenticate.clone()),
        setup: SetupAdmin::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        login: Login::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        logout: Logout::new(no),
        authenticate,
    };
    let (state, fakes) = state_with(Power::default());
    let app = protect(app(state), auth);
    let confirm = Some(json!({ "confirm": true }));
    for (method, uri, body) in [
        ("POST", "/api/v1/power/restart", confirm.clone()),
        ("POST", "/api/v1/power/shutdown", confirm),
        ("GET", "/api/v1/power/schedule", None),
        ("PUT", "/api/v1/power/schedule", Some(json!({}))),
        ("GET", "/api/v1/power/wol/devices", None),
        ("POST", "/api/v1/power/wol/devices", Some(json!({}))),
        ("DELETE", "/api/v1/power/wol/devices/1", None),
        ("POST", "/api/v1/power/wol/devices/1/wake", None),
        ("GET", "/api/v1/power/now", None),
        ("GET", "/api/v1/power/energy?range=day", None),
        ("GET", "/api/v1/power/energy/settings", None),
        ("PUT", "/api/v1/power/energy/settings", Some(json!({}))),
    ] {
        let (status, json) = send(&app, method, uri, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(json["code"], "unauthorized");
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(
        fakes.power.runs.lock().unwrap().is_empty(),
        "nothing ran without a session"
    );
}
