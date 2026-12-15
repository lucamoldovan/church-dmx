mod model;
mod store;
mod grid;
mod engine;
pub mod busking;
pub mod effects;
pub mod output;

use axum::{
    extract::{Path, State, ws::{Message, WebSocket, WebSocketUpgrade}},
    http::StatusCode,
    response::Response,
    extract::DefaultBodyLimit,
    routing::{delete, get, post, put},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use model::*;
use busking::{default_behavior, AttributeKey, BlendMode, Contribution, LayerSource, LayerStore};
use effects::{EffectParameters, EffectSummary, StartEffectInput};
use output::{DmxOutput, SimulatorOutput};
use sqlx::SqlitePool;
use std::{collections::{HashMap, HashSet}, net::SocketAddr, sync::Arc, time::Duration};
use tokio::sync::{broadcast, Mutex, RwLock};
use tower_http::trace::TraceLayer;
use tracing::{error, info};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
    engine: Arc<RwLock<EngineState>>,
    events: broadcast::Sender<String>,
    /// Serializes cue-sheet mutations with sequence transport so an operator
    /// cannot edit a cue between transport loading and playback activation.
    sequence_ops: Arc<Mutex<()>>,
}

#[derive(Clone)]
struct RunningEffect {
    summary: EffectSummary,
    fixture_ids: Vec<String>,
    attribute: String,
    parameters: EffectParameters,
    started_at: tokio::time::Instant,
    activation_order: u64,
}

#[derive(Clone, Default)]
struct EngineState {
    fixtures: HashMap<String, Fixture>,
    /// Live values are owned by layers, never written into fixture definitions.
    layers: LayerStore,
    activation_order: u64,
    effects: HashMap<String, RunningEffect>,
    sequence_positions: HashMap<String, usize>,
    sequence_targets: HashMap<String, HashMap<String, Vec<u8>>>,
    sequence_fade_seconds: HashMap<String, f32>,
    sequence_paused: HashSet<String>,
    output: SimulatorOutput,
    blackout: bool,
    master: f32,
    fade_generation: u64,
    owner_fade_generations: HashMap<String, u64>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "kavora_engine=info,tower_http=info".into()))
        .init();

    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        let current_size = std::fs::metadata("data/kavora.sqlite").ok().map(|metadata| metadata.len());
        let legacy_size = std::fs::metadata("data/church-dmx.sqlite").ok().map(|metadata| metadata.len());
        default_database_url(current_size, legacy_size).to_owned()
    });
    std::fs::create_dir_all("data")?;
    let pool = store::connect(&database_url).await?;
    store::initialize(&pool).await?;
    grid::initialize(&pool).await?;

    let fixtures = store::load_fixtures(&pool).await?;
    let mut engine = EngineState {
        fixtures: fixtures.into_iter().map(|f| (f.id.clone(), f)).collect(),
        layers: LayerStore::default(),
        activation_order: 0,
        effects: HashMap::new(),
        sequence_positions: HashMap::new(),
        sequence_targets: HashMap::new(),
        sequence_fade_seconds: HashMap::new(),
        sequence_paused: HashSet::new(),
        output: SimulatorOutput::default(),
        blackout: false,
        master: 1.0,
        fade_generation: 0,
        owner_fade_generations: HashMap::new(),
    };
    let initial_fixtures = engine.fixtures.values().cloned().collect::<Vec<_>>();
    for fixture in &initial_fixtures { seed_fixture_layers(&mut engine, fixture); }
    let (events, _) = broadcast::channel(128);
    let state = AppState { pool, engine: Arc::new(RwLock::new(engine)), events, sequence_ops: Arc::new(Mutex::new(())) };
    tokio::spawn(engine_frame_loop(state.engine.clone(), state.events.clone()));

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/show/export", get(export_show))
        .route("/api/show/import", post(import_show))
        .route("/api/snapshot", get(dashboard_snapshot))
        .route("/api/fixtures", get(list_fixtures).post(create_fixture))
        .route("/api/grid", get(grid::get_grid).put(grid::put_grid))
        .route("/api/fixtures/import", post(import_fixtures))
        .route("/api/groups", get(list_groups).post(create_group))
        .route("/api/groups/{id}", put(update_group).delete(delete_group))
        .route("/api/fixtures/{id}", put(update_fixture).delete(delete_fixture))
        .route("/api/fixtures/{id}/channels/{index}", put(set_channel))
        .route("/api/programmer/clear", post(clear_programmer))
        .route("/api/presets", get(list_presets).post(create_preset))
        .route("/api/presets/{id}", put(update_preset).delete(delete_preset))
        .route("/api/presets/{id}/apply", post(apply_preset))
        .route("/api/effects", get(list_effects).post(start_effect))
        .route("/api/effects/{id}", delete(stop_effect))
        .route("/api/universes", get(list_universes))
        .route("/api/sequences", get(list_sequences).post(create_sequence))
        .route("/api/sequences/{id}", get(get_sequence).delete(delete_sequence))
        .route("/api/sequences/{id}/cues", post(record_cue))
        .route("/api/sequences/{id}/cues/{cue_id}", put(update_cue).delete(delete_cue))
        .route("/api/sequences/{id}/transport", post(sequence_transport))
        .route("/api/sequences/{id}/level", put(set_sequence_level))
        .route("/api/sequences/{id}/flash", post(set_sequence_flash))
        .route("/api/scenes", get(list_scenes).post(record_scene))
        .route("/api/scenes/{id}", put(update_scene).delete(delete_scene))
        .route("/api/scenes/{id}/recall", post(recall_scene))
        .route("/api/master", put(set_master))
        .route("/api/blackout", put(set_blackout))
        .route("/ws", get(websocket))
        .with_state(state)
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(TraceLayer::new_for_http());

    // Loopback-only by default. LAN exposure must be an explicit, authenticated deployment decision.
    let address: SocketAddr = std::env::var("BIND_ADDRESS")
        .unwrap_or_else(|_| "127.0.0.1:8787".into()).parse()?;
    let listener = tokio::net::TcpListener::bind(address).await?;
    info!("KAVORA engine listening on http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn publish(state: &AppState, event: &str) {
    let _ = state.events.send(event.to_owned());
}

fn seed_fixture_layers(engine: &mut EngineState, fixture: &Fixture) {
    let has_intensity = fixture.channels.iter().any(|channel| matches!(channel.attribute.as_str(), "dimmer" | "intensity"));
    engine.layers.set_fixture_intensity_capability(fixture.id.clone(), has_intensity);
    for channel in &fixture.channels {
        engine.activation_order = engine.activation_order.wrapping_add(1);
        let key = AttributeKey::new(fixture.id.clone(), channel.attribute.clone());
        let contribution = Contribution {
            source: LayerSource::Playback,
            priority: 10,
            activation_order: engine.activation_order,
            blend: BlendMode::Replace,
            value: channel.value as i16,
        };
        let _ = engine.layers.upsert(key, format!("base:{}", fixture.id), contribution);
    }
}

fn resolved_fixture(engine: &EngineState, fixture: &Fixture) -> Fixture {
    let mut resolved = fixture.clone();
    for channel in &mut resolved.channels {
        let key = AttributeKey::new(fixture.id.clone(), channel.attribute.clone());
        channel.value = engine.layers
            .resolve(&key, default_behavior(&channel.attribute))
            .unwrap_or(channel.value);
    }
    resolved
}

fn resolved_fixtures(engine: &EngineState) -> HashMap<String, Fixture> {
    engine.fixtures.iter()
        .map(|(id, fixture)| (id.clone(), resolved_fixture(engine, fixture)))
        .collect()
}


async fn dashboard_snapshot(State(state): State<AppState>) -> Result<Json<DashboardSnapshot>, ApiError> {
    let (status, fixtures, universes, effects) = {
        let engine = state.engine.read().await;
        let universes = engine.fixtures.values().map(|fixture| fixture.universe)
            .collect::<std::collections::HashSet<_>>();
        let status = EngineStatus {
            status: "ok".into(),
            transport: engine.output.transport_name().into(),
            output_state: "simulator_running".into(),
            frame_count: engine.output.frame_count(),
            blackout: engine.blackout,
            master: engine.master,
            fixture_count: engine.fixtures.len(),
            universe_count: universes.len(),
        };
        let mut fixtures = engine.fixtures.values()
            .map(|fixture| resolved_fixture(&engine, fixture)).collect::<Vec<_>>();
        fixtures.sort_by(|a, b| a.universe.cmp(&b.universe).then(a.address.cmp(&b.address)));
        let mut effects = engine.effects.values()
            .map(|effect| effect.summary.clone()).collect::<Vec<_>>();
        effects.sort_by(|a, b| a.id.cmp(&b.id));
        (status, fixtures, engine.output.latest_frames().to_vec(), effects)
    };
    let (scenes, groups, sequences) = tokio::try_join!(
        store::load_scene_summaries(&state.pool),
        store::load_groups(&state.pool),
        store::list_sequences(&state.pool)
    ).map_err(ApiError::internal)?;
    Ok(Json(DashboardSnapshot { status, fixtures, scenes, universes, effects, groups, sequences }))
}

