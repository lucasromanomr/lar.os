use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::{
    DeliverySettings, DeliverySettingsStore, EmailAddress, QuietHours, SmtpSecurity, SmtpSettings,
};

/// The mail server as the settings screen sends it. `password: None` keeps
/// the saved one, since the screen never receives it.
#[derive(Debug, Clone)]
pub struct SmtpInput {
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from: EmailAddress,
}

/// Use case: replace the mail server and quiet hours.
#[derive(Clone)]
pub struct UpdateDeliverySettings {
    store: Arc<dyn DeliverySettingsStore>,
}

impl std::fmt::Debug for UpdateDeliverySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateDeliverySettings").finish_non_exhaustive()
    }
}

impl UpdateDeliverySettings {
    pub fn new(store: Arc<dyn DeliverySettingsStore>) -> Self {
        Self { store }
    }

    /// `smtp: None` removes the mail server.
    pub async fn execute(
        &self,
        smtp: Option<SmtpInput>,
        quiet_hours: Option<QuietHours>,
    ) -> Result<DeliverySettings, DomainError> {
        let saved = self.store.load().await?;
        let smtp = match smtp {
            None => None,
            Some(i) => {
                let password = i.password.or_else(|| saved.smtp.and_then(|s| s.password));
                Some(SmtpSettings::new(
                    &i.host, i.port, i.security, i.username, password, i.from,
                )?)
            }
        };
        let settings = DeliverySettings { smtp, quiet_hours };
        self.store.save(&settings).await?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    fn input(password: Option<&str>) -> SmtpInput {
        SmtpInput {
            host: "smtp.example.com".into(),
            port: 587,
            security: SmtpSecurity::StartTls,
            username: Some("me".into()),
            password: password.map(Into::into),
            from: EmailAddress::parse("lar@example.com").unwrap(),
        }
    }

    #[tokio::test]
    async fn keeps_the_password_when_none_is_sent() {
        let w = World::new();
        let update = UpdateDeliverySettings::new(w.settings_store.clone());
        update.execute(Some(input(Some("secret"))), None).await.unwrap();
        let s = update
            .execute(Some(input(None)), QuietHours::new(0, 60).ok())
            .await
            .unwrap();
        assert_eq!(s.smtp.unwrap().password.as_deref(), Some("secret"));
        assert!(s.quiet_hours.is_some());
        let s = update.execute(None, None).await.unwrap();
        assert_eq!(s, DeliverySettings::default());
    }
}
