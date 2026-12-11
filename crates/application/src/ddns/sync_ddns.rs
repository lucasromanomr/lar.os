//! Use case: look at the public address and tell the provider when it changed.

use std::time::UNIX_EPOCH;

use lar_domain::DomainError;
use lar_domain::ddns::{DdnsConfig, DdnsStatus};
use lar_domain::notifications::{Category, Level, NewNotification};

use super::DdnsDeps;

/// Use case: one pass of the DDNS loop (every few minutes, and right after saving).
#[derive(Debug, Clone)]
pub struct SyncDdns {
    deps: DdnsDeps,
}

/// The stable code a failed attempt is stored with, so the UI can word it.
fn failure_code(e: &DomainError) -> &'static str {
    e.code().unwrap_or("ddns_unreachable")
}

impl SyncDdns {
    pub fn new(deps: DdnsDeps) -> Self {
        Self { deps }
    }

    /// Returns the new status, or `None` when DDNS is off or not set up. `force` sends the
    /// address even when the provider already has it.
    pub async fn execute(&self, force: bool) -> Result<Option<DdnsStatus>, DomainError> {
        let Some((config, before)) = self.deps.store.get().await? else {
            return Ok(None);
        };
        if !config.enabled {
            return Ok(None);
        }
        let now = self.now();
        let mut status = DdnsStatus {
            checked_at: Some(now),
            ..before.clone()
        };
        let attempt = match self.deps.public_ip.current().await {
            Err(_) => Err("ddns_no_address"),
            Ok(ip) if force || before.needs_update(ip, now) => {
                self.deps.updater.update(&config, ip).await.map(|()| ip).map_err(|e| {
                    tracing::warn!(provider = config.provider.as_str(), error = %e, "dynamic DNS update failed");
                    failure_code(&e)
                })
            }
            Ok(_) => return self.record(status).await,
        };
        match attempt {
            Ok(ip) => {
                status.ip = Some(ip);
                status.updated_at = Some(now);
                status.error = None;
            }
            Err(code) => {
                if before.error.is_none() {
                    self.tell(&config, code).await;
                }
                status.error = Some(code.to_owned());
            }
        }
        self.record(status).await
    }

    async fn record(&self, status: DdnsStatus) -> Result<Option<DdnsStatus>, DomainError> {
        self.deps.store.record(&status).await?;
        Ok(Some(status))
    }

    /// Only the first failure in a row is reported; the next success clears it.
    async fn tell(&self, config: &DdnsConfig, code: &str) {
        let name = config.full_name();
        let n = NewNotification::new(
            Category::System,
            Level::Warning,
            "ddns_failed",
            format!("dynamic DNS for {name} could not be updated: {code}"),
        )
        .with("name", name)
        .with("reason", code);
        self.deps.notifier.notify(n).await;
    }

    fn now(&self) -> i64 {
        self.deps
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::ddns::REFRESH_SECONDS;

    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn nothing_happens_without_a_setting_or_when_off() {
        let w = World::new();
        assert_eq!(SyncDdns::new(w.deps()).execute(true).await.unwrap(), None);
        w.configure(false);
        assert_eq!(SyncDdns::new(w.deps()).execute(true).await.unwrap(), None);
        assert_eq!(w.updates(), 0);
    }

    #[tokio::test]
    async fn sends_only_changes_and_the_daily_refresh() {
        let w = World::new();
        w.configure(true);
        let sync = SyncDdns::new(w.deps());
        sync.execute(false).await.unwrap();
        sync.execute(false).await.unwrap();
        assert_eq!(w.updates(), 1);
        w.set_ip("203.0.113.9");
        sync.execute(false).await.unwrap();
        assert_eq!(w.updates(), 2);
        w.advance(REFRESH_SECONDS);
        let s = sync.execute(false).await.unwrap().unwrap();
        assert_eq!((w.updates(), s.error), (3, None));
    }

    #[tokio::test]
    async fn reports_the_first_failure_only() {
        let w = World::new();
        w.configure(true);
        w.fail_with(Some(DomainError::invalid("ddns_refused", "bad token")));
        let sync = SyncDdns::new(w.deps());
        let s = sync.execute(false).await.unwrap().unwrap();
        assert_eq!(s.error.as_deref(), Some("ddns_refused"));
        sync.execute(false).await.unwrap();
        assert_eq!(w.notices(), ["ddns_failed"]);
        w.fail_with(None);
        let s = sync.execute(false).await.unwrap().unwrap();
        assert_eq!((s.error, s.ip), (None, Some(w.ip())));
    }
}
