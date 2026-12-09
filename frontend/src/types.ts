export type ChannelAttribute =
  | "dimmer" | "intensity" | "red" | "green" | "blue" | "white" | "amber" | "uv" | "cyan" | "magenta" | "lime" | "warm_white" | "cold_white"
  | "pan" | "pan_fine" | "tilt" | "tilt_fine" | "shutter" | "gobo" | "prism" | "focus" | "zoom" | "iris" | "color_wheel" | "control" | "other";

export interface FixtureChannel {
  name: string;
  attribute: ChannelAttribute;
  value: number;
}

export interface Fixture {
  id: string;
  name: string;
  universe: number;
  address: number;
  channels: FixtureChannel[];
}

export interface Scene {
  id: string;
  name: string;
  created_at: string;
}

export interface EngineStatus {
  status: "ok" | "degraded";
  transport: string;
  output_state: string;
  frame_count: number;
  blackout: boolean;
  master: number;
  fixture_count: number;
  universe_count: number;
}

export interface UniverseSnapshot {
  universe: number;
  values: number[];
}


export type EffectWaveform = "sine" | "triangle" | "saw" | "square" | "step" | "random";

export interface EffectSummary {
  id: string;
  attribute: string;
  fixture_count: number;
  waveform: EffectWaveform;
  speed_hz: number;
  size: number;
}


export interface FixtureGroup {
  id: string;
  name: string;
  fixture_ids: string[];
  created_at: string;
  updated_at: string;
}


export interface DashboardSnapshot {
  status: EngineStatus;
  fixtures: Fixture[];
  scenes: Scene[];
  universes: UniverseSnapshot[];
  effects: EffectSummary[];
  groups: FixtureGroup[];
  sequences: CueSequenceSummary[];
}


export interface CueSequenceSummary {
  id: string;
  name: string;
  cue_count: number;
  created_at: string;
  updated_at: string;
}

export interface CueSummary {
  id: string;
  sequence_id: string;
  cue_number: number;
  name: string;
  fade_seconds: number;
  delay_seconds: number;
  created_at: string;
}

export interface SequencePlaybackState {
  sequence_id: string;
  current_cue_number: number | null;
  paused: boolean;
}

export interface CueSequenceDocument {
  sequence: { id: string; name: string; created_at: string; updated_at: string };
  cues: CueSummary[];
  playback: SequencePlaybackState | null;
}


export interface ShowSequenceFile {
  sequence: { id: string; name: string; created_at: string; updated_at: string };
  cues: Array<{
    id: string; sequence_id: string; cue_number: number; name: string;
    fade_seconds: number; delay_seconds: number; created_at: string; values: Record<string, Array<number | null>>;
  }>;
}

export interface ShowFile {
  format: "kavora-show";
  version: 1;
  exported_at: string;
  fixtures: Fixture[];
  grid_positions?: GridPosition[];
  scenes: Array<Scene & { values: Record<string, number[]> }>;
  groups: FixtureGroup[];
  sequences: ShowSequenceFile[];
  presets?: Preset[];
}


export interface GridPosition { fixture_id: string; x: number; y: number; z: number; }


export type PresetFamily = "dimmer" | "position" | "color" | "beam" | "focus" | "all";
export interface Preset {
  id: string;
  name: string;
  family: PresetFamily;
  created_at: string;
  updated_at: string;
  values: Record<string, Record<string, number>>;
}
