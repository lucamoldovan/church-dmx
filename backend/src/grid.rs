use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use crate::{model::{ApiError, Fixture}, AppState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridPosition {
    pub fixture_id: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Debug, Deserialize)]
pub struct GridPositionBatch {
    pub positions: Vec<GridPosition>,
}

pub async fn initialize(pool: &SqlitePool) -> anyhow::Result<()> {
    // Kept as a small additive migration independent of the legacy show schema.
    sqlx::query("CREATE TABLE IF NOT EXISTS grid_schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)")
        .execute(pool).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS fixture_grid_positions (fixture_id TEXT PRIMARY KEY, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL, FOREIGN KEY(fixture_id) REFERENCES fixtures(id) ON DELETE CASCADE)")
        .execute(pool).await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_fixture_grid_xyz ON fixture_grid_positions(z,y,x)")
        .execute(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO grid_schema_migrations(version) VALUES (1)")
        .execute(pool).await?;
    Ok(())
}

pub async fn load_or_seed(pool: &SqlitePool, fixtures: &[Fixture]) -> Result<Vec<GridPosition>, ApiError> {
    let mut ordered = fixtures.to_vec();
    ordered.sort_by(|a, b| a.universe.cmp(&b.universe).then(a.address.cmp(&b.address)).then(a.id.cmp(&b.id)));
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    sqlx::query("DELETE FROM fixture_grid_positions WHERE fixture_id NOT IN (SELECT id FROM fixtures)")
        .execute(&mut *tx).await.map_err(ApiError::internal)?;
    let existing = sqlx::query("SELECT fixture_id,x,y,z FROM fixture_grid_positions")
        .fetch_all(&mut *tx).await.map_err(ApiError::internal)?;
    let mut known = std::collections::HashSet::new();
    let mut occupied = std::collections::HashSet::new();
    for row in existing {
        let id: String = row.try_get("fixture_id").map_err(ApiError::internal)?;
        let x: i32 = row.try_get("x").map_err(ApiError::internal)?;
        let y: i32 = row.try_get("y").map_err(ApiError::internal)?;
        let z: i32 = row.try_get("z").map_err(ApiError::internal)?;
        known.insert(id);
        occupied.insert((x, y, z));
    }
    let mut next_index = 0i32;
    for fixture in &ordered {
        if known.contains(&fixture.id) { continue; }
        let (x, y) = loop {
            let x = next_index % 8;
            let y = next_index / 8;
            next_index += 1;
            if !occupied.contains(&(x, y, 0)) { break (x, y); }
        };
        sqlx::query("INSERT OR IGNORE INTO fixture_grid_positions(fixture_id,x,y,z) VALUES(?,?,?,0)")
            .bind(&fixture.id).bind(x).bind(y)
            .execute(&mut *tx).await.map_err(ApiError::internal)?;
        occupied.insert((x, y, 0));
    }
    let rows = sqlx::query("SELECT p.fixture_id,p.x,p.y,p.z FROM fixture_grid_positions p INNER JOIN fixtures f ON f.id=p.fixture_id ORDER BY p.z,p.y,p.x")
        .fetch_all(&mut *tx).await.map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    rows.into_iter().map(|row| Ok(GridPosition {
        fixture_id: row.try_get("fixture_id").map_err(ApiError::internal)?,
        x: row.try_get("x").map_err(ApiError::internal)?,
        y: row.try_get("y").map_err(ApiError::internal)?,
        z: row.try_get("z").map_err(ApiError::internal)?,
    })).collect()
}

pub async fn save(pool: &SqlitePool, fixtures: &[Fixture], positions: Vec<GridPosition>) -> Result<Vec<GridPosition>, ApiError> {
    if positions.len() > 512 { return Err(ApiError::bad_request("A grid layout cannot contain more than 512 fixtures")); }
    let known = fixtures.iter().map(|fixture| fixture.id.as_str()).collect::<std::collections::HashSet<_>>();
    let mut ids = std::collections::HashSet::new();
    for position in &positions {
        if !known.contains(position.fixture_id.as_str()) || !ids.insert(position.fixture_id.as_str()) {
            return Err(ApiError::bad_request("Grid layout contains an unknown or duplicate fixture"));
        }
        if !(-32..=32).contains(&position.x) || !(-32..=32).contains(&position.y) || !(-32..=32).contains(&position.z) {
            return Err(ApiError::bad_request("Grid coordinates must be between -32 and 32"));
        }
    }

    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let rows = sqlx::query("SELECT fixture_id,x,y,z FROM fixture_grid_positions")
        .fetch_all(&mut *tx).await.map_err(ApiError::internal)?;
    let mut candidate = std::collections::HashMap::<String, (i32, i32, i32)>::new();
    for row in rows {
        let id: String = row.try_get("fixture_id").map_err(ApiError::internal)?;
        if known.contains(id.as_str()) {
            candidate.insert(id, (
                row.try_get("x").map_err(ApiError::internal)?,
                row.try_get("y").map_err(ApiError::internal)?,
                row.try_get("z").map_err(ApiError::internal)?,
            ));
        }
    }
    for position in &positions {
        candidate.insert(position.fixture_id.clone(), (position.x, position.y, position.z));
    }
    let mut cells = std::collections::HashSet::new();
    for (x, y, z) in candidate.values() {
        if !cells.insert((*x, *y, *z)) {
            return Err(ApiError::bad_request("Two fixtures cannot occupy the same grid cell"));
        }
    }
    for (fixture_id, (x, y, z)) in &candidate {
        sqlx::query("INSERT INTO fixture_grid_positions(fixture_id,x,y,z) VALUES(?,?,?,?) ON CONFLICT(fixture_id) DO UPDATE SET x=excluded.x,y=excluded.y,z=excluded.z")
            .bind(fixture_id).bind(x).bind(y).bind(z)
            .execute(&mut *tx).await.map_err(ApiError::internal)?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    load_or_seed(pool, fixtures).await
}

pub async fn get_grid(State(state): State<AppState>) -> Result<Json<Vec<GridPosition>>, ApiError> {
    let fixtures = state.engine.read().await.fixtures.values().cloned().collect::<Vec<_>>();
    Ok(Json(load_or_seed(&state.pool, &fixtures).await?))
}

pub async fn put_grid(State(state): State<AppState>, Json(input): Json<GridPositionBatch>) -> Result<Json<Vec<GridPosition>>, ApiError> {
    let fixtures = state.engine.read().await.fixtures.values().cloned().collect::<Vec<_>>();
    Ok(Json(save(&state.pool, &fixtures, input.positions).await?))
}
