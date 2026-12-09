mod model;
mod store;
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
use tokio::sync::{broadcast, RwLock};
use tower_http::trace::TraceLayer;
use tracing::{error, info};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
    engine: Arc<RwLock<EngineState>>,
    events: broadcast::Sender<String>,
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
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "church_dmx_server=info,tower_http=info".into()))
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://data/church-dmx.sqlite?mode=rwc".into());
    std::fs::create_dir_all("data")?;
    let pool = store::connect(&database_url).await?;
    store::initialize(&pool).await?;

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
    };
    let initial_fixtures = engine.fixtures.values().cloned().collect::<Vec<_>>();
    for fixture in &initial_fixtures { seed_fixture_layers(&mut engine, fixture); }
    let (events, _) = broadcast::channel(128);
    let state = AppState { pool, engine: Arc::new(RwLock::new(engine)), events };
    tokio::spawn(engine_frame_loop(state.engine.clone(), state.events.clone()));

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/snapshot", get(dashboard_snapshot))
        .route("/api/fixtures", get(list_fixtures).post(create_fixture))
        .route("/api/fixtures/import", post(import_fixtures))
        .route("/api/groups", get(list_groups).post(create_group))
        .route("/api/groups/{id}", put(update_group).delete(delete_group))
        .route("/api/fixtures/{id}", put(update_fixture).delete(delete_fixture))
        .route("/api/fixtures/{id}/channels/{index}", put(set_channel))
        .route("/api/programmer/clear", post(clear_programmer))
        .route("/api/effects", get(list_effects).post(start_effect))
        .route("/api/effects/{id}", delete(stop_effect))
        .route("/api/universes", get(list_universes))
        .route("/api/sequences", get(list_sequences).post(create_sequence))
        .route("/api/sequences/{id}", get(get_sequence).delete(delete_sequence))
        .route("/api/sequences/{id}/cues", post(record_cue))
        .route("/api/sequences/{id}/transport", post(sequence_transport))
        .route("/api/scenes", get(list_scenes).post(record_scene))
        .route("/api/scenes/{id}", delete(delete_scene))
        .route("/api/scenes/{id}/recall", post(recall_scene))
        .route("/api/master", put(set_master))
        .route("/api/blackout", put(set_blackout))
        .route("/ws", get(websocket))
        .with_state(state)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(TraceLayer::new_for_http());

    // Loopback-only by default. LAN exposure must be an explicit, authenticated deployment decision.
    let address: SocketAddr = std::env::var("BIND_ADDRESS")
        .unwrap_or_else(|_| "127.0.0.1:8787".into()).parse()?;
    let listener = tokio::net::TcpListener::bind(address).await?;
    info!("Church DMX API listening on http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn publish(state: &AppState, event: &str) {
    let _ = state.events.send(event.to_owned());
}

