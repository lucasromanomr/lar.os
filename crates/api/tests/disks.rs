#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::disks::{self, DisksState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::disks::{
    DismissDiskAlert, GetDiskHealth, ListDiskAlerts, ListDisks, MountLock, MountPartition, UnmountPartition,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::disks::{
    AlertStore, AtaCounters, BlockDeviceProbe, Disk, DiskAlert, DiskName, Filesystem, Health, HealthCache,
    HealthIssue, HealthSnapshot, HealthStatus, Mounter, NewDiskAlert, Partition, SmartData, SmartDetails,
    SmartReader, SmartReport, Transport, VolumeName,
};
use tower::ServiceExt;

// ---- fake disk ports --------------------------------------------------------

fn name(s: &str) -> DiskName {
    DiskName::parse(s).unwrap()
}

fn partition(n: &str, fs: &str, mount: Option<&str>) -> Partition {
    Partition {
        name: name(n),
        fs_type: Some(fs.into()),
        label: Some("Photos".into()),
        uuid: Some("1234-ABCD".into()),
        size_bytes: 64_000_000_000,
        mount_point: mount.map(PathBuf::from),
        other_mounts: Vec::new(),
        total_bytes: mount.map(|_| 64_000_000_000),
        used_bytes: mount.map(|_| 1_000),
    }
}

/// NVMe root, internal SATA HDD, USB stick.
fn machine() -> Vec<Disk> {
    vec![
        Disk {
            name: name("nvme0n1"),
            model: Some("Samsung 980".into()),
            serial: Some("S5G".into()),
            size_bytes: 512_000_000_000,
            transport: Transport::Nvme,
            rotational: false,
            removable: false,
            partitions: vec![partition("nvme0n1p2", "ext4", Some("/"))],
        },
        Disk {
            name: name("sdb"),
            model: Some("WD Red".into()),
            serial: Some("WD1".into()),
            size_bytes: 4_000_000_000_000,
            transport: Transport::Sata,
            rotational: true,
            removable: false,
            partitions: vec![partition("sdb1", "ext4", None)],
        },
        Disk {
            name: name("sda"),
            model: Some("Ultra Fit".into()),
            serial: None,
            size_bytes: 64_000_000_000,
            transport: Transport::Usb,
            rotational: false,
            removable: true,
            partitions: vec![partition("sda1", "exfat", None)],
        },
    ]
}

struct Probe(Mutex<Vec<Disk>>);

#[async_trait]
impl BlockDeviceProbe for Probe {
    async fn disks(&self) -> Result<Vec<Disk>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
}

struct Smart;

#[async_trait]
impl SmartReader for Smart {
    async fn read(&self, disk: &Disk) -> Result<SmartData, DomainError> {
        if disk.name.as_str() == "sdb" {
            return Err(DomainError::Unavailable("smartctl"));
        }
        Ok(SmartData::Supported(SmartReport {
            passed: Some(true),
            temperature_celsius: Some(38),
            power_on_hours: Some(1200),
            details: SmartDetails::Ata(AtaCounters {
                reallocated_sectors: Some(8),
                ..AtaCounters::default()
            }),
        }))
    }
}

/// Mounts under `/DATA/Volumes` and updates the probe the way the kernel would.
struct FakeMounter(Arc<Probe>);

#[async_trait]
impl Mounter for FakeMounter {
    async fn mount(
        &self,
        partition: &DiskName,
        _fs: Filesystem,
        volume: &VolumeName,
    ) -> Result<PathBuf, DomainError> {
        let at = Path::new("/DATA/Volumes").join(volume.as_str());
        let mut disks = self.0.0.lock().unwrap();
        for p in disks.iter_mut().flat_map(|d| d.partitions.iter_mut()) {
            if &p.name == partition {
                p.mount_point = Some(at.clone());
            }
        }
        Ok(at)
    }