async fn health(State(state): State<AppState>) -> Json<EngineStatus> {
    let engine = state.engine.read().await;
    let universes = engine.fixtures.values().map(|f| f.universe).collect::<std::collections::HashSet<_>>();
    Json(EngineStatus {
        status: "ok".into(),
        transport: engine.output.transport_name().into(),
        output_state: "simulator_running".into(),
        frame_count: engine.output.frame_count(),
        blackout: engine.blackout,
        master: engine.master,
        fixture_count: engine.fixtures.len(),
        universe_count: universes.len(),
    })
}

async fn list_fixtures(State(state): State<AppState>) -> Json<Vec<Fixture>> {
    let engine = state.engine.read().await;
    let mut fixtures = engine.fixtures.values().map(|fixture| resolved_fixture(&engine, fixture)).collect::<Vec<_>>();
    fixtures.sort_by(|a, b| a.universe.cmp(&b.universe).then(a.address.cmp(&b.address)));
    Json(fixtures)
}

fn validate_show_file(show: &ShowFile) -> Result<(), ApiError> {
    if show.format != "kavora-show" || show.version != 1 {
        return Err(ApiError::bad_request("Unsupported show file format or version"));
    }
    if show.fixtures.len() > 512 || show.scenes.len() > 1024
        || show.groups.len() > 128 || show.sequences.len() > 128 {
        return Err(ApiError::bad_request("Show file exceeds supported object limits"));
    }

    let mut fixtures = HashMap::new();
    for fixture in &show.fixtures {
        let validated = FixtureInput {
            name: fixture.name.clone(), universe: fixture.universe,
            address: fixture.address, channels: fixture.channels.clone(),
        }.into_fixture(fixture.id.clone())?;
        if fixtures.contains_key(&validated.id) {
            return Err(ApiError::bad_request("Show file contains duplicate fixture IDs"));
        }
        validate_patch(&fixtures, &validated, None)?;
        fixtures.insert(validated.id.clone(), validated);
    }

    let mut grid_ids = HashSet::new();
    let mut grid_cells = HashSet::new();
    for position in &show.grid_positions {
        if !fixtures.contains_key(&position.fixture_id) || !grid_ids.insert(&position.fixture_id)
            || !grid_cells.insert((position.x, position.y, position.z))
            || !(-32..=32).contains(&position.x) || !(-32..=32).contains(&position.y) || !(-32..=32).contains(&position.z) {
            return Err(ApiError::bad_request("Show file contains an invalid Selection Grid layout (coordinates must be between -32 and 32)"));
        }
    }

    let mut scene_ids = HashSet::new();
    for scene in &show.scenes {
        if scene.name.trim().is_empty() || scene.name.len() > 64 || !scene_ids.insert(&scene.id) {
            return Err(ApiError::bad_request("Show file contains an invalid or duplicate scene"));
        }
        for (fixture_id, values) in &scene.values {
            let fixture = fixtures.get(fixture_id)
                .ok_or_else(|| ApiError::bad_request(format!("Scene references missing fixture {}", fixture_id)))?;
            if values.len() != fixture.channels.len() {
                return Err(ApiError::bad_request(format!("Scene data does not match fixture {} channel count", fixture.name)));
            }
        }
    }

    let mut group_ids = HashSet::new();
    let mut group_names = HashSet::new();
    for group in &show.groups {
        if group.name.trim().is_empty() || group.name.len() > 64
            || !group_ids.insert(&group.id)
            || !group_names.insert(group.name.to_ascii_lowercase()) {
            return Err(ApiError::bad_request("Show file contains an invalid or duplicate fixture group"));
        }
        if group.fixture_ids.is_empty() || group.fixture_ids.len() > 128 {
            return Err(ApiError::bad_request(format!("Group {} must contain 1–128 fixtures", group.name)));
        }
        let mut members = HashSet::new();
        for fixture_id in &group.fixture_ids {
            if !members.insert(fixture_id) || !fixtures.contains_key(fixture_id) {
                return Err(ApiError::bad_request(format!("Group {} contains a duplicate or missing fixture", group.name)));
            }
        }
    }

    let mut sequence_ids = HashSet::new();
    let mut sequence_names = HashSet::new();
    let mut cue_ids = HashSet::new();
    for item in &show.sequences {
        let sequence = &item.sequence;
        if sequence.name.trim().is_empty() || sequence.name.len() > 64
            || !sequence_ids.insert(&sequence.id)
            || !sequence_names.insert(sequence.name.to_ascii_lowercase())
            || item.cues.len() > 4096 {
            return Err(ApiError::bad_request("Show file contains an invalid or duplicate cue sequence"));
        }
        let mut cue_numbers = HashSet::new();
        for cue in &item.cues {
            if cue.sequence_id != sequence.id || cue.name.trim().is_empty() || cue.name.len() > 64
                || cue.cue_number == 0 || !cue_numbers.insert(cue.cue_number)
                || !cue_ids.insert(&cue.id) || !cue.fade_seconds.is_finite()
                || !(0.0..=60.0).contains(&cue.fade_seconds)
                || !cue.delay_seconds.is_finite() || !(0.0..=60.0).contains(&cue.delay_seconds) {
                return Err(ApiError::bad_request(format!("Sequence {} contains an invalid cue", sequence.name)));
            }
            for (fixture_id, values) in &cue.values {
                let fixture = fixtures.get(fixture_id)
                    .ok_or_else(|| ApiError::bad_request(format!("Cue references missing fixture {}", fixture_id)))?;
                if values.len() != fixture.channels.len() {
                    return Err(ApiError::bad_request(format!("Cue data does not match fixture {} channel count", fixture.name)));
                }
            }
        }
    }
    if let Some(presets) = &show.presets {
        if presets.len() > 512 { return Err(ApiError::bad_request("Show file contains too many presets")); }
        let mut preset_ids = HashSet::new();
        let mut preset_names = HashSet::new();
        for preset in presets {
            if !preset_ids.insert(&preset.id) || !preset_names.insert(preset.name.to_ascii_lowercase()) {
                return Err(ApiError::bad_request("Show file contains duplicate preset IDs or names"));
            }
            let validated = validate_preset(PresetInput {
                name: preset.name.clone(), family: preset.family.clone(), values: preset.values.clone(),
            }, preset.id.clone(), preset.created_at.clone(), preset.updated_at.clone())?;
            for (fixture_id, attributes) in &validated.values {
                // Source fixture IDs are capture provenance, not runtime
                // dependencies. A palette remains portable after its source
                // fixture is removed from the patch.
                if let Some(fixture) = fixtures.get(fixture_id) {
                    for attribute in attributes.keys() {
                        if !fixture.channels.iter().any(|channel| channel.attribute == *attribute) {
                            return Err(ApiError::bad_request(format!("Preset attribute {} is not patched on fixture {}", attribute, fixture.name)));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

async fn export_show(State(state): State<AppState>) -> Result<Json<ShowFile>, ApiError> {
    let fixtures = {
        let engine = state.engine.read().await;
        let mut fixtures = engine.fixtures.values().cloned().collect::<Vec<_>>();
        fixtures.sort_by(|a, b| a.universe.cmp(&b.universe).then(a.address.cmp(&b.address)));
        fixtures
    };
    let (scenes, groups, sequences) = tokio::try_join!(
        store::load_scenes(&state.pool),
        store::load_groups(&state.pool),
        store::list_sequences(&state.pool)
    ).map_err(ApiError::internal)?;
    let presets = store::load_presets(&state.pool).await.map_err(ApiError::internal)?;
    let mut sequence_files = Vec::with_capacity(sequences.len());
    for summary in sequences {
        let sequence = store::load_sequence(&state.pool, &summary.id).await.map_err(ApiError::internal)?
            .ok_or_else(|| ApiError::internal("Sequence disappeared during show export"))?;
        let cues = store::load_cues(&state.pool, &summary.id).await.map_err(ApiError::internal)?;
        sequence_files.push(ShowSequenceFile { sequence, cues });
    }
    let grid_positions = grid::load_or_seed(&state.pool, &fixtures).await?;
    Ok(Json(ShowFile {
        format: "kavora-show".into(), version: 1,
        exported_at: chrono::Utc::now().to_rfc3339(),
        fixtures, grid_positions, scenes, groups, sequences: sequence_files, presets: Some(presets),
    }))
}

async fn import_show(
    State(state): State<AppState>,
    Json(show): Json<ShowFile>,
) -> Result<Json<EngineStatus>, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    if !state.engine.read().await.sequence_positions.is_empty() {
        return Err(ApiError::bad_request("Stop active sequences before importing a show"));
    }
    validate_show_file(&show)?;
    let mut engine = state.engine.write().await;
    store::replace_show(&state.pool, &show).await.map_err(ApiError::internal)?;
    engine.fade_generation = engine.fade_generation.wrapping_add(1);
    engine.owner_fade_generations.clear();
    engine.layers = LayerStore::default();
    engine.fixtures = show.fixtures.iter().cloned().map(|fixture| (fixture.id.clone(), fixture)).collect();
    for fixture in engine.fixtures.values().cloned().collect::<Vec<_>>() {
        seed_fixture_layers(&mut engine, &fixture);
    }
    engine.effects.clear();
    engine.sequence_positions.clear();
    engine.sequence_targets.clear();
    engine.sequence_fade_seconds.clear();
    engine.sequence_paused.clear();
    drop(engine);
    publish(&state, "show.imported").await;
    drop(_sequence_guard);
    Ok(health(State(state.clone())).await)
}

async fn list_groups(State(state): State<AppState>) -> Result<Json<Vec<FixtureGroup>>, ApiError> {
    Ok(Json(store::load_groups(&state.pool).await.map_err(ApiError::internal)?))
}

fn validate_group(
    fixtures: &HashMap<String, Fixture>,
    input: FixtureGroupInput,
    id: String,
    created_at: String,
) -> Result<FixtureGroup, ApiError> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(ApiError::bad_request("Group name must contain 1–64 characters"));
    }
    if input.fixture_ids.is_empty() || input.fixture_ids.len() > 128 {
        return Err(ApiError::bad_request("A group must contain between 1 and 128 fixtures"));
    }
    let mut seen = HashSet::new();
    for fixture_id in &input.fixture_ids {
        if !seen.insert(fixture_id) {
            return Err(ApiError::bad_request("A group cannot contain the same fixture twice"));
        }
        if !fixtures.contains_key(fixture_id) {
            return Err(ApiError::bad_request(format!("Fixture {} is not in the current patch", fixture_id)));
        }
    }
    let updated_at = chrono::Utc::now().to_rfc3339();
    Ok(FixtureGroup {
        id,
        name: name.to_owned(),
        fixture_ids: input.fixture_ids,
        created_at,
        updated_at,
    })
}

async fn create_group(
    State(state): State<AppState>,
    Json(input): Json<FixtureGroupInput>,
) -> Result<Json<FixtureGroup>, ApiError> {
    let engine = state.engine.read().await;
    let group = validate_group(&engine.fixtures, input, Uuid::new_v4().to_string(), chrono::Utc::now().to_rfc3339())?;
    drop(engine);
    let existing = store::load_groups(&state.pool).await.map_err(ApiError::internal)?;
    if existing.iter().any(|item| item.name.eq_ignore_ascii_case(&group.name)) {
        return Err(ApiError::bad_request("A fixture group with this name already exists"));
    }
    store::insert_group(&state.pool, &group).await.map_err(ApiError::internal)?;
    publish(&state, "groups.updated").await;
    Ok(Json(group))
}

async fn update_group(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<FixtureGroupInput>,
) -> Result<Json<FixtureGroup>, ApiError> {
    let engine = state.engine.read().await;
    let existing = store::load_groups(&state.pool).await.map_err(ApiError::internal)?;
    let previous = existing.iter().find(|item| item.id == id)
        .ok_or_else(|| ApiError::not_found("Fixture group not found"))?;
    let created_at = previous.created_at.clone();
    let group = validate_group(&engine.fixtures, input, id.clone(), created_at)?;
    drop(engine);
    if existing.iter().any(|item| item.id != id && item.name.eq_ignore_ascii_case(&group.name)) {
        return Err(ApiError::bad_request("A fixture group with this name already exists"));
    }
    store::update_group(&state.pool, &group).await.map_err(ApiError::internal)?;
    publish(&state, "groups.updated").await;
    Ok(Json(group))
}

async fn delete_group(State(state): State<AppState>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    if !store::delete_group(&state.pool, &id).await.map_err(ApiError::internal)? {
        return Err(ApiError::not_found("Fixture group not found"));
    }
    publish(&state, "groups.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

/// Import an entire patch atomically. Every fixture is validated against the
/// existing patch and the other fixtures in this import before SQLite is changed.
async fn import_fixtures(
    State(state): State<AppState>,
    Json(input): Json<PatchImportInput>,
) -> Result<Json<Vec<Fixture>>, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    if input.fixtures.is_empty() || input.fixtures.len() > 128 {
        return Err(ApiError::bad_request("Patch import must contain between 1 and 128 fixtures"));
    }

    let mut engine = state.engine.write().await;
    if !engine.sequence_positions.is_empty() {
        return Err(ApiError::bad_request("Stop active sequences before changing fixture patch data"));
    }
    let mut candidate_map = engine.fixtures.clone();
    let mut imported = Vec::with_capacity(input.fixtures.len());
    for draft in input.fixtures {
        let fixture = draft.into_fixture(Uuid::new_v4().to_string())?;
        validate_patch(&candidate_map, &fixture, None)?;
        candidate_map.insert(fixture.id.clone(), fixture.clone());
        imported.push(fixture);
    }

    // Commit the database transaction before publishing the new in-memory patch.
    store::insert_fixtures_atomic(&state.pool, &imported).await.map_err(ApiError::internal)?;
    engine.fade_generation = engine.fade_generation.wrapping_add(1);
    engine.fixtures = candidate_map;
    drop(engine);
    publish(&state, "fixtures.updated").await;
    Ok(Json(imported))
}

async fn create_fixture(State(state): State<AppState>, Json(input): Json<FixtureInput>) -> Result<Json<Fixture>, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    let fixture = input.into_fixture(Uuid::new_v4().to_string())?;
    {
        let mut engine = state.engine.write().await;
        if !engine.sequence_positions.is_empty() {
            return Err(ApiError::bad_request("Stop active sequences before changing fixture patch data"));
        }
        validate_patch(&engine.fixtures, &fixture, None)?;
        store::insert_fixture(&state.pool, &fixture).await.map_err(ApiError::internal)?;
        engine.fade_generation = engine.fade_generation.wrapping_add(1);
        engine.fixtures.insert(fixture.id.clone(), fixture.clone());
        seed_fixture_layers(&mut engine, &fixture);
    }
    publish(&state, "fixtures.updated").await;
    Ok(Json(fixture))
}

async fn update_fixture(State(state): State<AppState>, Path(id): Path<String>, Json(input): Json<FixtureInput>) -> Result<Json<Fixture>, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    let mut fixture = input.into_fixture(id.clone())?;
    {
        let mut engine = state.engine.write().await;
        if !engine.sequence_positions.is_empty() {
            return Err(ApiError::bad_request("Stop active sequences before changing fixture patch data"));
        }
        let existing = engine.fixtures.get(&id).cloned().ok_or_else(|| ApiError::not_found("Fixture not found"))?;
        // The editor only changes patch metadata. Never copy temporary live
        // programmer/playback values back into the saved fixture definition.
        for channel in fixture.channels.iter_mut() {
            channel.value = existing.channels.iter()
                .find(|previous| previous.attribute == channel.attribute && previous.name == channel.name)
                .or_else(|| existing.channels.iter().find(|previous| previous.attribute == channel.attribute))
                .map_or(0, |previous| previous.value);
        }
        validate_patch(&engine.fixtures, &fixture, Some(&id))?;
        store::update_fixture(&state.pool, &fixture, &existing).await.map_err(ApiError::internal)?;
        engine.fade_generation = engine.fade_generation.wrapping_add(1);
        engine.layers.remove_fixture(&id);
        engine.fixtures.insert(id.clone(), fixture.clone());
        seed_fixture_layers(&mut engine, &fixture);
        let empty_effects = engine.effects.iter_mut().filter_map(|(effect_id, effect)| {
            if !fixture.channels.iter().any(|channel| channel.attribute == effect.attribute) {
                effect.fixture_ids.retain(|fixture_id| fixture_id != &id);
            }
            effect.summary.fixture_count = effect.fixture_ids.len();
            if effect.fixture_ids.is_empty() { Some(effect_id.clone()) } else { None }
        }).collect::<Vec<_>>();
        for effect_id in empty_effects {
            engine.effects.remove(&effect_id);
            engine.layers.remove_owner(&format!("effect:{}", effect_id));
        }
    }
    publish(&state, "fixtures.updated").await;
    Ok(Json(fixture))
}

async fn delete_fixture(State(state): State<AppState>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    {
        let mut engine = state.engine.write().await;
        if !engine.fixtures.contains_key(&id) { return Err(ApiError::not_found("Fixture not found")); }
        if !engine.sequence_positions.is_empty() {
            return Err(ApiError::bad_request("Stop active sequences before changing fixture patch data"));
        }
        store::delete_fixture(&state.pool, &id).await.map_err(ApiError::internal)?;
        engine.fade_generation = engine.fade_generation.wrapping_add(1);
        engine.layers.remove_fixture(&id);
        engine.fixtures.remove(&id);
        for targets in engine.sequence_targets.values_mut() { targets.remove(&id); }
        let empty_effects = engine.effects.iter_mut().filter_map(|(effect_id, effect)| {
            effect.fixture_ids.retain(|fixture_id| fixture_id != &id);
            effect.summary.fixture_count = effect.fixture_ids.len();
            if effect.fixture_ids.is_empty() { Some(effect_id.clone()) } else { None }
        }).collect::<Vec<_>>();
        for effect_id in empty_effects {
            engine.effects.remove(&effect_id);
            engine.layers.remove_owner(&format!("effect:{}", effect_id));
        }
    }
    publish(&state, "fixtures.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

/// Channel faders write to the temporary programmer layer. They do not mutate
/// fixture definitions or write to SQLite on every pointer movement.
async fn set_channel(State(state): State<AppState>, Path((id, index)): Path<(String, usize)>, Json(input): Json<ChannelValueInput>) -> Result<Json<Fixture>, ApiError> {
    let updated = {
        let mut engine = state.engine.write().await;
        let fixture = engine.fixtures.get(&id).cloned().ok_or_else(|| ApiError::not_found("Fixture not found"))?;
        let channel = fixture.channels.get(index).ok_or_else(|| ApiError::bad_request("Channel index is outside this fixture"))?;
        engine.activation_order = engine.activation_order.wrapping_add(1);
        let activation_order = engine.activation_order;
        let key = AttributeKey::new(id.clone(), channel.attribute.clone());
        engine.layers.upsert(key, "programmer", Contribution {
            source: LayerSource::Programmer,
            priority: 100,
            activation_order,
            blend: BlendMode::Replace,
            value: input.value as i16,
        }).map_err(ApiError::bad_request)?;
        resolved_fixture(&engine, &fixture)
    };
    publish(&state, "dmx.updated").await;
    Ok(Json(updated))
}

async fn clear_programmer(State(state): State<AppState>) -> Json<EngineStatus> {
    state.engine.write().await.layers.remove_owner("programmer");
    publish(&state, "dmx.updated").await;
    health(State(state)).await
}

const PRESET_FAMILIES: &[&str] = &["dimmer", "position", "color", "beam", "focus", "all"];

fn validate_preset(input: PresetInput, id: String, created_at: String, updated_at: String) -> Result<PresetRecord, ApiError> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 64 { return Err(ApiError::bad_request("Preset name must contain 1–64 characters")); }
    if !PRESET_FAMILIES.contains(&input.family.as_str()) { return Err(ApiError::bad_request("Preset family must be dimmer, position, color, beam, focus or all")); }
    if input.values.is_empty() || input.values.len() > 128 { return Err(ApiError::bad_request("A preset must contain values for 1–128 fixtures")); }
    let allowed = |attribute: &str| match input.family.as_str() {
        "dimmer" => matches!(attribute, "dimmer" | "intensity"),
        "position" => matches!(attribute, "pan" | "pan_fine" | "tilt" | "tilt_fine"),
        "color" => matches!(attribute, "red" | "green" | "blue" | "white" | "amber" | "uv" | "cyan" | "magenta" | "lime" | "warm_white" | "cold_white" | "color_wheel"),
        "beam" => matches!(attribute, "gobo" | "prism" | "iris" | "zoom"),
        "focus" => matches!(attribute, "focus"),
        _ => true,
    };
    for (fixture_id, attributes) in &input.values {
        if fixture_id.trim().is_empty() || attributes.is_empty() || attributes.len() > 32 {
            return Err(ApiError::bad_request("Preset contains an invalid fixture or attribute set"));
        }
        if attributes.keys().any(|attribute| matches!(attribute.as_str(), "shutter" | "control")) {
            return Err(ApiError::bad_request("Shutter/strobe and fixture control channels cannot be stored in presets"));
        }
        if attributes.keys().any(|attribute| !allowed(attribute)) {
            return Err(ApiError::bad_request(format!("Preset family {} cannot contain one of the supplied attributes", input.family)));
        }
    }
    Ok(PresetRecord { id, name: name.to_owned(), family: input.family, created_at, updated_at, values: input.values })
}

fn validate_preset_patch(preset: &PresetRecord, fixtures: &HashMap<String, Fixture>) -> Result<(), ApiError> {
    for (fixture_id, attributes) in &preset.values {
        let fixture = fixtures.get(fixture_id)
            .ok_or_else(|| ApiError::bad_request(format!("Preset references fixture {} which is not patched", fixture_id)))?;
        for attribute in attributes.keys() {
            if !fixture.channels.iter().any(|channel| channel.attribute == *attribute) {
                return Err(ApiError::bad_request(format!("Preset attribute {} is not available on fixture {}", attribute, fixture.name)));
            }
        }
    }
    Ok(())
}

async fn list_presets(State(state): State<AppState>) -> Result<Json<Vec<PresetRecord>>, ApiError> {
    Ok(Json(store::load_presets(&state.pool).await.map_err(ApiError::internal)?))
}

async fn create_preset(State(state): State<AppState>, Json(input): Json<PresetInput>) -> Result<Json<PresetRecord>, ApiError> {
    let now = chrono::Utc::now().to_rfc3339();
    let preset = validate_preset(input, Uuid::new_v4().to_string(), now.clone(), now)?;
    {
        let engine = state.engine.read().await;
        validate_preset_patch(&preset, &engine.fixtures)?;
    }
    if let Err(error) = store::insert_preset(&state.pool, &preset).await {
        let message = error.to_string();
        if message.contains("UNIQUE constraint failed") {
            return Err(ApiError::bad_request("Preset names must be unique"));
        }
        return Err(ApiError::internal(error));
    }
    publish(&state, "presets.updated").await;
    Ok(Json(preset))
}

async fn update_preset(State(state): State<AppState>, Path(id): Path<String>, Json(input): Json<PresetInput>) -> Result<Json<PresetRecord>, ApiError> {
    let existing = store::load_presets(&state.pool).await.map_err(ApiError::internal)?
        .into_iter().find(|preset| preset.id == id)
        .ok_or_else(|| ApiError::not_found("Preset not found"))?;
    let preset = validate_preset(input, id, existing.created_at, chrono::Utc::now().to_rfc3339())?;
    {
        let engine = state.engine.read().await;
        validate_preset_patch(&preset, &engine.fixtures)?;
    }
    match store::update_preset(&state.pool, &preset).await {
        Ok(true) => {}
        Ok(false) => return Err(ApiError::not_found("Preset not found")),
        Err(error) if error.to_string().contains("UNIQUE constraint failed") => {
            return Err(ApiError::bad_request("Preset names must be unique"));
        }
        Err(error) => return Err(ApiError::internal(error)),
    }
    publish(&state, "presets.updated").await;
    Ok(Json(preset))
}

async fn delete_preset(State(state): State<AppState>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    if !store::delete_preset(&state.pool, &id).await.map_err(ApiError::internal)? {
        return Err(ApiError::not_found("Preset not found"));
    }
    publish(&state, "presets.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

async fn apply_preset(State(state): State<AppState>, Path(id): Path<String>, Json(input): Json<ApplyPresetInput>) -> Result<Json<EngineStatus>, ApiError> {
    if input.fixture_ids.is_empty() || input.fixture_ids.len() > 128 {
        return Err(ApiError::bad_request("Select between 1 and 128 target fixtures"));
    }
    let preset = store::load_presets(&state.pool).await.map_err(ApiError::internal)?
        .into_iter().find(|preset| preset.id == id)
        .ok_or_else(|| ApiError::not_found("Preset not found"))?;
    let mut engine = state.engine.write().await;
    let mut seen = HashSet::new();
    for fixture_id in &input.fixture_ids {
        if !seen.insert(fixture_id) { return Err(ApiError::bad_request("Preset target fixtures must be unique")); }
        if !engine.fixtures.contains_key(fixture_id) {
            return Err(ApiError::not_found(format!("Fixture {} was not found", fixture_id)));
        }
    }
    // A preset stores semantic attributes, not channel offsets. This lets a
    // palette recorded from one fixture type apply to compatible target types.
    let mut totals: HashMap<String, (u32, u32)> = HashMap::new();
    for attributes in preset.values.values() {
        for (attribute, value) in attributes {
            let entry = totals.entry(attribute.clone()).or_insert((0, 0));
            entry.0 += *value as u32;
            entry.1 += 1;
        }
    }
    // A group preset becomes a deterministic attribute palette: average the
    // stored source fixtures so HashMap iteration order cannot change its look.
    let source_attributes = totals.into_iter()
        .map(|(attribute, (sum, count))| (attribute, ((sum + count / 2) / count) as u8))
        .collect::<HashMap<String, u8>>();
    if source_attributes.is_empty() { return Err(ApiError::bad_request("Preset contains no usable attributes")); }
    let mut applied = 0usize;
    for fixture_id in &input.fixture_ids {
        let fixture = engine.fixtures.get(fixture_id).cloned().expect("validated fixture");
        for (attribute, value) in &source_attributes {
            if fixture.channels.iter().any(|channel| channel.attribute == *attribute) {
                engine.activation_order = engine.activation_order.wrapping_add(1);
                let activation_order = engine.activation_order;
                engine.layers.upsert(AttributeKey::new(fixture_id.clone(), attribute.clone()), "programmer", Contribution {
                    source: LayerSource::Programmer, priority: 100, activation_order,
                    blend: BlendMode::Replace, value: *value as i16,
                }).map_err(ApiError::bad_request)?;
                applied += 1;
            }
        }
    }
    if applied == 0 { return Err(ApiError::bad_request("None of the selected fixtures support this preset's attributes")); }
    drop(engine);
    publish(&state, "dmx.updated").await;
    Ok(health(State(state)).await)
}

async fn list_effects(State(state): State<AppState>) -> Json<Vec<EffectSummary>> {
    let engine = state.engine.read().await;
    let mut effects = engine.effects.values().map(|effect| effect.summary.clone()).collect::<Vec<_>>();
    effects.sort_by(|a, b| a.id.cmp(&b.id));
    Json(effects)
}

async fn start_effect(
    State(state): State<AppState>,
    Json(input): Json<StartEffectInput>,
) -> Result<Json<EffectSummary>, ApiError> {
    if input.fixture_ids.is_empty() || input.fixture_ids.len() > 128 {
        return Err(ApiError::bad_request("An effect must target between 1 and 128 fixtures"));
    }
    if !effects::is_safe_effect_attribute(&input.attribute) {
        return Err(ApiError::bad_request("Effects cannot target shutter, strobe or control channels"));
    }
    input.parameters.validate().map_err(ApiError::bad_request)?;

    let attribute = input.attribute.to_ascii_lowercase();
    let mut seen = HashSet::new();
    if input.fixture_ids.iter().any(|id| !seen.insert(id.clone())) {
        return Err(ApiError::bad_request("Effect fixture targets must be unique"));
    }

    let mut engine = state.engine.write().await;
    for fixture_id in &input.fixture_ids {
        let fixture = engine.fixtures.get(fixture_id)
            .ok_or_else(|| ApiError::not_found(format!("Fixture {} was not found", fixture_id)))?;
        if !fixture.channels.iter().any(|channel| channel.attribute == attribute) {
            return Err(ApiError::bad_request(format!("Fixture {} has no {} attribute", fixture.name, attribute)));
        }
    }

    let id = Uuid::new_v4().to_string();
    engine.activation_order = engine.activation_order.wrapping_add(1);
    let activation_order = engine.activation_order;
    let summary = EffectSummary {
        id: id.clone(),
        attribute: attribute.clone(),
        fixture_count: input.fixture_ids.len(),
        waveform: input.parameters.waveform,
        speed_hz: input.parameters.speed_hz,
        size: input.parameters.size,
    };
    engine.effects.insert(id, RunningEffect {
        summary: summary.clone(),
        fixture_ids: input.fixture_ids,
        attribute,
        parameters: input.parameters,
        started_at: tokio::time::Instant::now(),
        activation_order,
    });
    drop(engine);
    publish(&state, "effects.updated").await;
    Ok(Json(summary))
}

async fn stop_effect(State(state): State<AppState>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let removed = {
        let mut engine = state.engine.write().await;
        let existed = engine.effects.remove(&id).is_some();
        if existed { engine.layers.remove_owner(&format!("effect:{}", id)); }
        existed
    };
    if !removed { return Err(ApiError::not_found("Effect not found")); }
    publish(&state, "effects.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

/// One monotonic 30 Hz clock updates every active effect. Effects only write their
/// declared attributes into their own layer; cue playback and programmer layers
/// continue to run and are resolved together when a universe snapshot is built.
async fn engine_frame_loop(engine: Arc<RwLock<EngineState>>, events: broadcast::Sender<String>) {
    let mut ticker = tokio::time::interval(Duration::from_millis(33));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        let mut state = engine.write().await;
        let active = state.effects.values().cloned().collect::<Vec<_>>();
        for effect in active.iter().cloned() {
            let elapsed = effect.started_at.elapsed().as_secs_f64();
            let count = effect.fixture_ids.len();
            for (index, fixture_id) in effect.fixture_ids.iter().enumerate() {
                let Some(fixture) = state.fixtures.get(fixture_id).cloned() else { continue; };
                if !fixture.channels.iter().any(|channel| channel.attribute == effect.attribute) { continue; }
                let Ok(value) = effects::evaluate(effect.parameters, elapsed, index, count) else { continue; };
                let key = AttributeKey::new(fixture_id.clone(), effect.attribute.clone());
                let _ = state.layers.upsert(key, format!("effect:{}", effect.summary.id), Contribution {
                    source: LayerSource::Effect,
                    priority: 40,
                    activation_order: effect.activation_order,
                    blend: BlendMode::Replace,
                    value: value as i16,
                });
            }
        }
        let fixtures = resolved_fixtures(&state);
        let frames = engine::snapshots(&fixtures, state.master, state.blackout);
        if let Err(output_error) = state.output.send_frame(&frames) {
            error!("simulator output rejected a frame: {}", output_error);
        }
        drop(state);
        if !active.is_empty() {
            let _ = events.send("dmx.updated".into());
        }
    }
}

#[cfg(test)]
mod tracked_sequence_tests {
    use super::*;

    fn fixture() -> Fixture {
        Fixture {
            id: "front".into(),
            name: "Front wash".into(),
            universe: 1,
            address: 1,
            channels: vec![
                FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 0 },
                FixtureChannel { name: "Red".into(), attribute: "red".into(), value: 0 },
            ],
        }
    }

    fn cue(number: u32, values: Vec<Option<u8>>) -> CueRecord {
        CueRecord {
            id: format!("cue-{number}"),
            sequence_id: "service".into(),
            cue_number: number,
            name: format!("Cue {number}"),
            fade_seconds: 1.0,
            delay_seconds: 0.0,
            created_at: "2026-12-09T20:00:00Z".into(),
            values: HashMap::from([("front".into(), values)]),
        }
    }

    fn valid_show() -> ShowFile {
        let now = "2026-12-09T20:00:00Z".to_string();
        ShowFile {
            format: "kavora-show".into(), version: 1, exported_at: now.clone(),
            fixtures: vec![fixture()],
            grid_positions: vec![],
            scenes: vec![SceneRecord {
                id: "scene".into(), name: "Open".into(), created_at: now.clone(),
                values: HashMap::from([("front".into(), vec![100, 20])]),
            }],
            groups: vec![FixtureGroup {
                id: "group".into(), name: "Front".into(), fixture_ids: vec!["front".into()],
                created_at: now.clone(), updated_at: now.clone(),
            }],
            sequences: vec![ShowSequenceFile {
                sequence: CueSequence {
                    id: "sequence".into(), name: "Service".into(),
                    created_at: now.clone(), updated_at: now.clone(),
                },
                cues: vec![CueRecord {
                    id: "cue".into(), sequence_id: "sequence".into(), cue_number: 1,
                    name: "Welcome".into(), fade_seconds: 2.0, delay_seconds: 0.0, created_at: now,
                    values: HashMap::from([("front".into(), vec![Some(100), Some(20)])]),
                }],
            }],
            presets: None,
        }
    }

    #[test]
    fn database_rebrand_keeps_existing_legacy_database_when_new_file_is_absent() {
        assert!(default_database_url(None, Some(8192)).contains("church-dmx.sqlite"));
        assert!(default_database_url(Some(16384), Some(8192)).contains("kavora.sqlite"));
        assert!(default_database_url(None, None).contains("kavora.sqlite"));
    }

    #[test]
    fn show_file_validation_accepts_a_consistent_show() {
        assert!(validate_show_file(&valid_show()).is_ok());
    }

    #[test]
    fn show_file_validation_rejects_missing_fixture_references_and_bad_cue_times() {
        let mut show = valid_show();
        show.groups[0].fixture_ids = vec!["missing".into()];
        assert!(validate_show_file(&show).is_err());

        let mut show = valid_show();
        show.sequences[0].cues[0].fade_seconds = f32::NAN;
        assert!(validate_show_file(&show).is_err());

        let mut show = valid_show();
        show.sequences[0].cues[0].delay_seconds = f32::NAN;
        assert!(validate_show_file(&show).is_err());
    }

    #[test]
    fn legacy_cue_json_defaults_missing_delay_to_zero() {
        let legacy = r#"{"id":"cue","sequence_id":"service","cue_number":1,"name":"Welcome","fade_seconds":2.0,"created_at":"2026-12-09T20:00:00Z","values":{}}"#;
        let cue: CueRecord = serde_json::from_str(legacy).unwrap();
        assert_eq!(cue.delay_seconds, 0.0);
    }

    #[test]
    fn show_file_validation_rejects_overlapping_patch_addresses() {
        let mut show = valid_show();
        let mut second = fixture();
        second.id = "side".into();
        second.name = "Side wash".into();
        second.address = 2;
        show.fixtures.push(second);
        assert!(validate_show_file(&show).is_err());
    }

    #[test]
    fn sparse_cues_track_unchanged_attributes_and_apply_only_recorded_changes() {
        let fixtures = HashMap::from([("front".into(), fixture())]);
        let cues = vec![
            cue(1, vec![Some(120), Some(20)]),
            cue(2, vec![None, Some(90)]),
            cue(3, vec![Some(0), None]),
        ];
        let second = tracked_sequence_values(&fixtures, &cues, 1);
        assert_eq!(second["front"], vec![120, 90]);
        let third = tracked_sequence_values(&fixtures, &cues, 2);
        assert_eq!(third["front"], vec![0, 90]);
    }

    #[test]
    fn sequence_tracking_keeps_newly_patched_fixture_baseline_until_recorded() {
        let fixtures = HashMap::from([
            ("front".into(), fixture()),
            ("side".into(), Fixture {
                id: "side".into(), name: "Side wash".into(), universe: 1, address: 10,
                channels: vec![FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 55 }],
            }),
        ]);
        let cues = vec![cue(1, vec![Some(120), Some(20)])];
        let tracked = tracked_sequence_values(&fixtures, &cues, 0);
        assert_eq!(tracked["side"], vec![55]);
    }
}

async fn list_universes(State(state): State<AppState>) -> Json<Vec<UniverseSnapshot>> {
    let engine = state.engine.read().await;
    Json(engine.output.latest_frames().to_vec())
}

fn default_database_url(current_size: Option<u64>, legacy_size: Option<u64>) -> &'static str {
    if legacy_size.unwrap_or(0) > current_size.unwrap_or(0) {
        // Preserve the larger prototype database after the product rebrand.
        // Migrations upgrade it in place; never silently start an empty replacement DB.
        "sqlite://data/church-dmx.sqlite?mode=rwc"
    } else {
        "sqlite://data/kavora.sqlite?mode=rwc"
    }
}

fn tracked_sequence_values(
    fixtures: &HashMap<String, Fixture>,
    cues: &[CueRecord],
    through_index: usize,
) -> HashMap<String, Vec<u8>> {
    let mut values = fixtures.iter().map(|(id, fixture)| {
        (id.clone(), fixture.channels.iter().map(|channel| channel.value).collect::<Vec<_>>())
    }).collect::<HashMap<_, _>>();
    for cue in cues.iter().take(through_index.saturating_add(1)) {
        for (fixture_id, sparse_values) in &cue.values {
            if let Some(target) = values.get_mut(fixture_id) {
                for (index, value) in sparse_values.iter().enumerate() {
                    if let (Some(value), Some(slot)) = (value, target.get_mut(index)) {
                        *slot = *value;
                    }
                }
            }
        }
    }
    values
}

/// A single transition helper is shared by scene recall and cue playback.
/// Pointer movement does not cancel a transition: the programmer simply masks
/// the playback layer until the operator clears it.
async fn start_layer_fade(
    engine: Arc<RwLock<EngineState>>,
    events: broadcast::Sender<String>,
    owner_id: String,
    target_values: HashMap<String, Vec<u8>>,
    delay_seconds: f32,
    duration: f32,
    source: LayerSource,
    priority: u8,
) {
    let (generation, patch_generation) = {
        let mut state = engine.write().await;
        let generation = state.owner_fade_generations.entry(owner_id.clone()).or_insert(0);
        *generation = generation.wrapping_add(1);
        (*generation, state.fade_generation)
    };
    tokio::spawn(async move {
        let delay = delay_seconds.clamp(0.0, 60.0);
        if delay > 0.0 { tokio::time::sleep(Duration::from_secs_f32(delay)).await; }
        let starting = {
            let state = engine.read().await;
            if state.fade_generation != patch_generation
                || state.owner_fade_generations.get(&owner_id).copied() != Some(generation) { return; }
            state.fixtures.iter().map(|(id, fixture)| {
                let live = resolved_fixture(&state, fixture);
                (id.clone(), live.channels.iter().map(|channel| channel.value).collect::<Vec<_>>())
            }).collect::<HashMap<_, _>>()
        };
        let duration = duration.clamp(0.0, 60.0);
        let steps = if duration <= 0.0 { 1 } else { (duration * 30.0).ceil() as usize };
        for step in 1..=steps {
            let progress = step as f32 / steps as f32;
            {
                let mut state = engine.write().await;
                if state.fade_generation != patch_generation
                    || state.owner_fade_generations.get(&owner_id).copied() != Some(generation) { return; }
                for (fixture_id, targets) in &target_values {
                    let Some(fixture) = state.fixtures.get(fixture_id).cloned() else { continue; };
                    let from = starting.get(fixture_id);
                    for (index, channel) in fixture.channels.iter().enumerate() {
                        let Some(target) = targets.get(index) else { continue; };
                        let initial = from.and_then(|values| values.get(index)).copied().unwrap_or(channel.value);
                        let value = engine::transition_channel(&channel.attribute, initial, *target, progress, step == steps);
                        state.activation_order = state.activation_order.wrapping_add(1);
                        let activation_order = state.activation_order;
                        let key = AttributeKey::new(fixture_id.clone(), channel.attribute.clone());
                        let _ = state.layers.upsert(key, owner_id.clone(), Contribution {
                            source, priority, activation_order, blend: BlendMode::Replace, value: value as i16,
                        });
                    }
                }
            }
            let _ = events.send("dmx.updated".into());
            if step < steps {
                tokio::time::sleep(Duration::from_secs_f32(duration / steps as f32)).await;
            }
        }
        let _ = events.send("playback.transition.completed".into());
    });
}

async fn list_sequences(State(state): State<AppState>) -> Result<Json<Vec<CueSequenceSummary>>, ApiError> {
    Ok(Json(store::list_sequences(&state.pool).await.map_err(ApiError::internal)?))
}

async fn create_sequence(
    State(state): State<AppState>,
    Json(input): Json<CreateSequenceInput>,
) -> Result<Json<CueSequenceSummary>, ApiError> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(ApiError::bad_request("Sequence name must contain 1–64 characters"));
    }
    let now = chrono::Utc::now().to_rfc3339();
    let sequence = CueSequence {
        id: Uuid::new_v4().to_string(), name: name.to_owned(),
        created_at: now.clone(), updated_at: now,
    };
    store::insert_sequence(&state.pool, &sequence).await.map_err(|error| {
        ApiError::bad_request(format!("Could not create sequence: {}", error))
    })?;
    publish(&state, "sequences.updated").await;
    Ok(Json(CueSequenceSummary {
        id: sequence.id, name: sequence.name, cue_count: 0,
        created_at: sequence.created_at, updated_at: sequence.updated_at,
    }))
}

async fn get_sequence(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<CueSequenceDocument>, ApiError> {
    let sequence = store::load_sequence(&state.pool, &id).await.map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Cue sequence not found"))?;
    let cues = store::load_cues(&state.pool, &id).await.map_err(ApiError::internal)?;
    let playback = {
        let engine = state.engine.read().await;
        engine.sequence_positions.get(&id).and_then(|index| cues.get(*index))
            .map(|cue| SequencePlaybackState {
                sequence_id: id.clone(), current_cue_number: Some(cue.cue_number),
                paused: engine.sequence_paused.contains(&id),
            })
    };
    Ok(Json(CueSequenceDocument {
        sequence, cues: cues.iter().map(store::cue_summary).collect(), playback,
    }))
}

async fn record_cue(
    State(state): State<AppState>,
    Path(sequence_id): Path<String>,
    Json(input): Json<RecordCueInput>,
) -> Result<Json<CueSummary>, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    let name = input.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(ApiError::bad_request("Cue name must contain 1–64 characters"));
    }
    if !input.fade_seconds.is_finite() || !(0.0..=60.0).contains(&input.fade_seconds) {
        return Err(ApiError::bad_request("Cue fade must be between 0 and 60 seconds"));
    }
    if !input.delay_seconds.is_finite() || !(0.0..=60.0).contains(&input.delay_seconds) {
        return Err(ApiError::bad_request("Cue delay must be between 0 and 60 seconds"));
    }
    if store::load_sequence(&state.pool, &sequence_id).await.map_err(ApiError::internal)?.is_none() {
        return Err(ApiError::not_found("Cue sequence not found"));
    }
    let previous_cues = store::load_cues(&state.pool, &sequence_id).await.map_err(ApiError::internal)?;
    let cue_number = previous_cues.last().map_or(1, |cue| cue.cue_number.saturating_add(1));
    if cue_number > 9999 {
        return Err(ApiError::bad_request("This sequence has reached its cue limit"));
    }
    let engine = state.engine.read().await;
    if engine.sequence_positions.contains_key(&sequence_id) {
        return Err(ApiError::bad_request("Stop the sequence before recording another cue"));
    }
    if engine.fixtures.is_empty() {
        return Err(ApiError::bad_request("Patch fixtures and set a look before recording a cue"));
    }
    let previous = if previous_cues.is_empty() {
        HashMap::new()
    } else {
        tracked_sequence_values(&engine.fixtures, &previous_cues, previous_cues.len() - 1)
    };
    let mut sparse = HashMap::new();
    for (fixture_id, fixture) in &engine.fixtures {
        let live = resolved_fixture(&engine, fixture);
        let prior = previous.get(fixture_id);
        let changes = live.channels.iter().enumerate().map(|(index, channel)| {
            if prior.and_then(|values| values.get(index)).copied() == Some(channel.value) {
                None
            } else {
                Some(channel.value)
            }
        }).collect::<Vec<_>>();
        sparse.insert(fixture_id.clone(), changes);
    }
    drop(engine);
    let cue = CueRecord {
        id: Uuid::new_v4().to_string(), sequence_id, cue_number,
        name: name.to_owned(), fade_seconds: input.fade_seconds, delay_seconds: input.delay_seconds,
        created_at: chrono::Utc::now().to_rfc3339(), values: sparse,
    };
    store::insert_cue(&state.pool, &cue).await.map_err(ApiError::internal)?;
    publish(&state, "sequences.updated").await;
    Ok(Json(store::cue_summary(&cue)))
}

async fn update_cue(
    State(state): State<AppState>,
    Path((sequence_id, cue_id)): Path<(String, String)>,
    Json(input): Json<UpdateCueInput>,
) -> Result<StatusCode, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    let name = input.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(ApiError::bad_request("Cue name must contain 1–64 characters"));
    }
    if !input.fade_seconds.is_finite() || !(0.0..=60.0).contains(&input.fade_seconds) {
        return Err(ApiError::bad_request("Cue fade must be between 0 and 60 seconds"));
    }
    if !input.delay_seconds.is_finite() || !(0.0..=60.0).contains(&input.delay_seconds) {
        return Err(ApiError::bad_request("Cue delay must be between 0 and 60 seconds"));
    }
    if store::load_sequence(&state.pool, &sequence_id).await.map_err(ApiError::internal)?.is_none() {
        return Err(ApiError::not_found("Cue sequence not found"));
    }
    if state.engine.read().await.sequence_positions.contains_key(&sequence_id) {
        return Err(ApiError::bad_request("Stop the sequence before editing its cue sheet"));
    }
    if !store::update_cue(&state.pool, &sequence_id, &cue_id, name, input.fade_seconds, input.delay_seconds)
        .await.map_err(ApiError::internal)? {
        return Err(ApiError::not_found("Cue not found in this sequence"));
    }
    publish(&state, "sequences.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_cue(
    State(state): State<AppState>,
    Path((sequence_id, cue_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    if store::load_sequence(&state.pool, &sequence_id).await.map_err(ApiError::internal)?.is_none() {
        return Err(ApiError::not_found("Cue sequence not found"));
    }
    if state.engine.read().await.sequence_positions.contains_key(&sequence_id) {
        return Err(ApiError::bad_request("Stop the sequence before editing its cue sheet"));
    }
    if !store::delete_cue(&state.pool, &sequence_id, &cue_id).await.map_err(ApiError::internal)? {
        return Err(ApiError::not_found("Cue not found in this sequence"));
    }
    publish(&state, "sequences.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

async fn sequence_transport(
    State(state): State<AppState>,
    Path(sequence_id): Path<String>,
    Json(input): Json<SequenceTransportInput>,
) -> Result<Json<SequencePlaybackState>, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    let _sequence = store::load_sequence(&state.pool, &sequence_id).await.map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Cue sequence not found"))?;
    let cues = store::load_cues(&state.pool, &sequence_id).await.map_err(ApiError::internal)?;
    let action = input.action.trim().to_ascii_lowercase();
    let owner_id = format!("playback:sequence:{}", sequence_id);

    if action == "stop" {
        let mut engine = state.engine.write().await;
        let owner_generation = engine.owner_fade_generations.entry(owner_id.clone()).or_insert(0);
        *owner_generation = owner_generation.wrapping_add(1);
        engine.layers.remove_owner(&owner_id);
        engine.layers.remove_owner(&format!("playback:flash:{}", sequence_id));
        engine.sequence_positions.remove(&sequence_id);
        engine.sequence_targets.remove(&sequence_id);
        engine.sequence_fade_seconds.remove(&sequence_id);
        engine.sequence_paused.remove(&sequence_id);
        drop(engine);
        publish(&state, "sequences.playback").await;
        return Ok(Json(SequencePlaybackState { sequence_id, current_cue_number: None, paused: false }));
    }

    if action == "pause" {
        let mut engine = state.engine.write().await;
        let index = *engine.sequence_positions.get(&sequence_id)
            .ok_or_else(|| ApiError::bad_request("This sequence is not running"))?;
        let owner_generation = engine.owner_fade_generations.entry(owner_id.clone()).or_insert(0);
        *owner_generation = owner_generation.wrapping_add(1);
        engine.sequence_paused.insert(sequence_id.clone());
        let cue_number = cues.get(index).map(|cue| cue.cue_number);
        drop(engine);
        publish(&state, "sequences.playback").await;
        return Ok(Json(SequencePlaybackState { sequence_id, current_cue_number: cue_number, paused: true }));
    }

    if action == "resume" {
        let (index, target, fade) = {
            let mut engine = state.engine.write().await;
            if !engine.sequence_paused.remove(&sequence_id) {
                return Err(ApiError::bad_request("This sequence is not paused"));
            }
            let index = *engine.sequence_positions.get(&sequence_id)
                .ok_or_else(|| ApiError::bad_request("This sequence has no active cue"))?;
            let target = engine.sequence_targets.get(&sequence_id).cloned()
                .ok_or_else(|| ApiError::bad_request("This sequence has no stored playback target"))?;
            let fade = engine.sequence_fade_seconds.get(&sequence_id).copied().unwrap_or(0.0);
            (index, target, fade)
        };
        start_layer_fade(state.engine.clone(), state.events.clone(), owner_id, target, 0.0, fade, LayerSource::Playback, 30).await;
        let cue_number = cues.get(index).map(|cue| cue.cue_number);
        publish(&state, "sequences.playback").await;
        return Ok(Json(SequencePlaybackState { sequence_id, current_cue_number: cue_number, paused: false }));
    }

    if !matches!(action.as_str(), "go" | "back") {
        return Err(ApiError::bad_request("Transport action must be go, back, pause, resume or stop"));
    }
    if cues.is_empty() {
        return Err(ApiError::bad_request("Record at least one cue before starting this sequence"));
    }
    let (index, target, delay, fade) = {
        let mut engine = state.engine.write().await;
        let current = engine.sequence_positions.get(&sequence_id).copied();
        let index = if action == "go" {
            current.map_or(0, |value| value.saturating_add(1))
        } else {
            current.and_then(|value| value.checked_sub(1))
                .ok_or_else(|| ApiError::bad_request("There is no previous cue"))?
        };
        let cue = cues.get(index).ok_or_else(|| ApiError::bad_request("There are no more cues in this sequence"))?;
        let target = tracked_sequence_values(&engine.fixtures, &cues, index);
        engine.sequence_positions.insert(sequence_id.clone(), index);
        engine.sequence_targets.insert(sequence_id.clone(), target.clone());
        engine.sequence_fade_seconds.insert(sequence_id.clone(), cue.fade_seconds);
        engine.sequence_paused.remove(&sequence_id);
        (index, target, cue.delay_seconds, cue.fade_seconds)
    };
    start_layer_fade(state.engine.clone(), state.events.clone(), owner_id, target, delay, fade, LayerSource::Playback, 30).await;
    publish(&state, "sequences.playback").await;
    Ok(Json(SequencePlaybackState {
        sequence_id, current_cue_number: cues.get(index).map(|cue| cue.cue_number), paused: false,
    }))
}

/// Set the independent playback fader for one sequence owner. This is
/// resolved per-owner before HTP/LTP arbitration, never as a global master.
async fn set_sequence_level(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<PlaybackLevelInput>,
) -> Result<StatusCode, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    if !input.level.is_finite() || !(0.0..=1.0).contains(&input.level) {
        return Err(ApiError::bad_request("Playback level must be between 0 and 1"));
    }
    if store::load_sequence(&state.pool, &id).await.map_err(ApiError::internal)?.is_none() {
        return Err(ApiError::not_found("Cue sequence not found"));
    }
    let owner_id = format!("playback:sequence:{}", id);
    state.engine.write().await.layers.set_owner_level(
        owner_id,
        (input.level * 255.0).round() as u8,
    );
    publish(&state, "sequences.playback").await;
    Ok(StatusCode::NO_CONTENT)
}

/// Momentary flash layer for an active sequence. It is a separate owner,
/// so releasing FLASH reveals the sequence exactly as it was before the press.
async fn set_sequence_flash(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<BlackoutInput>,
) -> Result<StatusCode, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    let owner_id = format!("playback:flash:{}", id);
    if !input.enabled {
        state.engine.write().await.layers.remove_owner(&owner_id);
        publish(&state, "sequences.playback").await;
        return Ok(StatusCode::NO_CONTENT);
    }
    let cues = store::load_cues(&state.pool, &id).await.map_err(ApiError::internal)?;
    let target_ids = cues.iter().flat_map(|cue| cue.values.keys().cloned()).collect::<HashSet<_>>();
    if target_ids.is_empty() { return Err(ApiError::bad_request("This sequence has no recorded fixture values")); }
    let mut engine = state.engine.write().await;
    if !engine.sequence_targets.contains_key(&id) {
        return Err(ApiError::bad_request("Start the sequence before using FLASH"));
    }
    let mut applied = 0usize;
    for fixture_id in target_ids {
        let Some(fixture) = engine.fixtures.get(&fixture_id).cloned() else { continue; };
        let has_intensity = fixture.channels.iter().any(|channel| matches!(channel.attribute.as_str(), "dimmer" | "intensity"));
        for channel in &fixture.channels {
            let flash_target = matches!(channel.attribute.as_str(), "dimmer" | "intensity")
                || (!has_intensity && matches!(channel.attribute.as_str(), "red" | "green" | "blue" | "white" | "amber" | "uv" | "cyan" | "magenta" | "lime" | "warm_white" | "cold_white"));
            if !flash_target { continue; }
            engine.activation_order = engine.activation_order.wrapping_add(1);
            let activation_order = engine.activation_order;
            engine.layers.upsert(AttributeKey::new(fixture_id.clone(), channel.attribute.clone()), owner_id.clone(), Contribution {
                source: LayerSource::Playback, priority: 40, activation_order,
                blend: BlendMode::Replace, value: 255,
            }).map_err(ApiError::bad_request)?;
            applied += 1;
        }
    }
    if applied == 0 { return Err(ApiError::bad_request("This sequence has no fixtures with intensity or RGB emitter channels")); }
    drop(engine);
    publish(&state, "sequences.playback").await;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_sequence(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let _sequence_guard = state.sequence_ops.lock().await;
    {
        let mut engine = state.engine.write().await;
        let owner_id = format!("playback:sequence:{}", id);
        let owner_generation = engine.owner_fade_generations.entry(owner_id.clone()).or_insert(0);
        *owner_generation = owner_generation.wrapping_add(1);
        engine.layers.remove_owner(&owner_id);
        engine.layers.remove_owner(&format!("playback:flash:{}", id));
        engine.layers.clear_owner_level(&owner_id);
        engine.sequence_positions.remove(&id);
        engine.sequence_targets.remove(&id);
        engine.sequence_fade_seconds.remove(&id);
        engine.sequence_paused.remove(&id);
    }
    if !store::delete_sequence(&state.pool, &id).await.map_err(ApiError::internal)? {
        return Err(ApiError::not_found("Cue sequence not found"));
    }
    publish(&state, "sequences.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_scenes(State(state): State<AppState>) -> Result<Json<Vec<SceneSummary>>, ApiError> {
    Ok(Json(store::load_scene_summaries(&state.pool).await.map_err(ApiError::internal)?))
}

async fn update_scene(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<UpdateSceneInput>,
) -> Result<Json<SceneSummary>, ApiError> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(ApiError::bad_request("Scene name must contain 1–64 characters"));
    }
    let mut scene = store::load_scene(&state.pool, &id).await.map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Scene not found"))?;
    let engine = state.engine.read().await;
    if input.fixture_ids.iter().any(|fixture_id| !engine.fixtures.contains_key(fixture_id)) {
        return Err(ApiError::bad_request("Scene selection contains a fixture that is no longer patched"));
    }
    let scope = input.fixture_ids.iter().cloned().collect::<HashSet<_>>();
    for (fixture_id, fixture) in &engine.fixtures {
        if scope.is_empty() || scope.contains(fixture_id) {
            let live = resolved_fixture(&engine, fixture);
            scene.values.insert(fixture_id.clone(), live.channels.iter().map(|channel| channel.value).collect());
        }
    }
    drop(engine);
    scene.name = name.to_owned();
    if !store::update_scene(&state.pool, &scene).await.map_err(ApiError::internal)? {
        return Err(ApiError::not_found("Scene not found"));
    }
    publish(&state, "scenes.updated").await;
    Ok(Json(SceneSummary { id: scene.id, name: scene.name, created_at: scene.created_at }))
}

async fn delete_scene(State(state): State<AppState>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let deleted = store::delete_scene(&state.pool, &id).await.map_err(ApiError::internal)?;
    if !deleted { return Err(ApiError::not_found("Scene not found")); }
    publish(&state, "scenes.updated").await;
    Ok(StatusCode::NO_CONTENT)
}

async fn record_scene(State(state): State<AppState>, Json(input): Json<RecordSceneInput>) -> Result<Json<SceneSummary>, ApiError> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 64 { return Err(ApiError::bad_request("Scene name must contain 1–64 characters")); }
    let engine = state.engine.read().await;
    if engine.fixtures.is_empty() { return Err(ApiError::bad_request("Patch at least one fixture before recording a scene")); }
    if input.fixture_ids.iter().any(|id| !engine.fixtures.contains_key(id)) {
        return Err(ApiError::bad_request("Scene selection contains a fixture that is no longer patched"));
    }
    let scope = input.fixture_ids.iter().cloned().collect::<HashSet<_>>();
    let scene = SceneRecord {
        id: Uuid::new_v4().to_string(),
        name: name.to_owned(),
        created_at: chrono::Utc::now().to_rfc3339(),
        values: engine.fixtures.iter()
            .filter(|(id, _)| scope.is_empty() || scope.contains(*id))
            .map(|(id, fixture)| {
                let live = resolved_fixture(&engine, fixture);
                (id.clone(), live.channels.iter().map(|c| c.value).collect())
            }).collect(),
    };
    drop(engine);
    store::insert_scene(&state.pool, &scene).await.map_err(ApiError::internal)?;
    publish(&state, "scenes.updated").await;
    Ok(Json(SceneSummary { id: scene.id, name: scene.name, created_at: scene.created_at }))
}