fn seed_fixture_layers(engine: &mut EngineState, fixture: &Fixture) {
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
    let (status, mut fixtures, universes, mut effects) = {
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
    if input.fixtures.is_empty() || input.fixtures.len() > 128 {
        return Err(ApiError::bad_request("Patch import must contain between 1 and 128 fixtures"));
    }

    let mut engine = state.engine.write().await;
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
    let fixture = input.into_fixture(Uuid::new_v4().to_string())?;
    {
        let mut engine = state.engine.write().await;
        engine.fade_generation = engine.fade_generation.wrapping_add(1);
        validate_patch(&engine.fixtures, &fixture, None)?;
        store::insert_fixture(&state.pool, &fixture).await.map_err(ApiError::internal)?;
        engine.fixtures.insert(fixture.id.clone(), fixture.clone());
        seed_fixture_layers(&mut engine, &fixture);
    }
    publish(&state, "fixtures.updated").await;
    Ok(Json(fixture))
}

async fn update_fixture(State(state): State<AppState>, Path(id): Path<String>, Json(input): Json<FixtureInput>) -> Result<Json<Fixture>, ApiError> {
    let mut fixture = input.into_fixture(id.clone())?;
    {
        let mut engine = state.engine.write().await;
        engine.fade_generation = engine.fade_generation.wrapping_add(1);
        let existing = engine.fixtures.get(&id).cloned().ok_or_else(|| ApiError::not_found("Fixture not found"))?;
        // The editor only changes patch metadata. Never copy temporary live
        // programmer/playback values back into the saved fixture definition.
        for (index, channel) in fixture.channels.iter_mut().enumerate() {
            channel.value = existing.channels.get(index)
                .filter(|previous| previous.attribute == channel.attribute)
                .map_or(0, |previous| previous.value);
        }
        validate_patch(&engine.fixtures, &fixture, Some(&id))?;
        store::update_fixture(&state.pool, &fixture).await.map_err(ApiError::internal)?;
        engine.layers.remove_fixture(&id);
        engine.fixtures.insert(id, fixture.clone());
        seed_fixture_layers(&mut engine, &fixture);
    }
    publish(&state, "fixtures.updated").await;
    Ok(Json(fixture))
}

async fn delete_fixture(State(state): State<AppState>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    {
        let mut engine = state.engine.write().await;
        engine.fade_generation = engine.fade_generation.wrapping_add(1);
        if !engine.fixtures.contains_key(&id) { return Err(ApiError::not_found("Fixture not found")); }
        store::delete_fixture(&state.pool, &id).await.map_err(ApiError::internal)?;
        engine.layers.remove_fixture(&id);
        engine.fixtures.remove(&id);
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
        for effect in active {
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
        let _ = events.send("dmx.updated".into());
    }
}

async fn list_universes(State(state): State<AppState>) -> Json<Vec<UniverseSnapshot>> {
    let engine = state.engine.read().await;
    Json(engine.output.latest_frames().to_vec())
}

async fn list_scenes(State(state): State<AppState>) -> Result<Json<Vec<SceneSummary>>, ApiError> {
    Ok(Json(store::load_scene_summaries(&state.pool).await.map_err(ApiError::internal)?))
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
    let scene = SceneRecord {
        id: Uuid::new_v4().to_string(),
        name: name.to_owned(),
        created_at: chrono::Utc::now().to_rfc3339(),
        values: engine.fixtures.iter().map(|(id, fixture)| {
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
    let duration = input.fade_seconds.clamp(0.0, 60.0);
    let generation = {
        let mut current = state.engine.write().await;
        current.fade_generation = current.fade_generation.wrapping_add(1);
        current.fade_generation
    };
    let engine = state.engine.clone();
    let events = state.events.clone();
    tokio::spawn(async move {
        let starting = {
            let state = engine.read().await;
            if state.fade_generation != generation { return; }
            state.fixtures.iter().map(|(id, fixture)| {
                let live = resolved_fixture(&state, fixture);
                (id.clone(), live.channels.iter().map(|c| c.value).collect::<Vec<_>>())
            }).collect::<HashMap<_, _>>()
        };
        let steps = if duration <= 0.0 { 1 } else { (duration * 30.0).ceil() as usize };
        for step in 1..=steps {
            let progress = step as f32 / steps as f32;
            {
                let mut state = engine.write().await;
                if state.fade_generation != generation { return; }
                for (fixture_id, target_values) in &scene.values {
                    if let Some(fixture) = state.fixtures.get(fixture_id).cloned() {
                        let from = starting.get(fixture_id);
                        for (index, channel) in fixture.channels.iter().enumerate() {
                            if let Some(target) = target_values.get(index) {
                                let initial = from.and_then(|values| values.get(index)).copied().unwrap_or(channel.value);
                                let value = engine::transition_channel(&channel.attribute, initial, *target, progress, step == steps);
                                state.activation_order = state.activation_order.wrapping_add(1);
                                let activation_order = state.activation_order;
                                let key = AttributeKey::new(fixture_id.clone(), channel.attribute.clone());
                                let _ = state.layers.upsert(key, "playback:scene", Contribution {
                                    source: LayerSource::Playback,
                                    priority: 30,
                                    activation_order,
                                    blend: BlendMode::Replace,
                                    value: value as i16,
                                });
                            }
                        }
                    }
                }
            }
            let _ = events.send("dmx.updated".into());
            if step < steps { tokio::time::sleep(Duration::from_secs_f32(duration / steps as f32)).await; }
        }
        let final_state = engine.read().await;
        if final_state.fade_generation != generation { return; }
        // Scene playback remains live in memory; saved fixture definitions are untouched.
        let _ = events.send("scene.recalled".into());
    });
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