    async fn unmount(&self, mount_point: &Path) -> Result<(), DomainError> {
        let mut disks = self.0.0.lock().unwrap();
        for p in disks.iter_mut().flat_map(|d| d.partitions.iter_mut()) {
            if p.mount_point.as_deref() == Some(mount_point) {
                p.mount_point = None;
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Alerts(Mutex<Vec<DiskAlert>>);

#[async_trait]
impl AlertStore for Alerts {
    async fn record(&self, a: NewDiskAlert) -> Result<DiskAlert, DomainError> {
        let mut all = self.0.lock().unwrap();
        let alert = DiskAlert {
            id: i64::try_from(all.len()).unwrap() + 1,
            disk: a.disk,
            model: a.model,
            serial: a.serial,
            previous: a.previous,
            current: a.current,
            issues: a.issues,
            created_at: a.created_at,
            dismissed: false,
        };
        all.push(alert.clone());
        Ok(alert)
    }
    async fn recent(&self, limit: u32) -> Result<Vec<DiskAlert>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .rev()
            .take(limit as usize)
            .cloned()
            .collect())
    }
    async fn dismiss(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = all
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("alert {id}")))?;
        a.dismissed = true;
        Ok(())
    }
    async fn last_status(&self, _disk: &DiskName) -> Result<Option<HealthStatus>, DomainError> {
        Ok(None)
    }
}

struct Cache(Mutex<HealthSnapshot>);

impl HealthCache for Cache {
    fn latest(&self) -> HealthSnapshot {
        self.0.lock().unwrap().clone()
    }
    fn publish(&self, snapshot: HealthSnapshot) {
        *self.0.lock().unwrap() = snapshot;
    }
}

fn state() -> DisksState {
    let probe = Arc::new(Probe(Mutex::new(machine())));
    let mounter = Arc::new(FakeMounter(probe.clone()));
    let mut snapshot = HealthSnapshot {
        checked_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
        ..HealthSnapshot::default()
    };
    snapshot.disks.insert(
        name("sdb"),
        Health::from_issues(
            vec![HealthIssue::ReallocatedSectors(8)],
            Some(41),
            Some(9000),
            vec![],
        ),
    );
    let cache = Arc::new(Cache(Mutex::new(snapshot)));
    let alerts = Arc::new(Alerts::default());
    let lock = MountLock::default();
    DisksState {
        list: ListDisks::new(probe.clone(), cache, vec!["/".into(), "/var/lib/lar".into()]),
        health: GetDiskHealth::new(probe.clone(), Arc::new(Smart)),
        mount: MountPartition::new(probe.clone(), mounter.clone(), lock.clone(), vec!["/".into()]),
        unmount: UnmountPartition::new(probe, mounter, lock, "/DATA/Volumes".into(), vec!["/".into()]),
        list_alerts: ListDiskAlerts::new(alerts.clone()),
        dismiss_alert: DismissDiskAlert::new(alerts),
    }
}

fn app(state: DisksState) -> axum::Router {
    axum::Router::new().nest("/api/v1/disks", disks::routes(state))
}

async fn send(app: &axum::Router, method: &str, uri: &str) -> (StatusCode, serde_json::Value) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn lists_disks_with_cached_health() {
    let (status, json) = send(&app(state()), "GET", "/api/v1/disks").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["checkedAt"], "2023-11-14T22:13:20Z");
    let disks = json["disks"].as_array().unwrap();
    assert_eq!(disks.len(), 3);
    assert_eq!(disks[0]["name"], "nvme0n1");
    assert_eq!(disks[0]["system"], true);
    assert_eq!(disks[0]["transport"], "nvme");
    assert_eq!(disks[0]["health"], serde_json::Value::Null);
    assert_eq!(disks[0]["partitions"][0]["mountPoint"], "/");
    assert_eq!(disks[0]["partitions"][0]["usedBytes"], 1000);
    let hdd = &disks[1];
    assert_eq!(hdd["sizeBytes"], 4_000_000_000_000_u64);
    assert_eq!(hdd["health"]["status"], "warning");
    assert_eq!(hdd["health"]["temperatureCelsius"], 41);
    assert_eq!(hdd["health"]["issues"][0]["code"], "reallocated_sectors");
    assert_eq!(hdd["health"]["issues"][0]["value"], 8);
    assert_eq!(disks[2]["removable"], true);
}

