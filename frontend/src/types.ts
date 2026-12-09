export type ChannelAttribute =
  | "dimmer" | "red" | "green" | "blue" | "white"
  | "pan" | "tilt" | "shutter" | "other";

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
  blackout: boolean;
  master: number;
  fixture_count: number;
  universe_count: number;
}

export interface UniverseSnapshot {
  universe: number;
  values: number[];
}
