#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::notifications::{self, NotificationsState};
use lar_application::notifications::{
    AddChannel, Delivery, GetDeliverySettings, ListChannels, ListNotifications, MarkNotificationsRead,
    Notify, RemoveChannel, RemoveNotifications, TestChannel, UpdateChannel, UpdateDeliverySettings,
};
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::notifications::{
    Category, Channel, ChannelPatch, ChannelStore, DeliverySettings, DeliverySettingsStore, EmailAddress,
    Level, MailSender, Message, MessageRenderer, NewChannel, NewNotification, Notification,
    NotificationStore, SmtpSettings, Target, WebhookSender,
};
use lar_domain::power::LocalOffset;
use lar_domain::settings::{Language, Settings, SettingsPatch, SettingsStore};
use serde_json::{Value, json};
use time::UtcOffset;
use tower::ServiceExt;

#[derive(Default)]
struct Entries(Mutex<Vec<Notification>>);

#[async_trait]
impl NotificationStore for Entries {
    async fn add(&self, n: &NewNotification, at: SystemTime) -> Result<Notification, DomainError> {
        let mut all = self.0.lock().unwrap();
        let saved = Notification {
            id: all.len() as i64 + 1,
            event: n.clone(),
            created_at: at,
            read: false,
        };
        all.push(saved.clone());
        Ok(saved)
    }
    async fn list(&self, limit: u32) -> Result<Vec<Notification>, DomainError> {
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
    async fn unread(&self) -> Result<u32, DomainError> {
        Ok(self.0.lock().unwrap().iter().filter(|n| !n.read).count() as u32)
    }
    async fn mark_read(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let n = all
            .iter_mut()
            .find(|n| n.id == id)
            .ok_or_else(|| DomainError::NotFound("notification".into()))?;
        n.read = true;
        Ok(())
    }
    async fn mark_all_read(&self) -> Result<(), DomainError> {
        self.0.lock().unwrap().iter_mut().for_each(|n| n.read = true);
        Ok(())
    }
    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|n| n.id != id);
        if all.len() == before {
            Err(DomainError::NotFound("notification".into()))
        } else {
            Ok(())
        }
    }
    async fn clear(&self) -> Result<(), DomainError> {
        self.0.lock().unwrap().clear();
        Ok(())
    }
}

#[derive(Default)]
struct Channels(Mutex<Vec<Channel>>);

#[async_trait]
impl ChannelStore for Channels {
    async fn list(&self) -> Result<Vec<Channel>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn get(&self, id: i64) -> Result<Channel, DomainError> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(|| DomainError::NotFound("channel".into()))
    }
    async fn add(&self, c: &NewChannel) -> Result<Channel, DomainError> {
        let mut all = self.0.lock().unwrap();
        let saved = Channel {
            id: all.len() as i64 + 1,
            name: c.name.clone(),
            target: c.target.clone(),
            min_level: c.min_level,
            enabled: true,
        };
        all.push(saved.clone());
        Ok(saved)
    }
    async fn update(&self, id: i64, p: &ChannelPatch) -> Result<Channel, DomainError> {
        let mut all = self.0.lock().unwrap();
        let c = all
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| DomainError::NotFound("channel".into()))?;
        if let Some(e) = p.enabled {
            c.enabled = e;
        }
        if let Some(l) = p.min_level {
            c.min_level = l;
        }
        Ok(c.clone())
    }
    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|c| c.id != id);
        if all.len() == before {
            Err(DomainError::NotFound("channel".into()))
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
struct Settings0(Mutex<DeliverySettings>);

#[async_trait]
impl DeliverySettingsStore for Settings0 {
    async fn load(&self) -> Result<DeliverySettings, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, s: &DeliverySettings) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = s.clone();
        Ok(())
    }
}

#[async_trait]
impl SettingsStore for Settings0 {
    async fn load(&self) -> Result<Settings, DomainError> {
        Ok(Settings::default())
    }
    async fn save(&self, _: &SettingsPatch) -> Result<Settings, DomainError> {
        Ok(Settings::default())
    }
}

