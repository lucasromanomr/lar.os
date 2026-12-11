//! In-memory ports shared by the notification use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::notifications::{
    Channel, ChannelName, ChannelPatch, ChannelStore, DeliverySettings, DeliverySettingsStore, EmailAddress,
    Level, MailSender, Message, MessageRenderer, NewChannel, NewNotification, Notification,
    NotificationStore, SmtpSecurity, SmtpSettings, Target, WebhookFormat, WebhookSender, WebhookUrl,
};
use lar_domain::power::LocalOffset;
use lar_domain::settings::{Language, Settings, SettingsPatch, SettingsStore};
use time::UtcOffset;

use super::{Delivery, Notify};

#[derive(Default)]
pub struct MemoryNotifications(Mutex<Vec<Notification>>);

#[async_trait]
impl NotificationStore for MemoryNotifications {
    async fn add(&self, n: &NewNotification, at: SystemTime) -> Result<Notification, DomainError> {
        let mut all = self.0.lock().unwrap();
        let id = all.last().map_or(1, |l| l.id + 1);
        let saved = Notification {
            id,
            event: n.clone(),
            created_at: at,
            read: false,
        };
        all.push(saved.clone());
        Ok(saved)
    }
    async fn list(&self, limit: u32) -> Result<Vec<Notification>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all.iter().rev().take(limit as usize).cloned().collect())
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
pub struct MemoryChannels(Mutex<Vec<Channel>>);

#[async_trait]
impl ChannelStore for MemoryChannels {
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
        if let Some(n) = &p.name {
            c.name = n.clone();
        }
        if let Some(l) = p.min_level {
            c.min_level = l;
        }
        if let Some(e) = p.enabled {
            c.enabled = e;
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
pub struct MemoryDelivery(Mutex<DeliverySettings>);

#[async_trait]
impl DeliverySettingsStore for MemoryDelivery {
    async fn load(&self) -> Result<DeliverySettings, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, s: &DeliverySettings) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = s.clone();
        Ok(())
    }
}

/// Records what was sent as `"<to>: <title>"`; fails when told to.
#[derive(Default)]
pub struct Recorder {
    sent: Mutex<Vec<String>>,
    pub fail: std::sync::atomic::AtomicBool,
}

impl Recorder {
    pub fn sent(&self) -> Vec<String> {
        self.sent.lock().unwrap().clone()
    }
    fn record(&self, line: String) -> Result<(), DomainError> {
        if self.fail.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(DomainError::external("smtp", "535 authentication failed"));
        }
        self.sent.lock().unwrap().push(line);
        Ok(())
    }
}

#[async_trait]
impl MailSender for Recorder {
    async fn send(&self, _: &SmtpSettings, to: &EmailAddress, m: &Message) -> Result<(), DomainError> {
        self.record(format!("{to}: {}", m.title))
    }
}

#[async_trait]
impl WebhookSender for Recorder {
    async fn send(&self, t: &Target, _: &NewNotification, m: &Message) -> Result<(), DomainError> {
        self.record(format!("{}: {}", t.summary(), m.title))
    }
}

/// Titles read `[code] <first param>`.
pub struct Renderer;

impl MessageRenderer for Renderer {
    fn render(&self, n: &NewNotification, _: Language) -> Message {
        let first = n.params.first().map_or("", |(_, v)| v.as_str());
        Message {
            title: format!("[{}] {first}", n.code),
            body: n.message.clone(),
        }
    }
}

pub struct Settings0;

#[async_trait]
impl SettingsStore for Settings0 {
    async fn load(&self) -> Result<Settings, DomainError> {
        Ok(Settings::default())
    }
    async fn save(&self, _: &SettingsPatch) -> Result<Settings, DomainError> {
        Ok(Settings::default())
    }
}

/// 03:00 UTC on 2026-12-11.
pub struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_958_000)
    }
}

pub struct Brasilia;

#[async_trait]
impl LocalOffset for Brasilia {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        Ok(UtcOffset::from_hms(-3, 0, 0).unwrap())
    }
}

pub struct World {
    pub store: Arc<MemoryNotifications>,
    pub channels: Arc<MemoryChannels>,
    pub settings_store: Arc<MemoryDelivery>,
    pub mail: Arc<Recorder>,
    pub hooks: Arc<Recorder>,
}

impl World {
    pub fn new() -> Self {
        Self {
            store: Arc::default(),
            channels: Arc::default(),
            settings_store: Arc::default(),
            mail: Arc::default(),
            hooks: Arc::default(),
        }
    }

    pub fn delivery(&self) -> Delivery {
        Delivery {
            settings: self.settings_store.clone(),
            server_settings: Arc::new(Settings0),
            renderer: Arc::new(Renderer),
            mail: self.mail.clone(),
            webhooks: self.hooks.clone(),
        }
    }

    pub fn notify(&self) -> Notify {
        Notify::new(
            self.store.clone(),
            self.channels.clone(),
            self.delivery(),
            Arc::new(FixedClock),
            Arc::new(Brasilia),
        )
    }

    pub fn email(&self) -> Target {
        Target::Email {
            to: EmailAddress::parse("a@b.com").unwrap(),
        }
    }

    pub fn webhook(&self) -> Target {
        Target::Webhook {
            url: WebhookUrl::parse("https://hooks.example.com/x").unwrap(),
            format: WebhookFormat::Generic,
        }
    }

    pub async fn with_smtp(&self) {
        let smtp = SmtpSettings::new(
            "smtp.example.com",
            587,
            SmtpSecurity::StartTls,
            None,
            None,
            EmailAddress::parse("lar@example.com").unwrap(),
        )
        .unwrap();
        let mut s = self.settings_store.load().await.unwrap();
        s.smtp = Some(smtp);
        self.settings_store.save(&s).await.unwrap();
    }
}

pub fn channel(name: &str, target: Target, min_level: Level) -> NewChannel {
    NewChannel {
        name: ChannelName::parse(name).unwrap(),
        target,
        min_level,
    }
}