#[tokio::test]
async fn reads_health_now() {
    let app = app(state());
    let (status, json) = send(&app, "GET", "/api/v1/disks/sda/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "warning");
    assert_eq!(json["powerOnHours"], 1200);
    assert_eq!(json["attributes"][0]["name"], "reallocatedSectors");

    let (status, json) = send(&app, "GET", "/api/v1/disks/sdb/health").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "smartctl missing");
    assert_eq!(json["code"], "unavailable");

    let (status, _) = send(&app, "GET", "/api/v1/disks/sdz/health").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, json) = send(&app, "GET", "/api/v1/disks/SDA..x/health").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["code"], "invalid");
}

#[tokio::test]
async fn mounts_and_unmounts_a_usb_partition() {
    let app = app(state());
    let (status, json) = send(&app, "POST", "/api/v1/disks/sda1/mount").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["mountPoint"], "/DATA/Volumes/Photos");

    let (status, json) = send(&app, "POST", "/api/v1/disks/sda1/mount").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["code"], "conflict");

    let (status, _) = send(&app, "POST", "/api/v1/disks/sda1/unmount").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, json) = send(&app, "GET", "/api/v1/disks").await;
    assert_eq!(
        json["disks"][2]["partitions"][0]["mountPoint"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn refuses_internal_and_system_disks() {
    let app = app(state());
    for uri in ["/api/v1/disks/sdb1/mount", "/api/v1/disks/nvme0n1p2/unmount"] {
        let (status, json) = send(&app, "POST", uri).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
        assert_eq!(json["code"], "forbidden");
    }
}

#[tokio::test]
async fn rejects_bad_partition_names() {
    let app = app(state());
    for uri in [
        "/api/v1/disks/sda%2F1/mount",
        "/api/v1/disks/..%2Fetc/mount",
        "/api/v1/disks/sd-a/unmount",
    ] {
        let (status, json) = send(&app, "POST", uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(json["code"], "invalid");
    }
    let (status, _) = send(&app, "POST", "/api/v1/disks/sdz9/mount").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lists_and_dismisses_alerts() {
    let state = state();
    let alerts = Arc::new(Alerts::default());
    alerts
        .record(NewDiskAlert {
            disk: name("sdb"),
            model: Some("WD Red".into()),
            serial: None,
            previous: HealthStatus::Healthy,
            current: HealthStatus::Warning,
            issues: vec!["reallocated_sectors".into()],
            created_at: SystemTime::UNIX_EPOCH,
        })
        .await
        .unwrap();
    let app = app(DisksState {
        list_alerts: ListDiskAlerts::new(alerts.clone()),
        dismiss_alert: DismissDiskAlert::new(alerts),
        ..state
    });
    let (status, json) = send(&app, "GET", "/api/v1/disks/alerts").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json[0]["current"], "warning");
    assert_eq!(json[0]["createdAt"], "1970-01-01T00:00:00Z");
    assert_eq!(json[0]["dismissed"], false);

    let (status, _) = send(&app, "POST", "/api/v1/disks/alerts/1/dismiss").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, json) = send(&app, "GET", "/api/v1/disks/alerts").await;
    assert_eq!(json[0]["dismissed"], true);
    let (status, _) = send(&app, "POST", "/api/v1/disks/alerts/42/dismiss").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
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
    let app = protect(app(state()), auth);
    for (method, uri) in [
        ("GET", "/api/v1/disks"),
        ("GET", "/api/v1/disks/sda/health"),
        ("POST", "/api/v1/disks/sda1/mount"),
        ("POST", "/api/v1/disks/sda1/unmount"),
        ("GET", "/api/v1/disks/alerts"),
        ("POST", "/api/v1/disks/alerts/1/dismiss"),
    ] {
        let (status, json) = send(&app, method, uri).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(json["code"], "unauthorized");
    }
}
