use crate::model::{Fixture, FixtureGroup, SceneRecord, SceneSummary};
use anyhow::Context;
use sqlx::{sqlite::{SqliteConnectOptions, SqlitePoolOptions}, Row, SqlitePool};
use std::str::FromStr;

pub async fn connect(url: &str) -> anyhow::Result<SqlitePool> {
    let options = SqliteConnectOptions::from_str(url)?.create_if_missing(true);
    Ok(SqlitePoolOptions::new().max_connections(5).connect_with(options).await?)
}

/// Apply additive, versioned SQLite migrations. Existing prototype databases are
/// adopted as schema version 1 without dropping or rewriting user data.
pub async fn initialize(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query("PRAGMA journal_mode = WAL").execute(pool).await?;
    sqlx::query("PRAGMA foreign_keys = ON").execute(pool).await?;

    let mut version: i64 = sqlx::query_scalar("PRAGMA user_version").fetch_one(pool).await?;
    if version < 1 {
        let mut tx = pool.begin().await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS fixtures (id TEXT PRIMARY KEY, name TEXT NOT NULL, universe INTEGER NOT NULL, address INTEGER NOT NULL, channels_json TEXT NOT NULL)").execute(&mut *tx).await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS scenes (id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at TEXT NOT NULL, values_json TEXT NOT NULL)").execute(&mut *tx).await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)").execute(&mut *tx).await?;
        sqlx::query("INSERT OR IGNORE INTO schema_migrations(version) VALUES (1)").execute(&mut *tx).await?;
        sqlx::query("PRAGMA user_version = 1").execute(&mut *tx).await?;
        tx.commit().await?;
        version = 1;
    }
    if version < 2 {
        let mut tx = pool.begin().await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS show_files (id TEXT PRIMARY KEY, name TEXT NOT NULL, format_version INTEGER NOT NULL, document_json TEXT NOT NULL, updated_at TEXT NOT NULL)").execute(&mut *tx).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS idx_scenes_created_at ON scenes(created_at)").execute(&mut *tx).await?;
        sqlx::query("INSERT OR IGNORE INTO schema_migrations(version) VALUES (2)").execute(&mut *tx).await?;
        sqlx::query("PRAGMA user_version = 2").execute(&mut *tx).await?;
        tx.commit().await?;
        version = 2;
    }
    if version < 3 {
        let mut tx = pool.begin().await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS fixture_groups (id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, fixture_ids_json TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)").execute(&mut *tx).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS idx_fixture_groups_name ON fixture_groups(name)").execute(&mut *tx).await?;
        sqlx::query("INSERT OR IGNORE INTO schema_migrations(version) VALUES (3)").execute(&mut *tx).await?;
        sqlx::query("PRAGMA user_version = 3").execute(&mut *tx).await?;
        tx.commit().await?;
        version = 3;
    }
    if version > 3 {
        anyhow::bail!("Database schema version {} is newer than this server supports", version);
    }
    Ok(())
}

pub async fn load_fixtures(pool: &SqlitePool) -> anyhow::Result<Vec<Fixture>> {
    let rows = sqlx::query("SELECT id, name, universe, address, channels_json FROM fixtures ORDER BY universe, address").fetch_all(pool).await?;
    rows.into_iter().map(|row| {
        let channels: String = row.try_get("channels_json")?;
        Ok(Fixture {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            universe: row.try_get::<i64, _>("universe")? as u16,
            address: row.try_get::<i64, _>("address")? as usize,
            channels: serde_json::from_str(&channels).context("invalid fixture channel JSON")?,
        })
    }).collect()
}

/// Insert an imported patch as one SQLite transaction. A single invalid row or
/// constraint failure rolls the entire import back.
pub async fn insert_fixtures_atomic(pool: &SqlitePool, fixtures: &[Fixture]) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    for fixture in fixtures {
        sqlx::query("INSERT INTO fixtures (id,name,universe,address,channels_json) VALUES (?,?,?,?,?)")
            .bind(&fixture.id).bind(&fixture.name).bind(fixture.universe as i64).bind(fixture.address as i64)
            .bind(serde_json::to_string(&fixture.channels)?).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn insert_fixture(pool: &SqlitePool, fixture: &Fixture) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO fixtures (id,name,universe,address,channels_json) VALUES (?,?,?,?,?)")
        .bind(&fixture.id).bind(&fixture.name).bind(fixture.universe as i64).bind(fixture.address as i64)
        .bind(serde_json::to_string(&fixture.channels)?).execute(pool).await?;
    Ok(())
}

