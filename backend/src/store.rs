use crate::model::{Fixture, SceneRecord, SceneSummary};
use anyhow::Context;
use sqlx::{sqlite::{SqliteConnectOptions, SqlitePoolOptions}, Row, SqlitePool};
use std::str::FromStr;

pub async fn connect(url: &str) -> anyhow::Result<SqlitePool> {
    let options = SqliteConnectOptions::from_str(url)?.create_if_missing(true);
    Ok(SqlitePoolOptions::new().max_connections(5).connect_with(options).await?)
}

pub async fn initialize(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query("PRAGMA journal_mode = WAL").execute(pool).await?;
    sqlx::query("PRAGMA foreign_keys = ON").execute(pool).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS fixtures (id TEXT PRIMARY KEY, name TEXT NOT NULL, universe INTEGER NOT NULL, address INTEGER NOT NULL, channels_json TEXT NOT NULL)").execute(pool).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS scenes (id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at TEXT NOT NULL, values_json TEXT NOT NULL)").execute(pool).await?;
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
    sqlx::query("DELETE FROM fixtures WHERE id=?").bind(id).execute(pool).await?;
    Ok(())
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
