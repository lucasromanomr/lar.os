//! Per-app backup policy and version metadata. No Compose or environment values.

use std::collections::BTreeMap;
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, ComposeDigest, ImageRef, ImageTagOverride, UpdatePoint, UpdatePointStore, UpdateProtection,
};
use lar_domain::backups::{PlanId, SnapshotId};
use sqlx::SqlitePool;

/// Recent history stays small even if plan retention is unlimited.
const HISTORY: i64 = 10;

/// SQLite store shared by the updater and application settings.
#[derive(Debug)]
pub struct SqliteUpdatePoints(pub SqlitePool);

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("app recovery points", e)
}

fn invalid(_: serde_json::Error) -> DomainError {
    DomainError::Invalid("invalid recovery point metadata".into())
}

#[derive(sqlx::FromRow)]
struct Row {
    plan_id: i64,
    snapshot: String,
    created_at: i64,
    version: Option<String>,
    base_hash: String,
    rendered_hash: String,
    images: String,
    tags: String,
    skipped: String,
}

impl Row {
    fn point(self) -> Result<UpdatePoint, DomainError> {
        let digest = |s: &str| ComposeDigest::parse(s).ok_or(DomainError::Forbidden);
        let images: BTreeMap<String, String> = serde_json::from_str(&self.images).map_err(invalid)?;
        let tags: Vec<(String, String)> = serde_json::from_str(&self.tags).map_err(invalid)?;
        Ok(UpdatePoint {
            plan: PlanId(self.plan_id),
            snapshot: SnapshotId::parse(&self.snapshot)?,
            created_at: UNIX_EPOCH + Duration::from_secs(self.created_at.max(0).unsigned_abs()),
            version: self.version,
            base: digest(&self.base_hash)?,
            rendered: digest(&self.rendered_hash)?,
            images: images
                .into_iter()
                .map(|(name, image)| (name, ImageRef::parse(&image)))
                .collect(),
            tags: tags
                .into_iter()
                .map(|(service, tag)| ImageTagOverride { service, tag })
                .collect(),
            skipped: serde_json::from_str(&self.skipped).map_err(invalid)?,
        })
    }
}

#[async_trait]
impl UpdatePointStore for SqliteUpdatePoints {
    async fn remember_running(&self, app: &AppId, containers: &[String]) -> Result<(), DomainError> {
        let query = if containers.is_empty() {
            sqlx::query("DELETE FROM apps_update_stops WHERE app_id=?")
        } else {
            sqlx::query("INSERT OR REPLACE INTO apps_update_stops (containers, app_id) VALUES (?, ?)")
                .bind(serde_json::to_string(containers).map_err(invalid)?)
        };
        query
            .bind(app.as_str())
            .execute(&self.0)
            .await
            .map(drop)
            .map_err(db)
    }

    async fn stopped_for_copy(&self) -> Result<BTreeMap<AppId, Vec<String>>, DomainError> {
        sqlx::query_as::<_, (String, String)>("SELECT app_id, containers FROM apps_update_stops")
            .fetch_all(&self.0)
            .await
            .map_err(db)?
            .into_iter()
            .map(|(app, ids)| Ok((AppId::parse(&app)?, serde_json::from_str(&ids).map_err(invalid)?)))
            .collect()
    }

    async fn policy(&self, app: &AppId) -> Result<UpdateProtection, DomainError> {
        let row: Option<Option<i64>> =
            sqlx::query_scalar("SELECT plan_id FROM apps_update_protection WHERE app_id=?")
                .bind(app.as_str())
                .fetch_optional(&self.0)
                .await
                .map_err(db)?;
        Ok(match row {
            None => UpdateProtection::Off,
            Some(None) => UpdateProtection::Missing,
            Some(Some(id)) => UpdateProtection::Required(PlanId(id)),
        })
    }

    async fn configure(&self, app: &AppId, plan: Option<PlanId>) -> Result<(), DomainError> {
        let query = if let Some(plan) = plan {
            sqlx::query("INSERT OR REPLACE INTO apps_update_protection (plan_id, app_id) VALUES (?,?)")
                .bind(plan.0)
        } else {
            sqlx::query("DELETE FROM apps_update_protection WHERE app_id=?")
        };
        query
            .bind(app.as_str())
            .execute(&self.0)
            .await
            .map(drop)
            .map_err(db)
    }

