#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::migration::{self, MigrationState};
use lar_application::migration::{LarSide, PreviewMigration};
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, InstalledApp};
use lar_domain::auth::{Credentials, User, UserRepository, Username};
use lar_domain::migration::{
    LegacyStacks, MigrationSource, RunningImage, Snapshot, SourceAccount, SourceApp, SourceKind,
};
use lar_domain::shares::{Share, ShareId, ShareSpec, ShareStore, TimeMachine};
use tower::ServiceExt;

struct Source(Option<Snapshot>);

#[async_trait]
impl MigrationSource for Source {
    fn kind(&self) -> SourceKind {
        SourceKind::Homeio
    }
    async fn read(&self) -> Result<Snapshot, DomainError> {
        self.0
            .clone()
            .ok_or(DomainError::Unavailable("the previous installation"))
    }
}

/// LarOS already has its account, as it does whenever someone is signed in.
struct OneUser;

#[async_trait]
impl UserRepository for OneUser {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("exists".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}

/// LarOS runs no apps yet.
struct NoApps;

#[async_trait]
impl AppRepository for NoApps {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(Vec::new())
    }
    async fn get(&self, _: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(None)
    }
    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
        Ok(false)
    }
}

/// LarOS shares nothing yet.
struct NoShares;

#[async_trait]
impl ShareStore for NoShares {
    async fn list(&self) -> Result<Vec<Share>, DomainError> {
        Ok(Vec::new())
    }
    async fn insert(&self, _: &ShareSpec) -> Result<Share, DomainError> {
        Err(DomainError::Forbidden)
    }
    async fn update(&self, _: &Share) -> Result<(), DomainError> {
        Err(DomainError::Forbidden)
    }
    async fn delete(&self, _: ShareId) -> Result<(), DomainError> {
        Err(DomainError::Forbidden)
    }
    async fn time_machine(&self) -> Result<TimeMachine, DomainError> {
        Ok(TimeMachine::default())
    }
    async fn save_time_machine(&self, _: &TimeMachine) -> Result<(), DomainError> {
        Err(DomainError::Forbidden)
    }
}

/// The old project runs an image built on the machine: nothing to pin it to.
struct LocalBuild;

#[async_trait]
impl LegacyStacks for LocalBuild {
    async fn park(&self, _: &str) -> Result<usize, DomainError> {
        Err(DomainError::Forbidden)
    }
    async fn restore(&self, _: &str) -> Result<(), DomainError> {
        Err(DomainError::Forbidden)
    }
    async fn images(&self, _: &str) -> Result<Vec<RunningImage>, DomainError> {
        Ok(vec![RunningImage {
            service: "web".into(),
            image: "jellyfin/jellyfin:10.9".into(),
            repo_digests: vec![],
        }])
    }
}

async fn get(snapshot: Option<Snapshot>) -> (StatusCode, serde_json::Value) {
    let state = MigrationState {
        preview_homeio: PreviewMigration::new(
            Arc::new(Source(snapshot)),
            LarSide {
                users: Arc::new(OneUser),
                apps: Arc::new(NoApps),
                shares: Arc::new(NoShares),
                files_root: "/DATA".into(),
            },
            Arc::new(LocalBuild),
        ),
    };
    let res = axum::Router::new()
        .nest("/api/v1/migration", migration::routes(state))
        .oneshot(
            Request::get("/api/v1/migration/legacy")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

#[tokio::test]
async fn preview_lists_items_without_secrets() {
    let snapshot = Snapshot {
        accounts: vec![SourceAccount {
            username: "lucas".into(),
            password_hash: Some("$scrypt$secret".into()),
            two_factor: false,
        }],
        apps: vec![SourceApp {
            id: AppId::parse("jellyfin").unwrap(),
            name: "Jellyfin".into(),
            icon: None,
            web_port: Some(8096),
            project: "jellyfin".into(),
            compose: Some("services:\n  web:\n    image: jellyfin/jellyfin:10.9\n".into()),
        }],
        ..Snapshot::default()
    };
    let (status, json) = get(Some(snapshot)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["source"], "homeio");
    let items = json["items"].as_array().unwrap();
    assert_eq!(items[0]["kind"], "files");
    assert_eq!(items[1]["kind"], "account");
    assert_eq!(items[1]["action"], "skip");
    assert_eq!(items[1]["note"], "accountExists");
    assert_eq!(items[2]["name"], "Jellyfin");
    assert_eq!(items[2]["action"], "import");
    assert_eq!(items[2]["note"], "imageNotPinned");
    assert!(!json.to_string().contains("scrypt"));
}

#[tokio::test]
async fn missing_install_maps_to_503() {
    let (status, json) = get(None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
}
