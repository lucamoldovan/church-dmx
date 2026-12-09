import type { EngineStatus, Fixture, FixtureChannel, Scene } from "./types";

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers);
  headers.set("Content-Type", "application/json");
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
  fixtures: () => request<Fixture[]>("/api/fixtures"),
  createFixture: (input: Omit<Fixture, "id">) =>
    request<Fixture>("/api/fixtures", { method: "POST", body: JSON.stringify(input) }),
  updateFixture: (id: string, input: Omit<Fixture, "id">) =>
    request<Fixture>(`/api/fixtures/${id}`, { method: "PUT", body: JSON.stringify(input) }),
  deleteFixture: (id: string) =>
    request<void>(`/api/fixtures/${id}`, { method: "DELETE" }),
  setChannel: (id: string, index: number, value: number) =>
    request<Fixture>(`/api/fixtures/${id}/channels/${index}`, {
      method: "PUT", body: JSON.stringify({ value })
    }),
  scenes: () => request<Scene[]>("/api/scenes"),
  recordScene: (name: string) =>
    request<Scene>("/api/scenes", { method: "POST", body: JSON.stringify({ name }) }),
  recallScene: (id: string, fade_seconds: number) =>
    request<void>(`/api/scenes/${id}/recall`, {
      method: "POST", body: JSON.stringify({ fade_seconds })
    }),
  setMaster: (master: number) =>
    request<EngineStatus>("/api/master", { method: "PUT", body: JSON.stringify({ master }) }),
  blackout: (enabled: boolean) =>
    request<EngineStatus>("/api/blackout", { method: "PUT", body: JSON.stringify({ enabled }) })
};

export type { FixtureChannel };
