use crate::model::{CueRecord, CueSequence, CueSequenceSummary, CueSummary, Fixture, FixtureGroup, SceneRecord, SceneSummary, ShowFile, ShowSequenceFile};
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
    if version < 4 {
        let mut tx = pool.begin().await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS cue_sequences (id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)").execute(&mut *tx).await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS cues (id TEXT PRIMARY KEY, sequence_id TEXT NOT NULL, cue_number INTEGER NOT NULL, name TEXT NOT NULL, fade_seconds REAL NOT NULL, created_at TEXT NOT NULL, values_json TEXT NOT NULL, UNIQUE(sequence_id,cue_number))").execute(&mut *tx).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS idx_cues_sequence_number ON cues(sequence_id,cue_number)").execute(&mut *tx).await?;
        sqlx::query("INSERT OR IGNORE INTO schema_migrations(version) VALUES (4)").execute(&mut *tx).await?;
        sqlx::query("PRAGMA user_version = 4").execute(&mut *tx).await?;
        tx.commit().await?;
        version = 4;
    }
    if version < 5 {
        let mut tx = pool.begin().await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS presets (id TEXT PRIMARY KEY, name TEXT NOT NULL COLLATE NOCASE UNIQUE, family TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, values_json TEXT NOT NULL)").execute(&mut *tx).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS idx_presets_family_name ON presets(family,name)").execute(&mut *tx).await?;
        sqlx::query("INSERT OR IGNORE INTO schema_migrations(version) VALUES (5)").execute(&mut *tx).await?;
        sqlx::query("PRAGMA user_version = 5").execute(&mut *tx).await?;
        tx.commit().await?;
        version = 5;
    }
    if version < 6 {
        let mut tx = pool.begin().await?;
        sqlx::query("ALTER TABLE cues ADD COLUMN delay_seconds REAL NOT NULL DEFAULT 0").execute(&mut *tx).await?;
        sqlx::query("INSERT OR IGNORE INTO schema_migrations(version) VALUES (6)").execute(&mut *tx).await?;
        sqlx::query("PRAGMA user_version = 6").execute(&mut *tx).await?;
        tx.commit().await?;
        version = 6;
    }
    if version > 6 {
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

pub async fn update_fixture(pool: &SqlitePool, fixture: &Fixture, previous: &Fixture) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE fixtures SET name=?, universe=?, address=?, channels_json=? WHERE id=?")
        .bind(&fixture.name).bind(fixture.universe as i64).bind(fixture.address as i64)
        .bind(serde_json::to_string(&fixture.channels)?).bind(&fixture.id).execute(&mut *tx).await?;

    // Scene values are absolute channel arrays; cue values are sparse arrays.
    // Re-map both by semantic attribute so channel reordering/profile edits do
    // not silently move a red value onto a dimmer or break cue tracking.
    let scene_rows = sqlx::query("SELECT id,values_json FROM scenes").fetch_all(&mut *tx).await?;
    for row in scene_rows {
        let scene_id: String = row.try_get("id")?;
        let raw: String = row.try_get("values_json")?;
        let mut values: std::collections::HashMap<String, Vec<u8>> =
            serde_json::from_str(&raw).context("invalid scene values JSON")?;
        if let Some(previous_values) = values.get(&fixture.id).cloned() {
            let remapped = fixture.channels.iter().map(|channel| {
                previous.channels.iter().position(|old| old.attribute == channel.attribute && old.name == channel.name)
                    .or_else(|| previous.channels.iter().position(|old| old.attribute == channel.attribute))
                    .and_then(|index| previous_values.get(index)).copied().unwrap_or(0)
            }).collect();
            values.insert(fixture.id.clone(), remapped);
            sqlx::query("UPDATE scenes SET values_json=? WHERE id=?")
                .bind(serde_json::to_string(&values)?).bind(scene_id).execute(&mut *tx).await?;
        }
    }

    let cue_rows = sqlx::query("SELECT id,values_json FROM cues").fetch_all(&mut *tx).await?;
    for row in cue_rows {
        let cue_id: String = row.try_get("id")?;
        let raw: String = row.try_get("values_json")?;
        let mut values: std::collections::HashMap<String, Vec<Option<u8>>> =
            serde_json::from_str(&raw).context("invalid cue values JSON")?;
        if let Some(previous_values) = values.get(&fixture.id).cloned() {
            let remapped = fixture.channels.iter().map(|channel| {
                previous.channels.iter().position(|old| old.attribute == channel.attribute && old.name == channel.name)
                    .or_else(|| previous.channels.iter().position(|old| old.attribute == channel.attribute))
                    .and_then(|index| previous_values.get(index)).copied().unwrap_or(None)
            }).collect();
            values.insert(fixture.id.clone(), remapped);
            sqlx::query("UPDATE cues SET values_json=? WHERE id=?")
                .bind(serde_json::to_string(&values)?).bind(cue_id).execute(&mut *tx).await?;
        }
    }
    let preset_rows = sqlx::query("SELECT id,values_json FROM presets").fetch_all(&mut *tx).await?;
    for row in preset_rows {
        let preset_id: String = row.try_get("id")?;
        let raw: String = row.try_get("values_json")?;
        let mut values: std::collections::HashMap<String, std::collections::HashMap<String, u8>> =
            serde_json::from_str(&raw).context("invalid preset values JSON")?;
        if values.contains_key(&fixture.id) {
            let remove_fixture = {
                let attributes = values.get_mut(&fixture.id).expect("preset fixture key exists");
                attributes.retain(|attribute, _| fixture.channels.iter().any(|channel| channel.attribute == *attribute));
                attributes.is_empty()
            };
            if remove_fixture { values.remove(&fixture.id); }
            if values.is_empty() {
                sqlx::query("DELETE FROM presets WHERE id=?").bind(preset_id).execute(&mut *tx).await?;
            } else {
                sqlx::query("UPDATE presets SET values_json=?,updated_at=? WHERE id=?")
                    .bind(serde_json::to_string(&values)?)
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(preset_id).execute(&mut *tx).await?;
            }
        }
    }
    tx.commit().await?;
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
    // Remove references from every persisted show object in the same
    // transaction. Otherwise a later show export would contain dangling IDs
    // and fail its own import validation.
    let scene_rows = sqlx::query("SELECT id,values_json FROM scenes").fetch_all(&mut *tx).await?;
    for row in scene_rows {
        let scene_id: String = row.try_get("id")?;
        let raw: String = row.try_get("values_json")?;
        let mut values: serde_json::Value = serde_json::from_str(&raw).context("invalid scene values JSON")?;
        if values.as_object_mut().is_some_and(|object| object.remove(id).is_some()) {
            sqlx::query("UPDATE scenes SET values_json=? WHERE id=?")
                .bind(serde_json::to_string(&values)?).bind(scene_id).execute(&mut *tx).await?;
        }
    }
    let cue_rows = sqlx::query("SELECT id,values_json FROM cues").fetch_all(&mut *tx).await?;
    for row in cue_rows {
        let cue_id: String = row.try_get("id")?;
        let raw: String = row.try_get("values_json")?;
        let mut values: serde_json::Value = serde_json::from_str(&raw).context("invalid cue values JSON")?;
        if values.as_object_mut().is_some_and(|object| object.remove(id).is_some()) {
            sqlx::query("UPDATE cues SET values_json=? WHERE id=?")
                .bind(serde_json::to_string(&values)?).bind(cue_id).execute(&mut *tx).await?;
        }
    }
    let grid_table_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='fixture_grid_positions'")
        .fetch_one(&mut *tx).await?;
    if grid_table_exists > 0 {
        sqlx::query("DELETE FROM fixture_grid_positions WHERE fixture_id=?").bind(id).execute(&mut *tx).await?;
    }
    let preset_rows = sqlx::query("SELECT id,values_json FROM presets").fetch_all(&mut *tx).await?;
    for row in preset_rows {
        let preset_id: String = row.try_get("id")?;
        let raw: String = row.try_get("values_json")?;
        let mut values: std::collections::HashMap<String, std::collections::HashMap<String, u8>> =
            serde_json::from_str(&raw).context("invalid preset values JSON")?;
        if values.remove(id).is_some() {
            if values.is_empty() {
                sqlx::query("DELETE FROM presets WHERE id=?").bind(preset_id).execute(&mut *tx).await?;
            } else {
                sqlx::query("UPDATE presets SET values_json=?,updated_at=? WHERE id=?")
                    .bind(serde_json::to_string(&values)?)
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(preset_id).execute(&mut *tx).await?;
            }
        }
    }
    let grid_table: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='fixture_grid_positions'")
        .fetch_one(&mut *tx).await?;
    if grid_table > 0 {
        sqlx::query("DELETE FROM fixture_grid_positions WHERE fixture_id=?")
            .bind(id).execute(&mut *tx).await?;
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

pub async fn list_sequences(pool: &SqlitePool) -> anyhow::Result<Vec<CueSequenceSummary>> {
    let rows = sqlx::query("SELECT s.id,s.name,s.created_at,s.updated_at,COUNT(c.id) AS cue_count FROM cue_sequences s LEFT JOIN cues c ON c.sequence_id=s.id GROUP BY s.id ORDER BY s.name")
        .fetch_all(pool).await?;
    rows.into_iter().map(|row| Ok(CueSequenceSummary {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        cue_count: row.try_get::<i64, _>("cue_count")? as usize,
    })).collect()
}

pub async fn insert_sequence(pool: &SqlitePool, sequence: &CueSequence) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO cue_sequences (id,name,created_at,updated_at) VALUES (?,?,?,?)")
        .bind(&sequence.id).bind(&sequence.name).bind(&sequence.created_at).bind(&sequence.updated_at)
        .execute(pool).await?;
    Ok(())
}

pub async fn load_sequence(pool: &SqlitePool, id: &str) -> anyhow::Result<Option<CueSequence>> {
    let row = sqlx::query("SELECT id,name,created_at,updated_at FROM cue_sequences WHERE id=?")
        .bind(id).fetch_optional(pool).await?;
    row.map(|row| Ok(CueSequence {
        id: row.try_get("id")?, name: row.try_get("name")?,
        created_at: row.try_get("created_at")?, updated_at: row.try_get("updated_at")?,
    })).transpose()
}

pub async fn load_cues(pool: &SqlitePool, sequence_id: &str) -> anyhow::Result<Vec<CueRecord>> {
    let rows = sqlx::query("SELECT id,sequence_id,cue_number,name,fade_seconds,delay_seconds,created_at,values_json FROM cues WHERE sequence_id=? ORDER BY cue_number")
        .bind(sequence_id).fetch_all(pool).await?;
    rows.into_iter().map(|row| {
        let raw: String = row.try_get("values_json")?;
        Ok(CueRecord {
            id: row.try_get("id")?,
            sequence_id: row.try_get("sequence_id")?,
            cue_number: row.try_get::<i64, _>("cue_number")? as u32,
            name: row.try_get("name")?,
            fade_seconds: row.try_get("fade_seconds")?,
            delay_seconds: row.try_get("delay_seconds")?,
            created_at: row.try_get("created_at")?,
            values: serde_json::from_str(&raw).context("invalid tracked cue values JSON")?,
        })
    }).collect()
}

pub async fn insert_cue(pool: &SqlitePool, cue: &CueRecord) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO cues (id,sequence_id,cue_number,name,fade_seconds,delay_seconds,created_at,values_json) VALUES (?,?,?,?,?,?,?,?)")
        .bind(&cue.id).bind(&cue.sequence_id).bind(cue.cue_number as i64).bind(&cue.name)
        .bind(cue.fade_seconds).bind(cue.delay_seconds).bind(&cue.created_at).bind(serde_json::to_string(&cue.values)?)
        .execute(pool).await?;
    sqlx::query("UPDATE cue_sequences SET updated_at=? WHERE id=?")
        .bind(chrono::Utc::now().to_rfc3339()).bind(&cue.sequence_id).execute(pool).await?;
    Ok(())
}