/// Webhooks to a host named `down` fail; everything else is recorded.
#[derive(Default)]
struct Outbox(Mutex<Vec<String>>);

#[async_trait]
impl WebhookSender for Outbox {
    async fn send(&self, t: &Target, _: &NewNotification, m: &Message) -> Result<(), DomainError> {
        if t.summary() == "down" {
            return Err(DomainError::external("webhook", "down answered 500"));
        }
        self.0
            .lock()
            .unwrap()
            .push(format!("{}: {}", t.summary(), m.title));
        Ok(())
    }
}

#[async_trait]
impl MailSender for Outbox {
    async fn send(&self, _: &SmtpSettings, to: &EmailAddress, m: &Message) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(format!("{to}: {}", m.title));
        Ok(())
    }
}

struct Words;

impl MessageRenderer for Words {
    fn render(&self, n: &NewNotification, _: Language) -> Message {
        Message {
            title: n.code.clone(),
            body: n.message.clone(),
        }
    }
}

struct Epoch;

impl Clock for Epoch {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(12 * 3600)
    }
}

#[async_trait]
impl LocalOffset for Epoch {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        Ok(UtcOffset::UTC)
    }
}

struct World {
    state: NotificationsState,
    notify: Notify,
    outbox: Arc<Outbox>,
}

fn world() -> World {
    let store = Arc::new(Entries::default());
    let channels = Arc::new(Channels::default());
    let settings = Arc::new(Settings0::default());
    let outbox = Arc::new(Outbox::default());
    let delivery = Delivery {
        settings: settings.clone(),
        server_settings: settings.clone(),
        renderer: Arc::new(Words),
        mail: outbox.clone(),
        webhooks: outbox.clone(),
    };
    let notify = Notify::new(
        store.clone(),
        channels.clone(),
        delivery.clone(),
        Arc::new(Epoch),
        Arc::new(Epoch),
    );
    let state = NotificationsState {
        list: ListNotifications::new(store.clone()),
        mark_read: MarkNotificationsRead::new(store.clone()),
        remove: RemoveNotifications::new(store),
        list_channels: ListChannels::new(channels.clone()),
        add_channel: AddChannel::new(channels.clone()),
        update_channel: UpdateChannel::new(channels.clone()),
        remove_channel: RemoveChannel::new(channels.clone()),
        test_channel: TestChannel::new(channels, delivery),
        get_delivery: GetDeliverySettings::new(settings.clone()),
        update_delivery: UpdateDeliverySettings::new(settings),
    };
    World {
        state,
        notify,
        outbox,
    }
}

