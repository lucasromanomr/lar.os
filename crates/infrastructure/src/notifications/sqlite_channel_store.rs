use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::notifications::{
    Channel, ChannelName, ChannelPatch, ChannelStore, EmailAddress, Level, NewChannel, Target, WebhookFormat,
    WebhookUrl,
};
use sqlx::SqlitePool;

/// Channels in the `notifications_channels` table, secrets included.
#[derive(Debug, Clone)]
pub struct SqliteChannelStore {
    pool: SqlitePool,
}

impl SqliteChannelStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    kind: String,
    address: String,
    secret: String,
    min_level: String,
    enabled: bool,
}

macro_rules! columns {
    () => {
        "id, name, kind, address, secret, min_level, enabled"
    };
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

/// `(kind, address, secret)` columns of a target.
fn columns(t: &Target) -> (&'static str, String, String) {
    match t {
        Target::Email { to } => ("email", to.to_string(), String::new()),
        Target::Webhook { url, format } => ("webhook", format.as_str().to_owned(), url.expose().to_owned()),
        Target::Telegram { bot_token, chat_id } => ("telegram", chat_id.clone(), bot_token.clone()),
    }
}

impl TryFrom<Row> for Channel {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored notification channel", e);
        let target = match r.kind.as_str() {
            "email" => Target::Email {
                to: EmailAddress::parse(&r.address).map_err(stored)?,
            },
            "webhook" => Target::Webhook {
                url: WebhookUrl::parse(&r.secret).map_err(stored)?,
                format: WebhookFormat::parse(&r.address).map_err(stored)?,
            },
            _ => Target::telegram(&r.secret, &r.address).map_err(stored)?,
        };
        Ok(Self {
            id: r.id,
            name: ChannelName::parse(&r.name).map_err(stored)?,
            target,
            min_level: Level::parse(&r.min_level).map_err(stored)?,
            enabled: r.enabled,
        })
    }
}

#[async_trait]
impl ChannelStore for SqliteChannelStore {
    async fn list(&self) -> Result<Vec<Channel>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM notifications_channels ORDER BY id"
        ))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(Channel::try_from).collect()
    }

    async fn get(&self, id: i64) -> Result<Channel, DomainError> {
        let row: Option<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM notifications_channels WHERE id = ?"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.ok_or_else(|| DomainError::NotFound(format!("channel {id}")))?
            .try_into()
    }

    async fn add(&self, c: &NewChannel) -> Result<Channel, DomainError> {
        let (kind, address, secret) = columns(&c.target);
        let row: Row = sqlx::query_as(concat!(
            "INSERT INTO notifications_channels (name, kind, address, secret, min_level)
             VALUES (?, ?, ?, ?, ?) RETURNING ",
            columns!()
        ))
        .bind(c.name.as_str())
        .bind(kind)
        .bind(address)
        .bind(secret)
        .bind(c.min_level.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        row.try_into()
    }

    async fn update(&self, id: i64, p: &ChannelPatch) -> Result<Channel, DomainError> {
        let row: Option<Row> = sqlx::query_as(concat!(
            "UPDATE notifications_channels SET name = COALESCE(?, name), min_level = COALESCE(?, min_level),
                 enabled = COALESCE(?, enabled)
             WHERE id = ? RETURNING ",
            columns!()
        ))
        .bind(p.name.as_ref().map(ChannelName::as_str))
        .bind(p.min_level.map(Level::as_str))
        .bind(p.enabled)
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.ok_or_else(|| DomainError::NotFound(format!("channel {id}")))?
            .try_into()
    }

    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM notifications_channels WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("channel {id}")));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db;

    fn new(name: &str, target: Target) -> NewChannel {
        NewChannel {
            name: ChannelName::parse(name).unwrap(),
            target,
            min_level: Level::Warning,
        }
    }

    #[tokio::test]
    async fn round_trips_every_kind() {
        let store = SqliteChannelStore::new(db::memory().await.unwrap());
        let targets = [
            Target::Email {
                to: EmailAddress::parse("a@b.com").unwrap(),
            },
            Target::Webhook {
                url: WebhookUrl::parse("https://discord.com/api/webhooks/1/x").unwrap(),
                format: WebhookFormat::Discord,
            },
            Target::telegram("123456:ABCdefGHIjklMNOpqrSTUvwx", "-1001").unwrap(),
        ];
        for (i, t) in targets.iter().enumerate() {
            let saved = store.add(&new(&format!("c{i}"), t.clone())).await.unwrap();
            assert_eq!(&saved.target, t);
            assert!(saved.enabled);
        }
        assert_eq!(store.list().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn updates_only_what_the_patch_sets_and_removes() {
        let store = SqliteChannelStore::new(db::memory().await.unwrap());
        let c = store
            .add(&new(
                "Mail",
                Target::Email {
                    to: EmailAddress::parse("a@b.com").unwrap(),
                },
            ))
            .await
            .unwrap();
        let u = store
            .update(
                c.id,
                &ChannelPatch {
                    enabled: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(
            (u.name.as_str(), u.min_level, u.enabled),
            ("Mail", Level::Warning, false)
        );
        let u = store
            .update(
                c.id,
                &ChannelPatch {
                    name: ChannelName::parse("Inbox").ok(),
                    min_level: Some(Level::Info),
                    enabled: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            (u.name.as_str(), u.min_level, u.enabled),
            ("Inbox", Level::Info, false)
        );
        store.remove(c.id).await.unwrap();
        assert!(matches!(store.get(c.id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(
            store.update(c.id, &ChannelPatch::default()).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
