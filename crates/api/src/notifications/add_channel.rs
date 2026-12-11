use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::notifications::{
    ChannelName, EmailAddress, Level, NewChannel, Target, WebhookFormat, WebhookUrl,
};
use serde::Deserialize;
use ts_rs::TS;

use super::{ChannelDto, NotificationsState, detached};
use crate::error::ApiError;

/// Body of `POST /api/v1/notifications/channels`. Which fields count depends on `kind`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewChannelDto {
    pub name: String,
    /// `email`, `webhook` or `telegram`.
    pub kind: String,
    /// `info`, `warning` or `critical`.
    pub min_level: String,
    /// For `email`.
    #[ts(optional)]
    pub email: Option<String>,
    /// For `webhook`: the full URL, kept secret.
    #[ts(optional)]
    pub url: Option<String>,
    /// For `webhook`: `generic`, `discord`, `slack` or `ntfy`.
    #[ts(optional)]
    pub format: Option<String>,
    /// For `telegram`: the token BotFather gave, kept secret.
    #[ts(optional)]
    pub bot_token: Option<String>,
    /// For `telegram`: numeric id or `@channel`.
    #[ts(optional)]
    pub chat_id: Option<String>,
}

impl NewChannelDto {
    fn into_new(self) -> Result<NewChannel, DomainError> {
        let field = |v: Option<String>| v.unwrap_or_default();
        let target = match self.kind.as_str() {
            "email" => Target::Email {
                to: EmailAddress::parse(&field(self.email))?,
            },
            "webhook" => Target::Webhook {
                url: WebhookUrl::parse(&field(self.url))?,
                format: WebhookFormat::parse(self.format.as_deref().unwrap_or("generic"))?,
            },
            "telegram" => Target::telegram(&field(self.bot_token), &field(self.chat_id))?,
            other => return Err(DomainError::Invalid(format!("unknown channel kind {other:?}"))),
        };
        Ok(NewChannel {
            name: ChannelName::parse(&self.name)?,
            target,
            min_level: Level::parse(&self.min_level)?,
        })
    }
}

/// `POST /api/v1/notifications/channels`: `201` with the channel (secret left out).
pub async fn handle(
    State(state): State<NotificationsState>,
    Json(dto): Json<NewChannelDto>,
) -> Result<(StatusCode, Json<ChannelDto>), ApiError> {
    let channel = dto.into_new()?;
    let add = state.add_channel;
    let saved = detached("channel add", async move { add.execute(channel).await }).await?;
    Ok((StatusCode::CREATED, Json(saved.into())))
}