pub async fn update_cue(
    pool: &SqlitePool,
    sequence_id: &str,
    cue_id: &str,
    name: &str,
    fade_seconds: f32,
    delay_seconds: f32,
) -> anyhow::Result<bool> {
    let mut tx = pool.begin().await?;
    let result = sqlx::query("UPDATE cues SET name=?,fade_seconds=?,delay_seconds=? WHERE id=? AND sequence_id=?")
        .bind(name).bind(fade_seconds).bind(delay_seconds).bind(cue_id).bind(sequence_id)
        .execute(&mut *tx).await?;
    if result.rows_affected() > 0 {
        sqlx::query("UPDATE cue_sequences SET updated_at=? WHERE id=?")
            .bind(chrono::Utc::now().to_rfc3339()).bind(sequence_id)
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete_cue(pool: &SqlitePool, sequence_id: &str, cue_id: &str) -> anyhow::Result<bool> {
    let mut tx = pool.begin().await?;
    let result = sqlx::query("DELETE FROM cues WHERE id=? AND sequence_id=?")
        .bind(cue_id).bind(sequence_id).execute(&mut *tx).await?;
    if result.rows_affected() > 0 {
        sqlx::query("UPDATE cue_sequences SET updated_at=? WHERE id=?")
            .bind(chrono::Utc::now().to_rfc3339()).bind(sequence_id)
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete_sequence(pool: &SqlitePool, id: &str) -> anyhow::Result<bool> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM cues WHERE sequence_id=?").bind(id).execute(&mut *tx).await?;
    let result = sqlx::query("DELETE FROM cue_sequences WHERE id=?").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

pub fn cue_summary(cue: &CueRecord) -> CueSummary {
    CueSummary {
        id: cue.id.clone(), sequence_id: cue.sequence_id.clone(),
        cue_number: cue.cue_number, name: cue.name.clone(),
        fade_seconds: cue.fade_seconds, delay_seconds: cue.delay_seconds, created_at: cue.created_at.clone(),
    }
}

pub async fn insert_scene(pool: &SqlitePool, scene: &SceneRecord) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO scenes (id,name,created_at,values_json) VALUES (?,?,?,?)")
        .bind(&scene.id).bind(&scene.name).bind(&scene.created_at)
        .bind(serde_json::to_string(&scene.values)?).execute(pool).await?;
    Ok(())
}

pub async fn load_scenes(pool: &SqlitePool) -> anyhow::Result<Vec<SceneRecord>> {
    let rows = sqlx::query("SELECT id,name,created_at,values_json FROM scenes ORDER BY created_at")
        .fetch_all(pool).await?;
    rows.into_iter().map(|row| {
        let raw: String = row.try_get("values_json")?;
        Ok(SceneRecord {
            id: row.try_get("id")?, name: row.try_get("name")?,
            created_at: row.try_get("created_at")?,
            values: serde_json::from_str(&raw).context("invalid scene values JSON")?,
        })
    }).collect()
}

pub async fn replace_show(pool: &SqlitePool, show: &ShowFile) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    // Grid rows reference fixture IDs and must be replaced in the same
    // transaction as the patch, so an import cannot leave a mixed layout.
    sqlx::query("DELETE FROM fixture_grid_positions").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM cues").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM cue_sequences").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM scenes").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM fixture_groups").execute(&mut *tx).await?;
    if show.presets.is_some() {
        sqlx::query("DELETE FROM presets").execute(&mut *tx).await?;
    }
    sqlx::query("DELETE FROM fixtures").execute(&mut *tx).await?;

    for fixture in &show.fixtures {
        sqlx::query("INSERT INTO fixtures (id,name,universe,address,channels_json) VALUES (?,?,?,?,?)")
            .bind(&fixture.id).bind(&fixture.name).bind(fixture.universe as i64)
            .bind(fixture.address as i64).bind(serde_json::to_string(&fixture.channels)?)
            .execute(&mut *tx).await?;
    }
    for position in &show.grid_positions {
        sqlx::query("INSERT INTO fixture_grid_positions (fixture_id,x,y,z) VALUES (?,?,?,?)")
            .bind(&position.fixture_id).bind(position.x).bind(position.y).bind(position.z)
            .execute(&mut *tx).await?;
    }
    for scene in &show.scenes {
        sqlx::query("INSERT INTO scenes (id,name,created_at,values_json) VALUES (?,?,?,?)")
            .bind(&scene.id).bind(&scene.name).bind(&scene.created_at)
            .bind(serde_json::to_string(&scene.values)?).execute(&mut *tx).await?;
    }
    for group in &show.groups {
        sqlx::query("INSERT INTO fixture_groups (id,name,fixture_ids_json,created_at,updated_at) VALUES (?,?,?,?,?)")
            .bind(&group.id).bind(&group.name).bind(serde_json::to_string(&group.fixture_ids)?)
            .bind(&group.created_at).bind(&group.updated_at).execute(&mut *tx).await?;
    }
    if let Some(presets) = &show.presets {
        for preset in presets {
            sqlx::query("INSERT INTO presets (id,name,family,created_at,updated_at,values_json) VALUES (?,?,?,?,?,?)")
                .bind(&preset.id).bind(&preset.name).bind(&preset.family)
                .bind(&preset.created_at).bind(&preset.updated_at)
                .bind(serde_json::to_string(&preset.values)?).execute(&mut *tx).await?;
        }
    }
    for sequence in &show.sequences {
        sqlx::query("INSERT INTO cue_sequences (id,name,created_at,updated_at) VALUES (?,?,?,?)")
            .bind(&sequence.sequence.id).bind(&sequence.sequence.name)
            .bind(&sequence.sequence.created_at).bind(&sequence.sequence.updated_at)
            .execute(&mut *tx).await?;
        for cue in &sequence.cues {
            sqlx::query("INSERT INTO cues (id,sequence_id,cue_number,name,fade_seconds,delay_seconds,created_at,values_json) VALUES (?,?,?,?,?,?,?,?)")
                .bind(&cue.id).bind(&cue.sequence_id).bind(cue.cue_number as i64)
                .bind(&cue.name).bind(cue.fade_seconds).bind(cue.delay_seconds).bind(&cue.created_at)
                .bind(serde_json::to_string(&cue.values)?).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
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

pub async fn update_scene(pool: &SqlitePool, scene: &SceneRecord) -> anyhow::Result<bool> {
    let result = sqlx::query("UPDATE scenes SET name=?,values_json=? WHERE id=?")
        .bind(&scene.name).bind(serde_json::to_string(&scene.values)?).bind(&scene.id)
        .execute(pool).await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete_scene(pool: &SqlitePool, id: &str) -> anyhow::Result<bool> {
    let result = sqlx::query("DELETE FROM scenes WHERE id=?").bind(id).execute(pool).await?;
    Ok(result.rows_affected() > 0)
}

pub async fn load_presets(pool: &SqlitePool) -> anyhow::Result<Vec<crate::model::PresetRecord>> {
    let rows = sqlx::query("SELECT id,name,family,created_at,updated_at,values_json FROM presets ORDER BY family,name")
        .fetch_all(pool).await?;
    rows.into_iter().map(|row| {
        let raw: String = row.try_get("values_json")?;
        Ok(crate::model::PresetRecord {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            family: row.try_get("family")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            values: serde_json::from_str(&raw).context("invalid preset values JSON")?,
        })
    }).collect()
}

pub async fn insert_preset(pool: &SqlitePool, preset: &crate::model::PresetRecord) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO presets (id,name,family,created_at,updated_at,values_json) VALUES (?,?,?,?,?,?)")
        .bind(&preset.id).bind(&preset.name).bind(&preset.family)
        .bind(&preset.created_at).bind(&preset.updated_at)
        .bind(serde_json::to_string(&preset.values)?).execute(pool).await?;
    Ok(())
}

pub async fn update_preset(pool: &SqlitePool, preset: &crate::model::PresetRecord) -> anyhow::Result<bool> {
    let result = sqlx::query("UPDATE presets SET name=?,family=?,updated_at=?,values_json=? WHERE id=?")
        .bind(&preset.name).bind(&preset.family).bind(&preset.updated_at)
        .bind(serde_json::to_string(&preset.values)?).bind(&preset.id).execute(pool).await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete_preset(pool: &SqlitePool, id: &str) -> anyhow::Result<bool> {
    let result = sqlx::query("DELETE FROM presets WHERE id=?").bind(id).execute(pool).await?;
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
        let preset_table: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='presets'"
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let cue_delay_column: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pragma_table_info('cues') WHERE name='delay_seconds'"
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(version, 6);
        assert_eq!(cue_delay_column, 1);
        assert_eq!(show_table, 1);
        assert_eq!(group_table, 1);
        assert_eq!(preset_table, 1);
        let delay_column: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pragma_table_info('cues') WHERE name='delay_seconds'")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(delay_column, 1);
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
        crate::grid::initialize(&pool).await.unwrap();
        sqlx::query("INSERT INTO fixture_grid_positions(fixture_id,x,y,z) VALUES('left',1,2,0)")
            .execute(&pool).await.unwrap();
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
        let now = "2026-12-09T10:00:00Z".to_string();
        insert_scene(&pool, &SceneRecord {
            id: "scene-left".into(), name: "Left".into(), created_at: now.clone(),
            values: std::collections::HashMap::from([("left".into(), vec![120])]),
        }).await.unwrap();
        insert_sequence(&pool, &CueSequence {
            id: "sequence-left".into(), name: "Left sequence".into(),
            created_at: now.clone(), updated_at: now.clone(),
        }).await.unwrap();
        insert_cue(&pool, &CueRecord {
            id: "cue-left".into(), sequence_id: "sequence-left".into(), cue_number: 1,
            name: "Left cue".into(), fade_seconds: 1.0, delay_seconds: 0.0, created_at: now.clone(),
            values: std::collections::HashMap::from([("left".into(), vec![Some(90)])]),
        }).await.unwrap();
        insert_preset(&pool, &crate::model::PresetRecord {
            id: "preset-left".into(), name: "Left palette".into(), family: "color".into(),
            created_at: now.clone(), updated_at: now,
            values: std::collections::HashMap::from([
                ("left".into(), std::collections::HashMap::from([("red".into(), 180)]))
            ]),
        }).await.unwrap();

        delete_fixture(&pool, "left").await.unwrap();
        let groups = load_groups(&pool).await.unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].fixture_ids, vec!["right"]);
        assert!(load_scenes(&pool).await.unwrap()[0].values.is_empty());
        assert!(load_cues(&pool, "sequence-left").await.unwrap()[0].values.is_empty());
        assert!(load_presets(&pool).await.unwrap().is_empty());
        let grid_rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fixture_grid_positions WHERE fixture_id='left'")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(grid_rows, 0);
    }

    #[tokio::test]
    async fn fixture_profile_edits_remap_scene_and_sparse_cue_channels_by_attribute() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        let now = "2026-12-09T10:00:00Z".to_string();
        let old = Fixture {
            id: "wash".into(), name: "Wash".into(), universe: 1, address: 1,
            channels: vec![
                crate::model::FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 0 },
                crate::model::FixtureChannel { name: "Red".into(), attribute: "red".into(), value: 0 },
            ],
        };
        insert_fixture(&pool, &old).await.unwrap();
        insert_scene(&pool, &SceneRecord {
            id: "scene-remap".into(), name: "Remap".into(), created_at: now.clone(),
            values: std::collections::HashMap::from([("wash".into(), vec![180, 45])]),
        }).await.unwrap();
        insert_sequence(&pool, &CueSequence {
            id: "sequence-remap".into(), name: "Remap".into(),
            created_at: now.clone(), updated_at: now.clone(),
        }).await.unwrap();
        insert_cue(&pool, &CueRecord {
            id: "cue-remap".into(), sequence_id: "sequence-remap".into(), cue_number: 1,
            name: "Remap".into(), fade_seconds: 1.0, delay_seconds: 0.0, created_at: now.clone(),
            values: std::collections::HashMap::from([("wash".into(), vec![Some(180), None])]),
        }).await.unwrap();
        insert_preset(&pool, &crate::model::PresetRecord {
            id: "palette-remap".into(), name: "Remap palette".into(), family: "all".into(),
            created_at: now.clone(), updated_at: now,
            values: std::collections::HashMap::from([
                ("wash".into(), std::collections::HashMap::from([("red".into(), 45), ("focus".into(), 90)]))
            ]),
        }).await.unwrap();

        let updated = Fixture {
            id: "wash".into(), name: "Wash".into(), universe: 1, address: 1,
            channels: vec![
                crate::model::FixtureChannel { name: "Red".into(), attribute: "red".into(), value: 0 },
                crate::model::FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 0 },
                crate::model::FixtureChannel { name: "Blue".into(), attribute: "blue".into(), value: 0 },
            ],
        };
        update_fixture(&pool, &updated, &old).await.unwrap();
        let scene = load_scenes(&pool).await.unwrap();
        assert_eq!(scene[0].values["wash"], vec![45, 180, 0]);
        let cues = load_cues(&pool, "sequence-remap").await.unwrap();
        assert_eq!(cues[0].values["wash"], vec![None, Some(180), None]);
        let presets = load_presets(&pool).await.unwrap();
        assert_eq!(presets[0].values["wash"], std::collections::HashMap::from([("red".into(), 45)]));
    }

    #[tokio::test]
    async fn show_replacement_is_transactional_and_restores_all_show_data() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        crate::grid::initialize(&pool).await.unwrap();
        insert_fixture(&pool, &fixture("old", 1)).await.unwrap();
        let now = "2026-12-09T20:00:00Z".to_string();
        let show = ShowFile {
            format: "kavora-show".into(), version: 1, exported_at: now.clone(),
            fixtures: vec![fixture("new", 20)],
            grid_positions: vec![crate::grid::GridPosition { fixture_id: "new".into(), x: 2, y: 3, z: 0 }],
            scenes: vec![SceneRecord {
                id: "scene".into(), name: "Welcome".into(), created_at: now.clone(),
                values: std::collections::HashMap::from([("new".into(), vec![90])]),
            }],
            groups: vec![FixtureGroup {
                id: "group".into(), name: "Front".into(), fixture_ids: vec!["new".into()],
                created_at: now.clone(), updated_at: now.clone(),
            }],
            sequences: vec![ShowSequenceFile {
                sequence: CueSequence {
                    id: "sequence".into(), name: "Service".into(),
                    created_at: now.clone(), updated_at: now.clone(),
                },
                cues: vec![CueRecord {
                    id: "cue".into(), sequence_id: "sequence".into(), cue_number: 1,
                    name: "Open".into(), fade_seconds: 1.5, delay_seconds: 0.0, created_at: now.clone(),
                    values: std::collections::HashMap::from([("new".into(), vec![Some(90)])]),
                }],
            }],
            presets: None,
        };
        let existing_preset = crate::model::PresetRecord {
            id: "warm-palette".into(), name: "Warm Palette".into(), family: "color".into(),
            created_at: now.clone(), updated_at: now.clone(),
            values: std::collections::HashMap::from([
                ("old".into(), std::collections::HashMap::from([("red".into(), 210), ("blue".into(), 30)]))
            ]),
        };
        insert_preset(&pool, &existing_preset).await.unwrap();

        replace_show(&pool, &show).await.unwrap();
        let fixtures = load_fixtures(&pool).await.unwrap();
        let scenes = load_scenes(&pool).await.unwrap();
        let groups = load_groups(&pool).await.unwrap();
        let sequences = list_sequences(&pool).await.unwrap();
        assert_eq!(fixtures.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["new"]);
        assert_eq!(scenes[0].name, "Welcome");
        assert_eq!(groups[0].name, "Front");
        assert_eq!(sequences[0].cue_count, 1);
        // Importing an older v1 show with no preset field must preserve the
        // separately stored pool instead of silently deleting user palettes.
        let presets = load_presets(&pool).await.unwrap();
        assert_eq!(presets.len(), 1);
        assert_eq!(presets[0].name, "Warm Palette");
        let grid = crate::grid::load_or_seed(&pool, &fixtures).await
            .unwrap_or_else(|error| panic!("could not read imported grid: {}", error.message));
        assert_eq!(grid.iter().find(|position| position.fixture_id == "new").map(|position| (position.x, position.y, position.z)), Some((2, 3, 0)));

        // A duplicate grid primary key forces a late insert failure. The
        // earlier fixture/show deletes and inserts must all roll back.
        let mut invalid = show.clone();
        invalid.fixtures = vec![fixture("replacement", 40)];
        invalid.grid_positions = vec![
            crate::grid::GridPosition { fixture_id: "replacement".into(), x: 4, y: 4, z: 0 },
            crate::grid::GridPosition { fixture_id: "replacement".into(), x: 5, y: 5, z: 0 },
        ];
        assert!(replace_show(&pool, &invalid).await.is_err());
        let after_failed_import = load_fixtures(&pool).await.unwrap();
        assert_eq!(after_failed_import.iter().map(|fixture| fixture.id.as_str()).collect::<Vec<_>>(), vec!["new"]);

        delete_fixture(&pool, "new").await.unwrap();
        assert!(load_fixtures(&pool).await.unwrap().is_empty());
        assert!(load_groups(&pool).await.unwrap().is_empty());
        assert!(load_scenes(&pool).await.unwrap()[0].values.is_empty());
        assert!(load_cues(&pool, "sequence").await.unwrap()[0].values.is_empty());
        let remaining_grid: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fixture_grid_positions")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(remaining_grid, 0);
    }

    #[tokio::test]
    async fn cue_sheet_update_and_delete_are_scoped_to_the_parent_sequence() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        let now = "2026-12-09T20:00:00Z".to_string();
        let sequence = CueSequence {
            id: "sequence-a".into(), name: "Service".into(),
            created_at: now.clone(), updated_at: now.clone(),
        };
        insert_sequence(&pool, &sequence).await.unwrap();
        let cue = CueRecord {
            id: "cue-a".into(), sequence_id: sequence.id.clone(), cue_number: 1,
            name: "Open".into(), fade_seconds: 2.0, delay_seconds: 0.0, created_at: now,
            values: std::collections::HashMap::new(),
        };
        insert_cue(&pool, &cue).await.unwrap();

        assert!(!update_cue(&pool, "wrong-sequence", "cue-a", "Wrong", 1.0, 0.0).await.unwrap());
        assert!(update_cue(&pool, "sequence-a", "cue-a", "Warm wash", 3.5, 0.75).await.unwrap());
        let updated = load_cues(&pool, "sequence-a").await.unwrap();
        assert_eq!(updated[0].name, "Warm wash");
        assert_eq!(updated[0].fade_seconds, 3.5);
        assert_eq!(updated[0].delay_seconds, 0.75);

        assert!(!delete_cue(&pool, "wrong-sequence", "cue-a").await.unwrap());
        assert!(delete_cue(&pool, "sequence-a", "cue-a").await.unwrap());
        assert!(load_cues(&pool, "sequence-a").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn cue_sequences_persist_sparse_tracked_cues_and_delete_atomically() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        let now = "2026-12-09T20:00:00Z".to_string();
        let sequence = CueSequence {
            id: "sunday".into(), name: "Sunday Service".into(),
            created_at: now.clone(), updated_at: now.clone(),
        };
        insert_sequence(&pool, &sequence).await.unwrap();
        let first = CueRecord {
            id: "cue-1".into(), sequence_id: "sunday".into(), cue_number: 1,
            name: "Welcome".into(), fade_seconds: 2.0, delay_seconds: 0.0, created_at: now.clone(),
            values: std::collections::HashMap::from([("front".into(), vec![Some(255), Some(0)])]),
        };
        let second = CueRecord {
            id: "cue-2".into(), sequence_id: "sunday".into(), cue_number: 2,
            name: "Worship".into(), fade_seconds: 3.0, delay_seconds: 0.5, created_at: now,
            values: std::collections::HashMap::from([("front".into(), vec![None, Some(180)])]),
        };
        insert_cue(&pool, &first).await.unwrap();
        insert_cue(&pool, &second).await.unwrap();
        let cues = load_cues(&pool, "sunday").await.unwrap();
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[1].values["front"], vec![None, Some(180)]);
        assert_eq!(cues[1].delay_seconds, 0.5);
        let summaries = list_sequences(&pool).await.unwrap();
        assert_eq!(summaries[0].cue_count, 2);
        assert!(delete_sequence(&pool, "sunday").await.unwrap());
        assert!(load_sequence(&pool, "sunday").await.unwrap().is_none());
        assert!(load_cues(&pool, "sunday").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn scene_editor_updates_name_and_live_values_without_changing_scene_identity() {
        let pool = test_pool().await;
        initialize(&pool).await.unwrap();
        let original = SceneRecord {
            id: "scene-edit".into(),
            name: "Old look".into(),
            created_at: "2026-12-15T07:00:00Z".into(),
            values: std::collections::HashMap::from([
                ("front".into(), vec![10, 20]),
                ("side".into(), vec![30, 40]),
            ]),
        };
        insert_scene(&pool, &original).await.unwrap();

        let updated = SceneRecord {
            id: original.id.clone(),
            name: "Sunday welcome".into(),
            created_at: original.created_at.clone(),
            values: std::collections::HashMap::from([
                ("front".into(), vec![180, 90]),
                ("side".into(), vec![30, 40]),
            ]),
        };
        assert!(update_scene(&pool, &updated).await.unwrap());
        assert!(!update_scene(&pool, &SceneRecord {
            id: "missing-scene".into(),
            ..updated.clone()
        }).await.unwrap());

        let loaded = load_scene(&pool, "scene-edit").await.unwrap().unwrap();
        assert_eq!(loaded.id, "scene-edit");
        assert_eq!(loaded.name, "Sunday welcome");
        assert_eq!(loaded.created_at, original.created_at);
        assert_eq!(loaded.values["front"], vec![180, 90]);
        assert_eq!(loaded.values["side"], vec![30, 40]);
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
