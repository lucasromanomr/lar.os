#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

//! Routes under `/api/v1/updates` over fake ports: status, check, install.

#[path = "support/no_session.rs"]
mod no_session;
#[path = "updates/support.rs"]
mod support;
#[path = "updates/web.rs"]
mod web;

use std::path::PathBuf;
use std::time::Duration;

use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::settings::{SettingsPatch, SettingsStore};
use lar_domain::updates::{
    InstallJournal, InstallOutcome, InstallProgress, InstallStep, UpdateError, Version,
};
use serde_json::json;

use support::{Fixed, call, setup};

#[tokio::test]
async fn the_status_starts_unchecked() {
    let s = setup(true, true);
    let (status, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "enabled": true,
            "currentVersion": "0.1.0",
            "channel": "stable",
            "latest": null,
            "updateAvailable": false,
            "autoInstall": false,
            "lastCheckedAt": null,
            "state": "idle",
            "progress": null,
            "errorCode": null,
            "retryAt": null,
        })
    );
}

#[tokio::test]
async fn a_check_finds_the_channel_release() {
    let s = setup(true, true);
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/check").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["latest"]["version"], "0.2.0");
    assert_eq!(body["latest"]["notes"], "## Fixes\n- faster");
    assert_eq!(body["latest"]["publishedAt"], "2026-12-01T10:00:00Z");
    assert_eq!(body["updateAvailable"], true);
    assert_eq!(body["lastCheckedAt"], "2026-12-10T12:00:00Z");

    s.store
        .save(&SettingsPatch {
            update_channel: Some(lar_domain::settings::UpdateChannel::Beta),
            ..SettingsPatch::default()
        })
        .await
        .unwrap();
    let (_, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(body["channel"], "beta");
    assert_eq!(body["latest"]["version"], "0.3.0-beta.1");
}

#[tokio::test]
async fn a_failed_check_answers_its_code() {
    let s = setup(true, true);
    *s.feed.error.lock().unwrap() = Some(DomainError::external("github", "connection refused"));
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/check").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "update_check_failed");
    let (_, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(body["state"], "failed");
    assert_eq!(body["errorCode"], "update_check_failed");
}

#[tokio::test]
async fn a_rate_limited_check_answers_429_with_the_retry_time() {
    let s = setup(true, true);
    let retry_at = "2026-12-11T13:00:00Z";
    *s.feed.error.lock().unwrap() = Some(UpdateError::rate_limited(retry_at));
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/check").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["code"], "update_rate_limited");
    assert_eq!(body["params"]["retryAt"], retry_at);
    let (_, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(body["errorCode"], "update_rate_limited");
    assert_eq!(body["retryAt"], retry_at);
}

#[tokio::test]
async fn install_answers_202_and_hands_the_package_over() {
    let s = setup(true, true);
    call(&s.app, "POST", "/api/v1/updates/check").await;
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body["state"], "downloading");
    for _ in 0..100 {
        if !s.machine.started.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(
        *s.machine.started.lock().unwrap(),
        [PathBuf::from("/updates/lar-0.2.0-aarch64")]
    );
    let (_, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(body["state"], "installing");
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "update_in_progress");
}

#[tokio::test]
async fn progress_keeps_the_failed_step_and_the_completed_rollback() {
    let s = setup(true, true);
    let (_, before) = call(&s.app, "GET", "/api/v1/updates/progress").await;
    assert!(before.is_null());

    let now = Fixed.now();
    let attempt = InstallProgress {
        started_at: now,
        updated_at: now,
        from: Some(Version::parse("0.1.0").unwrap()),
        to: Some(Version::parse("0.2.0").unwrap()),
        step: InstallStep::Rollback,
        download_percent: 100,
        rollback_from: Some(InstallStep::Health),
        outcome: InstallOutcome::RolledBack,
        finished_at: Some(now),
    };
    s.journal
        .record(&attempt, "Previous release is healthy")
        .await
        .unwrap();
    let (status, body) = call(&s.app, "GET", "/api/v1/updates/progress").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["outcome"], "rolled_back");
    assert_eq!(body["from"], "0.1.0");
    assert_eq!(body["to"], "0.2.0");
    assert_eq!(body["finishedAt"], "2026-12-10T12:00:00Z");
    assert_eq!(
        body["steps"],
        json!([
            {"name":"download","status":"done"}, {"name":"verify","status":"done"},
            {"name":"install","status":"done"}, {"name":"restart","status":"done"},
            {"name":"health","status":"failed"}, {"name":"rollback","status":"done"},
        ])
    );
}

#[tokio::test]
async fn install_refuses_with_a_reason() {
    let s = setup(true, true);
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("update_not_available"))
    );

    let dev = setup(true, false);
    call(&dev.app, "POST", "/api/v1/updates/check").await;
    let (status, body) = call(&dev.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("update_not_installable"))
    );
}

#[tokio::test]
async fn without_a_repository_updates_are_off() {
    let s = setup(false, true);
    let (status, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["enabled"], false);
    for path in [
        "/api/v1/updates/check",
        "/api/v1/updates/install",
        "/api/v1/updates/web/1",
    ] {
        let (status, body) = call(&s.app, "POST", path).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(body["code"], "updates_disabled");
    }
}
