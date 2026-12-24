//! Checks transactional name ownership and revocation on the real SQLite adapters.

use super::*;
use crate::apps::SqliteAppRepository;
use crate::auth::SqliteSessionStore;
use crate::cloudflare::SqliteAppAddressStore;
use crate::gateway::SqliteGateSessionStore;
use crate::users::SqliteUserAdmin;
use lar_domain::apps::{AppRepository, AppSource, InstalledApp, WebScheme};
use lar_domain::auth::{Role, SessionDigest, SessionStore, SessionToken, Username};
use lar_domain::cloudflare::{AppAddressScope, AppAddressStore};
use lar_domain::gateway::{GateSessionBinding, GateSessionStore, Hostname};
use lar_domain::users::UserAdmin;
use std::time::{Duration, SystemTime};

mod install_default;
mod revision;

const NOW: SystemTime = SystemTime::UNIX_EPOCH;

struct Fixture {
    pool: SqlitePool,
    _directory: tempfile::TempDir,
    settings: SqliteAppAddressStore,
    names: SqliteAppAddressNames,
    gates: SqliteGateSessionStore,
    apps: SqliteAppRepository,
    parent: SessionDigest,
}

impl Fixture {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let pool = crate::db::open(&directory.path().join("addresses.db"))
            .await
            .unwrap();
        let users = SqliteUserAdmin::new(pool.clone());
        let user = users
            .create(&Username::parse("admin").unwrap(), "fixture", Role::Admin)
            .await
            .unwrap();
        let parent = SessionToken::from_bytes([1; 32]);
        SqliteSessionStore::new(pool.clone())
            .create(&parent, user.id, NOW, NOW + Duration::from_secs(600))
            .await
            .unwrap();
        let fixture = Self {
            names: SqliteAppAddressNames::new(pool.clone()),
            settings: SqliteAppAddressStore::new(pool.clone()),
            gates: SqliteGateSessionStore::new(pool.clone()),
            apps: SqliteAppRepository::new(pool.clone()),
            pool,
            _directory: directory,
            parent: SessionDigest::of(&parent),
        };
        fixture.settings.save(&settings()).await.unwrap();
        fixture
    }

    async fn name(&self, id: &AppId, label: Option<&str>) {
        self.names
            .change(id, &AppAddressChange::Label(label.map(str::to_owned)), None, 3000)
            .await
            .unwrap();
    }

    async fn gate(&self, id: Option<&str>, name: &str, token: u8) -> SessionDigest {
        let digest = SessionDigest::from_bytes([token; 32]);
        let revision = self.names.snapshot().await.unwrap().revision;
        assert!(
            self.gates
                .create(
                    &digest,
                    &host(name),
                    &self.parent,
                    GateSessionBinding { revision, app_id: id },
                    NOW
                )
                .await
                .unwrap()
        );
        digest
    }

    async fn gate_count(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM gateway_gate_sessions")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

fn settings() -> AppAddressSettings {
    AppAddressSettings {
        scope: AppAddressScope::new(host("home.example.com"), host("example.com")).unwrap(),
        zone_id: "zone".into(),
        tunnel_id: "tunnel".into(),
        origin: "http://127.0.0.1:3000".into(),
        created_ingress: false,
        auto_new_apps: true,
        dns_record_id: None,
    }
}

fn host(name: &str) -> Hostname {
    Hostname::parse(name).unwrap()
}

fn app(id: &str) -> InstalledApp {
    InstalledApp {
        id: AppId::parse(id).unwrap(),
        name: id.into(),
        icon: None,
        web_port: Some(8080),
        web_path: "/".into(),
        web_scheme: WebScheme::Http,
        source: AppSource::Custom,
        version: None,
        installed_at: NOW,
        notes: Default::default(),
    }
}

#[tokio::test]
async fn rename_and_disable_revoke_both_hosts_and_uninstall_cascades_before_reinstall() {
    let f = Fixture::new().await;
    let app = app("notes");
    f.apps.save(&app).await.unwrap();
    f.gate(Some("notes"), "notes-home.example.com", 2).await;
    f.gate(None, "tv.example.com", 3).await;
    let before = f.names.snapshot().await.unwrap().revision;
    f.name(&app.id, Some("tv")).await;
    assert_eq!(f.gate_count().await, 0);
    assert!(
        !f.gates
            .create(
                &SessionDigest::from_bytes([8; 32]),
                &host("tv.example.com"),
                &f.parent,
                GateSessionBinding {
                    revision: before,
                    app_id: Some("notes")
                },
                NOW
            )
            .await
            .unwrap()
    );
    f.gate(Some("notes"), "tv.example.com", 4).await;
    f.names
        .change(&app.id, &AppAddressChange::Enabled(false), None, 3000)
        .await
        .unwrap();
    assert_eq!(f.gate_count().await, 0);
    f.names
        .change(&app.id, &AppAddressChange::Enabled(true), None, 3000)
        .await
        .unwrap();
    f.gate(Some("notes"), "tv.example.com", 5).await;
    f.apps
        .save(&InstalledApp {
            name: "Renamed app".into(),
            ..app.clone()
        })
        .await
        .unwrap();
    assert_eq!(f.gate_count().await, 1);
    assert!(f.apps.delete(&app.id).await.unwrap());
    assert_eq!(f.gate_count().await, 0);
    f.apps.save(&app).await.unwrap();
    let snapshot = f.names.snapshot().await.unwrap();
    assert!(snapshot.names.is_empty());
    assert_eq!(
        snapshot.directory(3000).unwrap().hosts[&host("notes-home.example.com")].app_id,
        app.id
    );
}

#[tokio::test]
async fn preferences_survive_disabling_the_wildcard_and_default_rows_disappear() {
    let f = Fixture::new().await;
    let app = app("notes");
    f.apps.save(&app).await.unwrap();
    f.name(&app.id, Some("TV")).await;
    f.settings.clear().await.unwrap();
    let off = f.names.snapshot().await.unwrap();
    assert_eq!(off.names[&app.id].label.as_deref(), Some("tv"));
    assert!(off.directory(3000).unwrap().hosts.is_empty());
    f.settings.save(&settings()).await.unwrap();
    assert_eq!(
        f.names.snapshot().await.unwrap().directory(3000).unwrap().hosts[&host("tv.example.com")].app_id,
        app.id
    );
    f.name(&app.id, None).await;
    assert!(f.names.snapshot().await.unwrap().names.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_reads_and_writes_never_resolve_one_revision_to_two_apps() {
    let f = Fixture::new().await;
    let a = app("notes");
    let b = app("music");
    f.apps.save(&a).await.unwrap();
    f.apps.save(&b).await.unwrap();
    f.name(&a.id, Some("tv")).await;
    let old = f.names.snapshot().await.unwrap().revision;
    let write = async {
        f.name(&a.id, None).await;
        f.name(&b.id, Some("tv")).await;
    };
    let read = async {
        for _ in 0..12 {
            let snapshot = f.names.snapshot().await.unwrap();
            let directory = snapshot.directory(3000).unwrap();
            let expected = match snapshot.revision - old {
                0 => Some(&a.id),
                1 => None,
                2 => Some(&b.id),
                revision => panic!("unexpected revision: {revision}"),
            };
            assert_eq!(
                directory
                    .hosts
                    .get(&host("tv.example.com"))
                    .map(|address| &address.app_id),
                expected
            );
        }
    };
    tokio::join!(write, read);
    let current = f.names.snapshot().await.unwrap().directory(3000).unwrap();
    assert_eq!(current.hosts[&host("tv.example.com")].app_id, b.id);
}

#[tokio::test]
async fn unique_storage_constraint_returns_the_private_conflict() {
    let f = Fixture::new().await;
    let a = app("notes");
    let b = app("music");
    f.apps.save(&a).await.unwrap();
    f.apps.save(&b).await.unwrap();
    f.name(&a.id, Some("tv")).await;
    let mut conn = f.pool.acquire().await.unwrap();
    let error = persist(
        &mut conn,
        &b.id,
        &AppAddressPreference {
            label: Some("TV".into()),
            enabled: true,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), Some("app_address_taken"));
}

#[tokio::test]
async fn a_remote_check_for_an_old_scope_cannot_save_a_name() {
    let f = Fixture::new().await;
    let app = app("notes");
    f.apps.save(&app).await.unwrap();
    let checked = f.names.snapshot().await.unwrap().settings.unwrap();
    let replacement = AppAddressSettings {
        scope: AppAddressScope::new(host("new.example.com"), host("example.com")).unwrap(),
        ..checked.clone()
    };
    f.settings.save(&replacement).await.unwrap();
    let error = f
        .names
        .change(
            &app.id,
            &AppAddressChange::Label(Some("tv".into())),
            Some(&checked),
            3000,
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_address_scope_changed"));
    assert!(f.names.snapshot().await.unwrap().names.is_empty());
}
