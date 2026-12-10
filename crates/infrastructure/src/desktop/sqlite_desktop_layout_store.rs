use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::desktop::{DesktopItem, DesktopItemId, DesktopLayout, DesktopLayoutStore};
use sqlx::SqlitePool;

/// The desktop layout in the `desktop_layout_items` table.
#[derive(Debug, Clone)]
pub struct SqliteDesktopLayoutStore {
    pool: SqlitePool,
}

impl SqliteDesktopLayoutStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    x: i64,
    y: i64,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

impl TryFrom<Row> for DesktopItem {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored desktop item", e);
        let coordinate =
            |v: i64| u32::try_from(v).map_err(|e| DomainError::external("stored desktop item", e));
        DesktopItem::new(
            DesktopItemId::parse(&r.id).map_err(stored)?,
            coordinate(r.x)?,
            coordinate(r.y)?,
        )
        .map_err(stored)
    }
}

#[async_trait]
impl DesktopLayoutStore for SqliteDesktopLayoutStore {
    async fn load(&self) -> Result<DesktopLayout, DomainError> {
        let rows: Vec<Row> = sqlx::query_as("SELECT id, x, y FROM desktop_layout_items ORDER BY position")
            .fetch_all(&self.pool)
            .await
            .map_err(db)?;
        let items = rows
            .into_iter()
            .map(DesktopItem::try_from)
            .collect::<Result<_, _>>()?;
        DesktopLayout::new(items).map_err(|e| DomainError::external("stored desktop layout", e))
    }

    async fn save(&self, layout: &DesktopLayout) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        sqlx::query("DELETE FROM desktop_layout_items")
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        for (position, item) in (0_i64..).zip(layout.items()) {
            sqlx::query("INSERT INTO desktop_layout_items (id, x, y, position) VALUES (?, ?, ?, ?)")
                .bind(item.id.as_str())
                .bind(i64::from(item.x))
                .bind(i64::from(item.y))
                .bind(position)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        tx.commit().await.map_err(db)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db;

    fn layout(items: &[(&str, u32, u32)]) -> DesktopLayout {
        DesktopLayout::new(
            items
                .iter()
                .map(|(id, x, y)| DesktopItem::new(DesktopItemId::parse(id).unwrap(), *x, *y).unwrap())
                .collect(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn starts_empty_then_replaces_the_whole_layout_in_order() {
        let store = SqliteDesktopLayoutStore::new(db::memory().await.unwrap());
        assert!(store.load().await.unwrap().items().is_empty());

        store
            .save(&layout(&[("app:b", 5, 6), ("app:a", 1, 2)]))
            .await
            .unwrap();
        assert_eq!(
            store.load().await.unwrap(),
            layout(&[("app:b", 5, 6), ("app:a", 1, 2)])
        );

        store.save(&layout(&[("link:3", 100, 200)])).await.unwrap();
        assert_eq!(store.load().await.unwrap(), layout(&[("link:3", 100, 200)]));
    }
}