fn app(state: NotificationsState) -> axum::Router {
    axum::Router::new().nest("/api/v1/notifications", notifications::routes(state))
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

#[tokio::test]
async fn the_center_lists_marks_and_clears() {
    let w = world();
    let app = app(w.state);
    for code in ["disk_health_warning", "sign_in_blocked"] {
        let n =
            NewNotification::new(Category::Security, Level::Warning, code, "x").with("address", "10.0.0.9");
        w.notify.execute(n).await.unwrap();
    }
    let (status, page) = send(&app, "GET", "/api/v1/notifications?limit=10", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["unread"], 2);
    assert_eq!(page["items"][0]["code"], "sign_in_blocked");
    assert_eq!(page["items"][0]["params"]["address"], "10.0.0.9");
    assert_eq!(page["items"][0]["createdAt"], "1970-01-01T12:00:00Z");
    let first = page["items"][1]["id"].as_i64().unwrap();
    let (status, _) = send(&app, "POST", &format!("/api/v1/notifications/{first}/read"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, page) = send(&app, "GET", "/api/v1/notifications", None).await;
    assert_eq!(page["unread"], 1);
    send(&app, "POST", "/api/v1/notifications/read", None).await;
    let (status, _) = send(&app, "DELETE", "/api/v1/notifications/99", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, "DELETE", "/api/v1/notifications", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, page) = send(&app, "GET", "/api/v1/notifications", None).await;
    assert_eq!(
        (page["unread"].as_u64(), page["items"].as_array().unwrap().len()),
        (Some(0), 0)
    );
}

#[tokio::test]
async fn channels_hide_their_secret_and_can_be_tested() {
    let w = world();
    let app = app(w.state);
    let (status, c) = send(
        &app,
        "POST",
        "/api/v1/notifications/channels",
        Some(json!({ "name": "Discord", "kind": "webhook", "minLevel": "warning", "url": "https://discord.com/api/webhooks/1/SECRET", "format": "discord" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        (
            c["summary"].as_str(),
            c["format"].as_str(),
            c["enabled"].as_bool()
        ),
        (Some("discord.com"), Some("discord"), Some(true))
    );
    assert!(!c.to_string().contains("SECRET"));
    let id = c["id"].as_i64().unwrap();
    let (status, _) = send(
        &app,
        "POST",
        &format!("/api/v1/notifications/channels/{id}/test"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        w.outbox.0.lock().unwrap().as_slice(),
        ["discord.com: notification_test"]
    );

    let (status, c) = send(
        &app,
        "PATCH",
        &format!("/api/v1/notifications/channels/{id}"),
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!((status, c["enabled"].as_bool()), (StatusCode::OK, Some(false)));
    let (_, list) = send(&app, "GET", "/api/v1/notifications/channels", None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    let (status, _) = send(
        &app,
        "DELETE",
        &format!("/api/v1/notifications/channels/{id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn bad_channels_and_failed_tests_carry_codes() {
    let w = world();
    let app = app(w.state);
    let (status, e) = send(
        &app,
        "POST",
        "/api/v1/notifications/channels",
        Some(json!({ "name": "Mail", "kind": "email", "minLevel": "info", "email": "not-an-address" })),
    )
    .await;
    assert_eq!(
        (status, e["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("email_invalid"))
    );
    let (_, c) = send(
        &app,
        "POST",
        "/api/v1/notifications/channels",
        Some(json!({ "name": "Mail", "kind": "email", "minLevel": "info", "email": "me@example.com" })),
    )
    .await;
    let (status, e) = send(
        &app,
        "POST",
        &format!("/api/v1/notifications/channels/{}/test", c["id"]),
        None,
    )
    .await;
    assert_eq!(
        (status, e["code"].as_str()),
        (StatusCode::CONFLICT, Some("smtp_not_configured"))
    );
    let (_, hook) = send(
        &app,
        "POST",
        "/api/v1/notifications/channels",
        Some(json!({ "name": "Down", "kind": "webhook", "minLevel": "info", "url": "http://down/x" })),
    )
    .await;
    let (status, e) = send(
        &app,
        "POST",
        &format!("/api/v1/notifications/channels/{}/test", hook["id"]),
        None,
    )
    .await;
    assert_eq!(
        (status, e["code"].as_str()),
        (StatusCode::SERVICE_UNAVAILABLE, Some("channel_test_failed"))
    );
    assert!(e["params"]["reason"].as_str().unwrap().contains("500"));
}

#[tokio::test]
async fn delivery_settings_never_show_the_password() {
    let w = world();
    let app = app(w.state);
    let body = json!({
        "smtp": { "host": "smtp.example.com", "port": 587, "security": "starttls", "username": "me", "password": "pw", "from": "lar@example.com" },
        "quietHours": { "start": 1320, "end": 420 }
    });
    let (status, s) = send(&app, "PUT", "/api/v1/notifications/delivery", Some(body)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(s["smtp"]["hasPassword"], true);
    assert!(s["smtp"].get("password").is_none());
    assert_eq!(s["quietHours"]["start"], 1320);
    let (_, s) = send(&app, "GET", "/api/v1/notifications/delivery", None).await;
    assert_eq!(s["smtp"]["host"], "smtp.example.com");
    let (status, e) = send(
        &app,
        "PUT",
        "/api/v1/notifications/delivery",
        Some(json!({ "smtp": null, "quietHours": { "start": 60, "end": 60 } })),
    )
    .await;
    assert_eq!(
        (status, e["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("quiet_hours_invalid"))
    );
}
