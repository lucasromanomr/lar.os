use std::fmt;

use super::{EmailAddress, Level, WebhookUrl};
use crate::DomainError;

/// The name people give a channel ("My phone", "Family group"): 1 to 64 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelName(String);

impl ChannelName {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let s = raw.trim();
        if s.is_empty() || s.chars().count() > 64 || s.chars().any(char::is_control) {
            return Err(DomainError::invalid(
                "channel_name_invalid",
                "a channel name has 1 to 64 characters",
            ));
        }
        Ok(Self(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChannelName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// How a webhook body is shaped, after the service that receives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookFormat {
    /// JSON with every field (Home Assistant, n8n, anything custom).
    Generic,
    Discord,
    Slack,
    /// A plain-text post to an ntfy topic URL, with title and priority headers.
    Ntfy,
}

impl WebhookFormat {
    pub const ALL: [Self; 4] = [Self::Generic, Self::Discord, Self::Slack, Self::Ntfy];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Discord => "discord",
            Self::Slack => "slack",
            Self::Ntfy => "ntfy",
        }
    }

    pub fn parse(s: &str) -> Result<Self, DomainError> {
        Self::ALL
            .into_iter()
            .find(|f| f.as_str() == s)
            .ok_or_else(|| DomainError::Invalid(format!("unknown webhook format {s:?}")))
    }
}

/// Where a channel delivers.
#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    /// Through the SMTP server in the delivery settings.
    Email {
        to: EmailAddress,
    },
    Webhook {
        url: WebhookUrl,
        format: WebhookFormat,
    },
    /// A Telegram bot writing to a chat (person, group or channel).
    Telegram {
        bot_token: String,
        chat_id: String,
    },
}

impl Target {
    /// A Telegram target: the token BotFather gave and the chat's numeric id or `@name`.
    pub fn telegram(bot_token: &str, chat_id: &str) -> Result<Self, DomainError> {
        let token = bot_token.trim();
        let chat = chat_id.trim();
        // Tokens look like `123456:ABC-def_...`.
        let token_ok = token.split_once(':').is_some_and(|(id, key)| {
            !id.is_empty()
                && id.chars().all(|c| c.is_ascii_digit())
                && key.len() >= 20
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        });
        if !token_ok {
            return Err(DomainError::invalid(
                "telegram_token_invalid",
                "not a Telegram bot token",
            ));
        }
        let chat_ok = !chat.is_empty()
            && chat.len() <= 64
            && (chat
                .strip_prefix('-')
                .unwrap_or(chat)
                .chars()
                .all(|c| c.is_ascii_digit())
                || (chat.starts_with('@')
                    && chat[1..].chars().all(|c| c.is_ascii_alphanumeric() || c == '_')));
        if !chat_ok {
            return Err(DomainError::invalid(
                "telegram_chat_invalid",
                "not a Telegram chat id",
            ));
        }
        Ok(Self::Telegram {
            bot_token: token.to_owned(),
            chat_id: chat.to_owned(),
        })
    }

    /// Stable kind name: `email`, `webhook` or `telegram`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Email { .. } => "email",
            Self::Webhook { .. } => "webhook",
            Self::Telegram { .. } => "telegram",
        }
    }

    /// What can be shown back without the secret: the address, the webhook's
    /// host or the chat id.
    pub fn summary(&self) -> String {
        match self {
            Self::Email { to } => to.to_string(),
            Self::Webhook { url, .. } => url.host().to_owned(),
            Self::Telegram { chat_id, .. } => chat_id.clone(),
        }
    }
}

impl fmt::Debug for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Target::{}({})", self.kind(), self.summary())
    }
}

/// A channel to save.
#[derive(Debug, Clone, PartialEq)]
pub struct NewChannel {
    pub name: ChannelName,
    pub target: Target,
    /// Only notifications at this level or above are sent.
    pub min_level: Level,
}

/// A saved channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub id: i64,
    pub name: ChannelName,
    pub target: Target,
    pub min_level: Level,
    pub enabled: bool,
}

impl Channel {
    /// Whether a notification at `level` goes out through this channel.
    pub fn wants(&self, level: Level) -> bool {
        self.enabled && level >= self.min_level
    }
}

/// What can change on a saved channel; the target stays (remove and add again).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChannelPatch {
    pub name: Option<ChannelName>,
    pub min_level: Option<Level>,
    pub enabled: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_targets_check_token_and_chat() {
        let t = Target::telegram("123456:ABCdefGHIjklMNOpqrSTUvwx_-1", "-100123").unwrap();
        assert_eq!(t.summary(), "-100123");
        assert!(!format!("{t:?}").contains("ABCdef"));
        assert!(Target::telegram("123456:ABCdefGHIjklMNOpqrSTUvwx", "@my_channel").is_ok());
        assert!(Target::telegram("nope", "1").is_err());
        assert!(Target::telegram("123456:ABCdefGHIjklMNOpqrSTUvwx", "a b").is_err());
    }

    #[test]
    fn channels_send_from_their_level_up_when_enabled() {
        let mut c = Channel {
            id: 1,
            name: ChannelName::parse("Phone").unwrap(),
            target: Target::Email {
                to: EmailAddress::parse("a@b.com").unwrap(),
            },
            min_level: Level::Warning,
            enabled: true,
        };
        assert!(!c.wants(Level::Info));
        assert!(c.wants(Level::Critical));
        c.enabled = false;
        assert!(!c.wants(Level::Critical));
    }

    #[test]
    fn names_and_formats_validate() {
        assert!(ChannelName::parse("  ").is_err());
        assert!(ChannelName::parse(&"x".repeat(65)).is_err());
        assert_eq!(WebhookFormat::parse("ntfy").ok(), Some(WebhookFormat::Ntfy));
        assert!(WebhookFormat::parse("irc").is_err());
    }
}
