use serde::{Deserialize, Serialize};
use axum::{http::StatusCode, response::{IntoResponse, Response}};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureChannel {
    pub name: String,
    pub attribute: String,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fixture {
    pub id: String,
    pub name: String,
    pub universe: u16,
    pub address: usize,
    pub channels: Vec<FixtureChannel>,
}

#[derive(Debug, Deserialize)]
pub struct FixtureInput {
    pub name: String,
    pub universe: u16,
    pub address: usize,
    pub channels: Vec<FixtureChannel>,
}

impl FixtureInput {
    pub fn into_fixture(self, id: String) -> Result<Fixture, ApiError> {
        let name = self.name.trim();
        if name.is_empty() || name.len() > 80 { return Err(ApiError::bad_request("Fixture name must contain 1–80 characters")); }
        if self.universe == 0 { return Err(ApiError::bad_request("Universe numbers start at 1")); }
        if self.address == 0 || self.address > 512 { return Err(ApiError::bad_request("DMX start address must be between 1 and 512")); }
        if self.channels.is_empty() || self.channels.len() > 512 { return Err(ApiError::bad_request("A fixture must have between 1 and 512 channels")); }
        if self.address + self.channels.len() - 1 > 512 { return Err(ApiError::bad_request("Fixture extends beyond DMX channel 512")); }
        for channel in &self.channels {
            if channel.name.trim().is_empty() { return Err(ApiError::bad_request("Channel names cannot be empty")); }
            if !matches!(channel.attribute.as_str(), "dimmer"|"intensity"|"red"|"green"|"blue"|"white"|"amber"|"uv"|"cyan"|"magenta"|"lime"|"warm_white"|"cold_white"|"pan"|"pan_fine"|"tilt"|"tilt_fine"|"shutter"|"gobo"|"prism"|"focus"|"zoom"|"iris"|"color_wheel"|"control"|"other") {
                return Err(ApiError::bad_request(format!("Unsupported channel attribute: {}", channel.attribute)));
            }
        }
        Ok(Fixture { id, name: name.to_owned(), universe: self.universe, address: self.address, channels: self.channels })
    }
}

#[derive(Debug, Deserialize)]
pub struct PatchImportInput {
    pub fixtures: Vec<FixtureInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureGroup {
    pub id: String,
    pub name: String,
    pub fixture_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct FixtureGroupInput {
    pub name: String,
    pub fixture_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CueSequence {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CueRecord {
    pub id: String,
    pub sequence_id: String,
    pub cue_number: u32,
    pub name: String,
    pub fade_seconds: f32,
    #[serde(default)]
    pub delay_seconds: f32,
    pub created_at: String,
    /// Sparse cue data: None means track the previous cue's value.
    pub values: std::collections::HashMap<String, Vec<Option<u8>>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CueSequenceSummary {
    pub id: String,
    pub name: String,
    pub cue_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CueSummary {
    pub id: String,
    pub sequence_id: String,
    pub cue_number: u32,
    pub name: String,
    pub fade_seconds: f32,
    pub delay_seconds: f32,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct CueSequenceDocument {
    pub sequence: CueSequence,
    pub cues: Vec<CueSummary>,
    pub playback: Option<SequencePlaybackState>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSequenceInput { pub name: String }

#[derive(Debug, Deserialize)]
pub struct RecordCueInput {
    pub name: String,
    #[serde(default)]
    pub fade_seconds: f32,
    #[serde(default)]
    pub delay_seconds: f32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCueInput {
    pub name: String,
    pub fade_seconds: f32,
    #[serde(default)]
    pub delay_seconds: f32,
}

#[derive(Debug, Deserialize)]
pub struct SequenceTransportInput { pub action: String }

#[derive(Debug, Serialize)]
pub struct SequencePlaybackState {
    pub sequence_id: String,
    pub current_cue_number: Option<u32>,
    pub paused: bool,
}

#[derive(Debug, Serialize)]
pub struct SceneSummary { pub id: String, pub name: String, pub created_at: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneRecord {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub values: std::collections::HashMap<String, Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetRecord {
    pub id: String,
    pub name: String,
    pub family: String,
    pub created_at: String,
    pub updated_at: String,
    /// Attribute values captured from one or more source fixtures.
    pub values: std::collections::HashMap<String, std::collections::HashMap<String, u8>>,
}

#[derive(Debug, Deserialize)]
pub struct PresetInput {
    pub name: String,
    pub family: String,
    pub values: std::collections::HashMap<String, std::collections::HashMap<String, u8>>,
}

#[derive(Debug, Deserialize)]
pub struct ApplyPresetInput {
    pub fixture_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct RecordSceneInput { pub name: String, #[serde(default)] pub fixture_ids: Vec<String> }
#[derive(Debug, Deserialize)]
pub struct UpdateSceneInput { pub name: String, #[serde(default)] pub fixture_ids: Vec<String> }
#[derive(Debug, Deserialize)]
pub struct RecallSceneInput { #[serde(default)] pub fade_seconds: f32 }
#[derive(Debug, Deserialize)]
pub struct ChannelValueInput { pub value: u8 }
#[derive(Debug, Deserialize)]
pub struct MasterInput { pub master: f32 }
#[derive(Debug, Deserialize)]
pub struct PlaybackLevelInput { pub level: f32 }
#[derive(Debug, Deserialize)]
pub struct BlackoutInput { pub enabled: bool }

#[derive(Debug, Serialize)]
pub struct EngineStatus {
    pub status: String,
    pub transport: String,
    pub output_state: String,
    pub frame_count: u64,
    pub blackout: bool,
    pub master: f32,
    pub fixture_count: usize,
    pub universe_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowSequenceFile {
    pub sequence: CueSequence,
    pub cues: Vec<CueRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowFile {
    pub format: String,
    pub version: u32,
    pub exported_at: String,
    pub fixtures: Vec<Fixture>,
    #[serde(default)]
    pub grid_positions: Vec<crate::grid::GridPosition>,
    pub scenes: Vec<SceneRecord>,
    pub groups: Vec<FixtureGroup>,
    pub sequences: Vec<ShowSequenceFile>,
    /// Optional for backwards compatibility with v1 show files created before preset pools.
    #[serde(default)]
    pub presets: Option<Vec<PresetRecord>>,
}

#[derive(Debug, Serialize)]
pub struct DashboardSnapshot {
    pub status: EngineStatus,
    pub fixtures: Vec<Fixture>,
    pub scenes: Vec<SceneSummary>,
    pub universes: Vec<UniverseSnapshot>,
    pub effects: Vec<crate::effects::EffectSummary>,
    pub groups: Vec<FixtureGroup>,
    pub sequences: Vec<CueSequenceSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UniverseSnapshot { pub universe: u16, pub values: Vec<u8> }

#[derive(Debug)]
pub struct ApiError { pub status: StatusCode, pub message: String }
impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self { Self { status: StatusCode::BAD_REQUEST, message: message.into() } }
    pub fn not_found(message: impl Into<String>) -> Self { Self { status: StatusCode::NOT_FOUND, message: message.into() } }
    pub fn internal(error: impl std::fmt::Display) -> Self { Self { status: StatusCode::INTERNAL_SERVER_ERROR, message: error.to_string() } }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response { (self.status, self.message).into_response() }
}