pub async fn update_fixture(pool: &SqlitePool, fixture: &Fixture) -> anyhow::Result<()> {
    sqlx::query("UPDATE fixtures SET name=?, universe=?, address=?, channels_json=? WHERE id=?")
        .bind(&fixture.name).bind(fixture.universe as i64).bind(fixture.address as i64)
        .bind(serde_json::to_string(&fixture.channels)?).bind(&fixture.id).execute(pool).await?;
    Ok(())
}

pub async fn delete_fixture(pool: &SqlitePool, id: &str) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let rows = sqlx::query("SELECT id,fixture_ids_json FROM fixture_groups")
        .fetch_all(&mut *tx).await?;
    for row in rows {
        let group_id: String = row.try_get("id")?;
        let raw_ids: String = row.try_get("fixture_ids_json")?;
        let mut fixture_ids: Vec<String> = serde_json::from_str(&raw_ids)
            .context("invalid fixture group JSON")?;
        let before = fixture_ids.len();
        fixture_ids.retain(|fixture_id| fixture_id != id);
        if fixture_ids.len() == before { continue; }
        if fixture_ids.is_empty() {
            sqlx::query("DELETE FROM fixture_groups WHERE id=?")
                .bind(group_id).execute(&mut *tx).await?;
        } else {
            sqlx::query("UPDATE fixture_groups SET fixture_ids_json=?,updated_at=? WHERE id=?")
                .bind(serde_json::to_string(&fixture_ids)?)
                .bind(chrono::Utc::now().to_rfc3339())
                .bind(group_id).execute(&mut *tx).await?;
        }
    }
    sqlx::query("DELETE FROM fixtures WHERE id=?").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn load_groups(pool: &SqlitePool) -> anyhow::Result<Vec<FixtureGroup>> {
    let rows = sqlx::query("SELECT id,name,fixture_ids_json,created_at,updated_at FROM fixture_groups ORDER BY name")
        .fetch_all(pool).await?;
    rows.into_iter().map(|row| {
        let fixture_ids: String = row.try_get("fixture_ids_json")?;
        Ok(FixtureGroup {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            fixture_ids: serde_json::from_str(&fixture_ids).context("invalid fixture group JSON")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }).collect()
}

pub async fn insert_group(pool: &SqlitePool, group: &FixtureGroup) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO fixture_groups (id,name,fixture_ids_json,created_at,updated_at) VALUES (?,?,?,?,?)")
        .bind(&group.id).bind(&group.name).bind(serde_json::to_string(&group.fixture_ids)?)
        .bind(&group.created_at).bind(&group.updated_at).execute(pool).await?;
    Ok(())
}

pub async fn update_group(pool: &SqlitePool, group: &FixtureGroup) -> anyhow::Result<()> {
    sqlx::query("UPDATE fixture_groups SET name=?,fixture_ids_json=?,updated_at=? WHERE id=?")
        .bind(&group.name).bind(serde_json::to_string(&group.fixture_ids)?)
        .bind(&group.updated_at).bind(&group.id).execute(pool).await?;
    Ok(())
}

pub async fn delete_group(pool: &SqlitePool, id: &str) -> anyhow::Result<bool> {
    let result = sqlx::query("DELETE FROM fixture_groups WHERE id=?").bind(id).execute(pool).await?;
    Ok(result.rows_affected() > 0)
}

pub async fn insert_scene(pool: &SqlitePool, scene: &SceneRecord) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO scenes (id,name,created_at,values_json) VALUES (?,?,?,?)")
        .bind(&scene.id).bind(&scene.name).bind(&scene.created_at)
        .bind(serde_json::to_string(&scene.values)?).execute(pool).await?;
    Ok(())
}

pub async fn load_scene_summaries(pool: &SqlitePool) -> anyhow::Result<Vec<SceneSummary>> {
    let rows = sqlx::query("SELECT id,name,created_at FROM scenes ORDER BY created_at DESC").fetch_all(pool).await?;
    rows.into_iter().map(|row| Ok(SceneSummary {
        id: row.try_get("id")?, name: row.try_get("name")?, created_at: row.try_get("created_at")?,
    })).collect()
}