    async fn recent(&self, app: &AppId) -> Result<Vec<UpdatePoint>, DomainError> {
        sqlx::query_as::<_, Row>("SELECT * FROM apps_update_points WHERE app_id=? ORDER BY id DESC LIMIT ?")
            .bind(app.as_str())
            .bind(HISTORY)
            .fetch_all(&self.0)
            .await
            .map_err(db)?
            .into_iter()
            .map(Row::point)
            .collect()
    }

    async fn record(&self, app: &AppId, point: &UpdatePoint) -> Result<(), DomainError> {
        let mut tx = self.0.begin().await.map_err(db)?;
        let images: BTreeMap<_, _> = point.images.iter().map(|(s, i)| (s, i.to_string())).collect();
        let tags: Vec<_> = point.tags.iter().map(|t| (&t.service, &t.tag)).collect();
        sqlx::query("INSERT INTO apps_update_points (app_id,plan_id,snapshot,created_at,version,base_hash,rendered_hash,images,tags,skipped) VALUES (?,?,?,?,?,?,?,?,?,?)")
            .bind(app.as_str()).bind(point.plan.0).bind(point.snapshot.as_str())
            .bind(i64::try_from(point.created_at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()).unwrap_or_default())
            .bind(&point.version).bind(point.base.as_str()).bind(point.rendered.as_str())
            .bind(serde_json::to_string(&images).map_err(invalid)?)
            .bind(serde_json::to_string(&tags).map_err(invalid)?)
            .bind(serde_json::to_string(&point.skipped).map_err(invalid)?)
            .execute(&mut *tx).await.map_err(db)?;
        sqlx::query("DELETE FROM apps_update_points WHERE app_id=? AND id NOT IN (SELECT id FROM apps_update_points WHERE app_id=? ORDER BY id DESC LIMIT ?)")
            .bind(app.as_str()).bind(app.as_str()).bind(HISTORY).execute(&mut *tx).await.map_err(db)?;
        tx.commit().await.map_err(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn protection_survives_the_plan_being_deleted_and_its_id_reused() {
        let pool = crate::db::memory().await.unwrap();
        let store = SqliteUpdatePoints(pool.clone());
        let id = AppId::parse("web").unwrap();
        let insert = "INSERT INTO backups_plans (id, name, folder, password, system, apps_all, apps, folders, keep_last, keep_daily, keep_weekly, keep_monthly, stop_apps, created_at)
            VALUES (1, 'Daily', 'Backups', 'a long secret phrase', 1, 1, '[]', '[]', 2, 2, 1, 1, 0, 10)";
        sqlx::query(insert).execute(&pool).await.unwrap();
        assert_eq!(store.policy(&id).await.unwrap(), UpdateProtection::Off);
        store.configure(&id, Some(PlanId(1))).await.unwrap();
        assert_eq!(
            store.policy(&id).await.unwrap(),
            UpdateProtection::Required(PlanId(1))
        );
        let point = UpdatePoint {
            plan: PlanId(1),
            snapshot: SnapshotId::parse(&"ab".repeat(32)).unwrap(),
            created_at: UNIX_EPOCH + Duration::from_secs(30),
            version: Some("1.0".into()),
            base: ComposeDigest::of("base"),
            rendered: ComposeDigest::of("rendered"),
            images: BTreeMap::from([("web".to_owned(), ImageRef::parse("example:1@sha256:abc"))]),
            tags: vec![ImageTagOverride {
                service: "web".into(),
                tag: "1".into(),
            }],
            skipped: vec!["/media".into()],
        };
        store.record(&id, &point).await.unwrap();
        assert_eq!(store.recent(&id).await.unwrap(), [point]);
        sqlx::query("DELETE FROM backups_plans WHERE id=1")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(insert).execute(&pool).await.unwrap();
        assert_eq!(store.policy(&id).await.unwrap(), UpdateProtection::Missing);
        assert!(store.recent(&id).await.unwrap().is_empty());
        store.configure(&id, None).await.unwrap();
        assert_eq!(store.policy(&id).await.unwrap(), UpdateProtection::Off);
    }
}