async fn recall_scene(State(state): State<AppState>, Path(id): Path<String>, Json(input): Json<RecallSceneInput>) -> Result<StatusCode, ApiError> {
    if !input.fade_seconds.is_finite() { return Err(ApiError::bad_request("Fade time must be a finite number")); }
    let scene = store::load_scene(&state.pool, &id).await.map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Scene not found"))?;
    let target_values = scene.values;
    start_layer_fade(
        state.engine.clone(), state.events.clone(), "playback:scene".into(),
        target_values, 0.0, input.fade_seconds, LayerSource::Playback, 30,
    ).await;
    Ok(StatusCode::ACCEPTED)
}

async fn set_master(State(state): State<AppState>, Json(input): Json<MasterInput>) -> Result<Json<EngineStatus>, ApiError> {
    if !input.master.is_finite() || !(0.0..=1.0).contains(&input.master) {
        return Err(ApiError::bad_request("Master must be between 0 and 1"));
    }
    state.engine.write().await.master = input.master;
    publish(&state, "dmx.updated").await;
    Ok(health(State(state)).await)
}

async fn set_blackout(State(state): State<AppState>, Json(input): Json<BlackoutInput>) -> Json<EngineStatus> {
    state.engine.write().await.blackout = input.enabled;
    publish(&state, "dmx.updated").await;
    health(State(state)).await
}