pub async fn load_scene(pool: &SqlitePool, id: &str) -> anyhow::Result<Option<SceneRecord>> {
    let row = sqlx::query("SELECT id,name,created_at,values_json FROM scenes WHERE id=?").bind(id).fetch_optional(pool).await?;
    row.map(|row| {
        let values: String = row.try_get("values_json")?;
        Ok(SceneRecord {
            id: row.try_get("id")?, name: row.try_get("name")?, created_at: row.try_get("created_at")?,
            values: serde_json::from_str(&values).context("invalid scene values JSON")?,
        })
    }).transpose()
}

pub async fn delete_scene(pool: &SqlitePool, id: &str) -> anyhow::Result<bool> {
    let result = sqlx::query("DELETE FROM scenes WHERE id=?").bind(id).execute(pool).await?;
    Ok(result.rows_affected() > 0)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FixtureChannel;
    use sqlx::sqlite::SqlitePoolOptions;

    fn fixture(id: &str, address: usize) -> Fixture {
        Fixture {
            id: id.into(),
            name: format!("Fixture {id}"),
            universe: 1,
            address,
            channels: vec![FixtureChannel {
                name: "Dimmer".into(),
                attribute: "dimmer".into(),
                value: 0,
            }],
        }
    }

    async fn test_pool() -> SqlitePool {
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory SQLite pool")
    }

    #[tokio::test]
    async fn migrations_are_repeatable_and_create_versioned_show_storage() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        initialize(&pool).await.unwrap();

        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&pool)
            .await
            .unwrap();
        let show_table: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='show_files'"
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let group_table: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='fixture_groups'"
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(version, 3);
        assert_eq!(show_table, 1);
        assert_eq!(group_table, 1);
    }

    #[tokio::test]
    async fn migration_adopts_existing_prototype_tables_without_losing_rows() {
        let pool = test_pool().await;
        sqlx::query("CREATE TABLE fixtures (id TEXT PRIMARY KEY, name TEXT NOT NULL, universe INTEGER NOT NULL, address INTEGER NOT NULL, channels_json TEXT NOT NULL)")
            .execute(&pool).await.unwrap();
        sqlx::query("CREATE TABLE scenes (id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at TEXT NOT NULL, values_json TEXT NOT NULL)")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO fixtures VALUES ('legacy','Legacy wash',1,1,'[]')")
            .execute(&pool).await.unwrap();

        initialize(&pool).await.unwrap();
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fixtures WHERE id='legacy'")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(rows, 1);
    }

    #[tokio::test]
    async fn patch_batch_rolls_back_every_fixture_when_one_insert_fails() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();

        let batch = [fixture("duplicate", 1), fixture("duplicate", 20)];
        let result = insert_fixtures_atomic(&pool, &batch);
        assert!(result.await.is_err());

        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fixtures")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(rows, 0);
    }

    #[tokio::test]
    async fn fixture_groups_round_trip_through_sqlite() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        let group = FixtureGroup {
            id: "front-wash".into(),
            name: "Front Wash".into(),
            fixture_ids: vec!["left".into(), "right".into()],
            created_at: "2026-12-09T10:00:00Z".into(),
            updated_at: "2026-12-09T10:00:00Z".into(),
        };
        insert_group(&pool, &group).await.unwrap();
        let loaded = load_groups(&pool).await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Front Wash");
        assert_eq!(loaded[0].fixture_ids, vec!["left", "right"]);
        assert!(delete_group(&pool, "front-wash").await.unwrap());
        assert!(load_groups(&pool).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn deleting_fixture_detaches_it_from_groups_and_removes_empty_groups() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        insert_fixture(&pool, &fixture("left", 1)).await.unwrap();
        insert_group(&pool, &FixtureGroup {
            id: "pair".into(),
            name: "Pair".into(),
            fixture_ids: vec!["left".into(), "right".into()],
            created_at: "2026-12-09T10:00:00Z".into(),
            updated_at: "2026-12-09T10:00:00Z".into(),
        }).await.unwrap();
        insert_group(&pool, &FixtureGroup {
            id: "single".into(),
            name: "Single".into(),
            fixture_ids: vec!["left".into()],
            created_at: "2026-12-09T10:00:00Z".into(),
            updated_at: "2026-12-09T10:00:00Z".into(),
        }).await.unwrap();

        delete_fixture(&pool, "left").await.unwrap();
        let groups = load_groups(&pool).await.unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].fixture_ids, vec!["right"]);
    }

    #[tokio::test]
    async fn patch_batch_commits_all_fixtures_together() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();

        insert_fixtures_atomic(&pool, &[fixture("front", 1), fixture("back", 20)])
            .await.unwrap();

        assert_eq!(load_fixtures(&pool).await.unwrap().len(), 2);
    }
}
