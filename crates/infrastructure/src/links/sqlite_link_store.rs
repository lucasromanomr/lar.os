use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::links::{Link, LinkIcon, LinkStore, LinkTitle, LinkUrl, NewLink};
use sqlx::SqlitePool;

/// Link shortcuts in the `links_entries` table.
#[derive(Debug, Clone)]
pub struct SqliteLinkStore {
    pool: SqlitePool,
}

impl SqliteLinkStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    title: String,
    url: String,
    icon_kind: String,
    icon_url: Option<String>,
    created_at: i64,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn not_found(id: i64) -> DomainError {
    DomainError::NotFound(format!("link {id}"))
}

impl TryFrom<Row> for Link {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored link", e);
        Ok(Self {
            id: r.id,
            title: LinkTitle::parse(&r.title).map_err(stored)?,
            url: LinkUrl::parse(&r.url).map_err(stored)?,
            icon: LinkIcon::parse(&r.icon_kind, r.icon_url.as_deref()).map_err(stored)?,
            created_at: SystemTime::UNIX_EPOCH
                + Duration::from_secs(u64::try_from(r.created_at).unwrap_or(0)),
        })
    }
}

#[async_trait]
impl LinkStore for SqliteLinkStore {
    async fn list(&self) -> Result<Vec<Link>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, title, url, icon_kind, icon_url, created_at FROM links_entries ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(Link::try_from).collect()
    }

    async fn add(&self, link: &NewLink) -> Result<Link, DomainError> {
        let row: Row = sqlx::query_as(
            "INSERT INTO links_entries (title, url, icon_kind, icon_url, created_at)
             VALUES (?, ?, ?, ?, unixepoch()) RETURNING id, title, url, icon_kind, icon_url, created_at",
        )
        .bind(link.title.as_str())
        .bind(link.url.as_str())
        .bind(link.icon.kind())
        .bind(link.icon.image_url().map(LinkUrl::as_str))
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        row.try_into()
    }

    async fn update(&self, id: i64, link: &NewLink) -> Result<Link, DomainError> {
        let row: Option<Row> = sqlx::query_as(
            "UPDATE links_entries SET title = ?, url = ?, icon_kind = ?, icon_url = ? WHERE id = ?
             RETURNING id, title, url, icon_kind, icon_url, created_at",
        )
        .bind(link.title.as_str())
        .bind(link.url.as_str())
        .bind(link.icon.kind())
        .bind(link.icon.image_url().map(LinkUrl::as_str))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.ok_or_else(|| not_found(id))?.try_into()
    }

    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM links_entries WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(id));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db;

    fn link(title: &str, url: &str) -> NewLink {
        NewLink {
            title: LinkTitle::parse(title).unwrap(),
            url: LinkUrl::parse(url).unwrap(),
            icon: LinkIcon::Favicon,
        }
    }

    #[tokio::test]
    async fn adds_lists_updates_and_removes_in_order() {
        let store = SqliteLinkStore::new(db::memory().await.unwrap());
        let a = store.add(&link("Router", "http://192.168.1.1")).await.unwrap();
        let b = store
            .add(&link("Docs", "https://docs.example.com"))
            .await
            .unwrap();
        let titles = |links: Vec<Link>| links.into_iter().map(|l| l.title.to_string()).collect::<Vec<_>>();
        assert_eq!(titles(store.list().await.unwrap()), ["Router", "Docs"]);

        let changed = store
            .update(a.id, &link("Modem", "http://192.168.0.1"))
            .await
            .unwrap();
        assert_eq!((changed.id, changed.url.as_str()), (a.id, "http://192.168.0.1"));
        assert_eq!(
            titles(store.list().await.unwrap()),
            ["Modem", "Docs"],
            "keeps its place"
        );

        store.remove(b.id).await.unwrap();
        assert!(matches!(store.remove(b.id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(
            store.update(b.id, &link("X", "https://x.y")).await,
            Err(DomainError::NotFound(_))
        ));
        assert_eq!(titles(store.list().await.unwrap()), ["Modem"]);
    }

    #[tokio::test]
    async fn keeps_the_icon_choice() {
        let store = SqliteLinkStore::new(db::memory().await.unwrap());
        let mut logo = link("Logo", "https://example.com");
        logo.icon = LinkIcon::parse("image", Some("https://cdn.example.com/l.png")).unwrap();
        let saved = store.add(&logo).await.unwrap();
        assert_eq!(saved.icon, logo.icon);
        let mut plain = logo.clone();
        plain.icon = LinkIcon::Glyph;
        store.update(saved.id, &plain).await.unwrap();
        assert_eq!(store.list().await.unwrap()[0].icon, LinkIcon::Glyph);
    }
}
