import type { DashboardSnapshot, EffectSummary, EngineStatus, Fixture, FixtureGroup, Scene, UniverseSnapshot } from "./types";

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers);
  if (init?.body) headers.set("Content-Type", "application/json");
  const response = await fetch(path, { ...init, headers });
  if (!response.ok) {
    const message = await response.text();
    throw new Error(message || `Request failed (${response.status})`);
  }
  if (response.status === 204 || response.status === 202) return undefined as T;
  return response.json() as Promise<T>;
}

export const api = {
  status: () => request<EngineStatus>("/api/health"),
  snapshot: () => request<DashboardSnapshot>("/api/snapshot"),
  fixtures: () => request<Fixture[]>("/api/fixtures"),
  importPatch: (fixtures: Omit<Fixture, "id">[]) =>
    request<Fixture[]>("/api/fixtures/import", { method: "POST", body: JSON.stringify({ fixtures }) }),
  groups: () => request<FixtureGroup[]>("/api/groups"),
  createGroup: (name: string, fixture_ids: string[]) =>
    request<FixtureGroup>("/api/groups", { method: "POST", body: JSON.stringify({ name, fixture_ids }) }),
  updateGroup: (id: string, name: string, fixture_ids: string[]) =>
    request<FixtureGroup>(`/api/groups/${encodeURIComponent(id)}`, { method: "PUT", body: JSON.stringify({ name, fixture_ids }) }),
  deleteGroup: (id: string) =>
    request<void>(`/api/groups/${encodeURIComponent(id)}`, { method: "DELETE" }),
  universes: () => request<UniverseSnapshot[]>("/api/universes"),
  createFixture: (input: Omit<Fixture, "id">) =>
    request<Fixture>("/api/fixtures", { method: "POST", body: JSON.stringify(input) }),
  updateFixture: (id: string, input: Omit<Fixture, "id">) =>
    request<Fixture>(`/api/fixtures/${encodeURIComponent(id)}`, { method: "PUT", body: JSON.stringify(input) }),
  deleteFixture: (id: string) =>
    request<void>(`/api/fixtures/${encodeURIComponent(id)}`, { method: "DELETE" }),
  clearProgrammer: () => request<EngineStatus>("/api/programmer/clear", { method: "POST" }),
  effects: () => request<EffectSummary[]>("/api/effects"),
  startEffect: (input: {
    fixture_ids: string[];
    attribute: string;
    parameters: { waveform: string; speed_hz: number; size: number; center: number; phase_offset: number; phase_spread: number; duty_cycle: number; seed: number };
  }) => request<EffectSummary>("/api/effects", { method: "POST", body: JSON.stringify(input) }),
  stopEffect: (id: string) => request<void>(`/api/effects/${encodeURIComponent(id)}`, { method: "DELETE" }),
  setChannel: (id: string, index: number, value: number) =>
    request<Fixture>(`/api/fixtures/${encodeURIComponent(id)}/channels/${index}`, {
      method: "PUT", body: JSON.stringify({ value })
    }),
  scenes: () => request<Scene[]>("/api/scenes"),
  recordScene: (name: string) =>
    request<Scene>("/api/scenes", { method: "POST", body: JSON.stringify({ name }) }),
  deleteScene: (id: string) =>
    request<void>(`/api/scenes/${encodeURIComponent(id)}`, { method: "DELETE" }),
  recallScene: (id: string, fade_seconds: number) =>
    request<void>(`/api/scenes/${encodeURIComponent(id)}/recall`, {
      method: "POST", body: JSON.stringify({ fade_seconds })
    }),
  setMaster: (master: number) =>
    request<EngineStatus>("/api/master", { method: "PUT", body: JSON.stringify({ master }) }),
  blackout: (enabled: boolean) =>
    request<EngineStatus>("/api/blackout", { method: "PUT", body: JSON.stringify({ enabled }) })
};
