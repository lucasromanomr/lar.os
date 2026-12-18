//! Web-only revision routes over the shared update fixture.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::updates::{PackageRef, WebInstaller};
use serde_json::json;

use super::no_session;
use super::support::{call, with_web};

#[derive(Default)]
struct Web(Mutex<u32>);

#[async_trait]
impl WebInstaller for Web {
    async fn revision(&self) -> Result<u32, DomainError> {
        Ok(*self.0.lock().unwrap())
    }
    async fn install(&self, revision: u32, package: &PackageRef) -> Result<(), DomainError> {
        assert_eq!(package.file_name, "lar-0.1.0-web.3.tar.gz");
        *self.0.lock().unwrap() = revision;
        Ok(())
    }
    async fn restore(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = 0;
        Ok(())
    }
}

#[tokio::test]
async fn web_offer_is_manual_and_revision_bound_and_does_not_start_the_full_installer() {
    let s = with_web(true, true, Some(Arc::new(Web::default())));
    let (_, status) = call(&s.app, "POST", "/api/v1/updates/check").await;
    assert_eq!(status["web"], json!({"current":0, "available":3}));
    assert_eq!(status["updateAvailable"], false);
    for (path, expected) in [
        ("02", StatusCode::BAD_REQUEST),
        ("4", StatusCode::CONFLICT),
        ("3", StatusCode::OK),
        ("3", StatusCode::CONFLICT),
    ] {
        assert_eq!(
            call(&s.app, "POST", &format!("/api/v1/updates/web/{path}"))
                .await
                .0,
            expected
        );
    }
    assert_eq!(
        call(&s.app, "GET", "/api/v1/updates").await.1["web"],
        json!({"current":3,"available":null})
    );
    assert_eq!(
        call(&s.app, "POST", "/api/v1/updates/web/0").await.0,
        StatusCode::OK
    );
    assert!(s.machine.started.lock().unwrap().is_empty());
    let anonymous = no_session::without_session(s.app);
    assert_eq!(
        call(&anonymous, "POST", "/api/v1/updates/web/3").await.0,
        StatusCode::UNAUTHORIZED
    );
}
