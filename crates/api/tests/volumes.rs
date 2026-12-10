#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::protect;
use lar_api::volumes::{self, VolumesState};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::volumes::ListVolumes;
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::disks::{BlockDeviceProbe, Disk, DiskName, Partition, Transport};
use lar_domain::remote_mounts::{
    MountTable, RemoteMount, RemoteMountId, RemoteMountInput, RemoteMountRepository, RemoteMountSpec,
    ShareKind,
};
use lar_domain::volumes::{SpaceProbe, SpaceUsage};
use tower::ServiceExt;

struct Fakes;

#[async_trait]
impl BlockDeviceProbe for Fakes {
    async fn disks(&self) -> Result<Vec<Disk>, DomainError> {
        Ok(vec![Disk {
            name: DiskName::parse("sda").unwrap(),
            model: None,
            serial: None,
            size_bytes: 64,
            transport: Transport::Usb,
            rotational: false,
            removable: true,
            partitions: vec![Partition {
                name: DiskName::parse("sda1").unwrap(),
                fs_type: Some("exfat".into()),
                label: Some("Camera".into()),
                uuid: None,
                size_bytes: 64,
                mount_point: Some("/DATA/Volumes/Camera".into()),
                other_mounts: Vec::new(),
                total_bytes: Some(64),
                used_bytes: Some(32),
            }],
        }])
    }
}

#[async_trait]
impl RemoteMountRepository for Fakes {
    async fn list(&self) -> Result<Vec<RemoteMount>, DomainError> {
        let spec = RemoteMountSpec::parse(RemoteMountInput {
            name: "NAS".into(),
            kind: ShareKind::Smb,
            host: "nas".into(),
            share: "photos".into(),
            username: None,
            password: None,
            version: None,
            read_only: true,
            auto_mount: false,
        })
        .unwrap();
        Ok(vec![RemoteMount {
            id: 1,
            spec,
            mount_point: None,
        }])
    }
    async fn get(&self, _: RemoteMountId) -> Result<RemoteMount, DomainError> {
        Err(DomainError::NotFound("mount".into()))
    }
    async fn insert(&self, _: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        Err(DomainError::Forbidden)
    }
    async fn update(&self, _: RemoteMountId, _: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        Err(DomainError::Forbidden)
    }
    async fn set_mount_point(&self, _: RemoteMountId, _: Option<&Path>) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: RemoteMountId) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl MountTable for Fakes {
    async fn mounted(&self, _: ShareKind) -> Result<Vec<PathBuf>, DomainError> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl SpaceProbe for Fakes {
    async fn usage(&self, _: &Path) -> Result<Option<SpaceUsage>, DomainError> {
        Ok(None)
    }
}

fn app() -> axum::Router {
    let f = Arc::new(Fakes);
    let state = VolumesState {
        list: ListVolumes::new(
            f.clone(),
            f.clone(),
            f.clone(),
            f,
            "/DATA".into(),
            "/DATA/Volumes".into(),
        ),
    };
    axum::Router::new().nest("/api/v1/volumes", volumes::routes(state))
}

async fn get(app: axum::Router) -> (StatusCode, serde_json::Value) {
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/volumes")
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

#[tokio::test]
async fn lists_usb_and_network_volumes() {
    let (status, json) = get(app()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        serde_json::json!([
            { "name": "Camera", "path": "Volumes/Camera", "kind": "usb", "mounted": true, "totalBytes": 64, "usedBytes": 32 },
            { "name": "NAS", "path": "Volumes/NAS", "kind": "smb", "mounted": false, "totalBytes": null, "usedBytes": null }
        ])
    );
}

// ---- session ------------------------------------------------------------------

struct NoOne;

#[async_trait]
impl UserRepository for NoOne {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("x".into()))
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
    let (status, json) = get(protect(app(), auth)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(json["code"], "unauthorized");
}