async fn websocket(State(state): State<AppState>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |socket| websocket_session(socket, state))
}

async fn websocket_session(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();
    let mut events = state.events.subscribe();
    loop {
        tokio::select! {
            message = events.recv() => match message {
                Ok(event) => if sender.send(Message::Text(event.into())).await.is_err() { break; },
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
            incoming = receiver.next() => match incoming {
                Some(Ok(Message::Close(_))) | None => break,
                Some(Err(error)) => { error!("websocket error: {}", error); break; },
                _ => {}
            }
        }
    }
}

fn validate_patch(fixtures: &HashMap<String, Fixture>, candidate: &Fixture, exclude: Option<&str>) -> Result<(), ApiError> {
    let end = candidate.address + candidate.channels.len() - 1;
    for existing in fixtures.values().filter(|f| Some(f.id.as_str()) != exclude && f.universe == candidate.universe) {
        let other_end = existing.address + existing.channels.len() - 1;
        if candidate.address <= other_end && existing.address <= end {
            return Err(ApiError::bad_request(format!("DMX address conflict with {}", existing.name)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod patch_tests {
    use super::*;
    use std::collections::HashMap;

    fn fixture(id: &str, address: usize, channels: usize) -> Fixture {
        Fixture {
            id: id.into(), name: id.into(), universe: 1, address,
            channels: (0..channels).map(|i| FixtureChannel {
                name: format!("Channel {}", i + 1), attribute: "other".into(), value: 0
            }).collect()
        }
    }

    #[test]
    fn preset_validation_rejects_strobe_and_fixture_control_channels() {
        for attribute in ["shutter", "control"] {
            let input = PresetInput {
                name: "Unsafe".into(), family: "all".into(),
                values: HashMap::from([(
                    "front".into(),
                    HashMap::from([(attribute.to_string(), 255)]),
                )]),
            };
            assert!(validate_preset(input, "preset".into(), "now".into(), "now".into()).is_err());
        }
    }

    #[test]
    fn rejects_overlapping_fixture_addresses_in_same_universe() {
        let existing = fixture("existing", 10, 4);
        let fixtures = HashMap::from([(existing.id.clone(), existing)]);
        assert!(validate_patch(&fixtures, &fixture("candidate", 13, 2), None).is_err());
    }

    #[test]
    fn allows_adjacent_fixture_addresses_and_same_addresses_in_other_universe() {
        let existing = fixture("existing", 10, 4);
        let fixtures = HashMap::from([(existing.id.clone(), existing)]);
        assert!(validate_patch(&fixtures, &fixture("next", 14, 2), None).is_ok());
        let mut other_universe = fixture("other", 10, 4);
        other_universe.universe = 2;
        let fixtures = HashMap::from([(other_universe.id.clone(), other_universe)]);
        assert!(validate_patch(&fixtures, &fixture("candidate", 10, 4), None).is_ok());
    }
}
