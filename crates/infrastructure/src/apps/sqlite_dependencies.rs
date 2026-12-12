//! Startup links survive updates. Uninstalling the target revokes the grant.

use lar_domain::DomainError;
use lar_domain::apps::{AppDependency, AppId, DependencyGraph};
use sqlx::{SqliteConnection, SqlitePool};

fn db(error: sqlx::Error) -> DomainError {
    DomainError::external("database", error)
}

async fn read(conn: &mut SqliteConnection) -> Result<DependencyGraph, DomainError> {
    let rows = sqlx::query_as::<_, (String, String, bool, bool)>(
        "SELECT owner, target, required, approved FROM app_dependencies ORDER BY owner, target",
    )
    .fetch_all(conn)
    .await
    .map_err(db)?;
    let mut graph = DependencyGraph::default();
    for (owner, target, required, approved) in rows {
        graph
            .0
            .entry(AppId::parse(&owner)?)
            .or_default()
            .push(AppDependency {
                id: AppId::parse(&target)?,
                required,
                approved,
            });
    }
    Ok(graph)
}

pub(super) async fn snapshot(pool: &SqlitePool) -> Result<DependencyGraph, DomainError> {
    let mut conn = pool.acquire().await.map_err(db)?;
    read(&mut conn).await
}

async fn installed(conn: &mut SqliteConnection, id: &AppId) -> Result<bool, DomainError> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM apps_installed WHERE id = ?)")
        .bind(id.as_str())
        .fetch_one(conn)
        .await
        .map_err(db)
}

pub(super) async fn replace(
    pool: &SqlitePool,
    owner: &AppId,
    links: &[AppDependency],
) -> Result<(), DomainError> {
    DependencyGraph::check_links(owner, links)?;
    let mut tx = pool.begin().await.map_err(db)?;
    // Take SQLite's write lock before reading any other owner's links.
    sqlx::query("DELETE FROM app_dependencies WHERE owner = ?")
        .bind(owner.as_str())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    if !installed(&mut tx, owner).await? {
        return Err(DomainError::NotFound(format!("app {owner}")));
    }
    for link in links {
        if link.approved && !installed(&mut tx, &link.id).await? {
            return Err(
                DomainError::conflict("app_dependency_missing", "install before granting startup")
                    .with("app", &link.id),
            );
        }
        sqlx::query("INSERT INTO app_dependencies (owner, target, required, approved) VALUES (?, ?, ?, ?)")
            .bind(owner.as_str())
            .bind(link.id.as_str())
            .bind(link.required)
            .bind(link.approved)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    read(&mut tx).await?.validate()?;
    tx.commit().await.map_err(db)
}

pub(super) async fn delete_app(pool: &SqlitePool, id: &AppId) -> Result<bool, DomainError> {
    let mut tx = pool.begin().await.map_err(db)?;
    for sql in [
        "DELETE FROM apps_update_stops WHERE app_id=?",
        "DELETE FROM apps_update_points WHERE app_id=?",
        "DELETE FROM apps_update_protection WHERE app_id=?",
    ] {
        sqlx::query(sql)
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    let deleted = sqlx::query("DELETE FROM apps_installed WHERE id = ?")
        .bind(id.as_str())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM app_dependencies WHERE owner = ?")
        .bind(id.as_str())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query("UPDATE app_dependencies SET approved = 0 WHERE target = ?")
        .bind(id.as_str())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(deleted.rows_affected() > 0)
}
