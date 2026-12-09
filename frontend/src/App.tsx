import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity, AlertTriangle, AudioLines, CircleHelp, Lightbulb, Plus,
  Power, Radio, RefreshCw, Save, SlidersHorizontal, Trash2, Zap
} from "lucide-react";
import { api } from "./api";
import type { EngineStatus, Fixture, FixtureChannel, Scene } from "./types";

const emptyChannel = (index: number): FixtureChannel => ({
  name: ["Dimmer", "Red", "Green", "Blue"][index] ?? `Channel ${index + 1}`,
  attribute: (["dimmer", "red", "green", "blue"][index] ?? "other") as FixtureChannel["attribute"],
  value: 0
});

function App() {
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [fixtures, setFixtures] = useState<Fixture[]>([]);
  const [scenes, setScenes] = useState<Scene[]>([]);
  const [selectedId, setSelectedId] = useState<string>("");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [sceneName, setSceneName] = useState("");
  const [fade, setFade] = useState(2);
  const [master, setMaster] = useState(100);

  const selected = useMemo(() => fixtures.find(f => f.id === selectedId) ?? fixtures[0], [fixtures, selectedId]);

  const refresh = useCallback(async () => {
    try {
      const [nextStatus, nextFixtures, nextScenes] = await Promise.all([
        api.status(), api.fixtures(), api.scenes()
      ]);
      setStatus(nextStatus);
      setFixtures(nextFixtures);
      setScenes(nextScenes);
      setMaster(Math.round(nextStatus.master * 100));
      setSelectedId(current => nextFixtures.some(f => f.id === current) ? current : (nextFixtures[0]?.id ?? ""));
      setError("");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not reach the lighting engine.");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), 2500);
    return () => window.clearInterval(timer);
  }, [refresh]);

  async function run(action: () => Promise<unknown>) {
    setBusy(true);
    setError("");
    try { await action(); await refresh(); }
    catch (e) { setError(e instanceof Error ? e.message : "The operation failed."); }
    finally { setBusy(false); }
  }

  async function addFixture() {
    const count = fixtures.length;
    const input = {
      name: `LED PAR ${count + 1}`,
      universe: 1,
      address: Math.min(1 + count * 4, 509),
      channels: [0, 1, 2, 3].map(emptyChannel)
    };
    await run(async () => {
      const created = await api.createFixture(input);
      setSelectedId(created.id);
    });
  }

  async function updateChannel(fixture: Fixture, index: number, value: number) {
    setFixtures(current => current.map(item => item.id === fixture.id
      ? { ...item, channels: item.channels.map((channel, i) => i === index ? { ...channel, value } : channel) }
      : item));
    try {
      await api.setChannel(fixture.id, index, value);
      setError("");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not update channel.");
      void refresh();
    }
  }

  async function recordScene() {
    if (!sceneName.trim()) return;
    await run(async () => {
      await api.recordScene(sceneName.trim());
      setSceneName("");
    });
  }

  async function changeMaster(value: number) {
    setMaster(value);
    try {
      const next = await api.setMaster(value / 100);
      setStatus(next);
    } catch (e) { setError(e instanceof Error ? e.message : "Master update failed."); }
  }

  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand"><div className="brand-mark"><AudioLines size={21}/></div><div><strong>CHURCH DMX</strong><span>LIGHTING CONTROL</span></div></div>
        <div className="side-label">CONTROL</div>
        <button className="nav-item active"><SlidersHorizontal size={17}/> Live control</button>
        <button className="nav-item" onClick={() => document.getElementById("fixture-panel")?.scrollIntoView({ behavior: "smooth" })}><Lightbulb size={17}/> Fixtures & patch</button>
        <button className="nav-item" onClick={() => document.getElementById("scenes-panel")?.scrollIntoView({ behavior: "smooth" })}><Zap size={17}/> Scenes</button>
        <div className="sidebar-bottom"><div className="transport-chip"><span className="live-dot"/><span>SIMULATOR OUTPUT</span></div><p>Hardware output is disabled until your USB interface is identified.</p></div>
      </aside>

      <section className="workspace">
        <header className="topbar">
          <div><div className="eyebrow">LIGHTING DESK / OVERVIEW</div><h1>Live control</h1></div>
          <div className="top-actions">
            <div className={status ? "connection online" : "connection offline"}><span className="live-dot"/>{status ? "Engine online" : "Engine offline"}</div>
            <button className="icon-button" title="Refresh status" onClick={() => void refresh()}><RefreshCw size={17}/></button>
          </div>
        </header>

        {error && <div className="error-banner"><AlertTriangle size={17}/><span>{error}</span><button onClick={() => setError("")}>Dismiss</button></div>}

        <div className="content">
          <section className="hero-panel">
            <div className="hero-copy"><div className="eyebrow">OUTPUT STATUS</div><h2>{status ? "Your lighting engine is ready." : "Waiting for lighting engine"}</h2><p>{status ? "Control fixtures, record lighting looks and recall scenes from this desk." : "Start the Rust backend to connect this control surface."}</p></div>
            <div className="hero-icon"><Radio size={34}/><span className="pulse-ring"/></div>
            <div className="hero-stats">
              <div><span>FIXTURES</span><strong>{status?.fixture_count ?? "—"}</strong></div>
              <div><span>UNIVERSES</span><strong>{status?.universe_count ?? "—"}</strong></div>
              <div><span>TRANSPORT</span><strong className="small-stat">{status?.transport ?? "Offline"}</strong></div>
            </div>
          </section>

          <section className="master-row">
            <div className="master-card">
              <div className="section-heading"><div><span className="eyebrow">GLOBAL CONTROL</span><h3>Grand master</h3></div><strong className="value-readout">{master}%</strong></div>
              <input aria-label="Grand master" type="range" min="0" max="100" value={master} onChange={e => void changeMaster(Number(e.target.value))}/>
              <div className="range-labels"><span>0%</span><span>100%</span></div>
            </div>
            <button className={status?.blackout ? "blackout-card engaged" : "blackout-card"} disabled={!status || busy} onClick={() => void run(() => api.blackout(!status?.blackout))}>
              <Power size={22}/><span>{status?.blackout ? "BLACKOUT ACTIVE" : "BLACKOUT"}</span><small>{status?.blackout ? "Click to restore dimmer output" : "Set patched dimmer channels to zero"}</small>
            </button>
          </section>

          <section className="panel" id="fixture-panel">
            <div className="panel-header"><div><span className="eyebrow">PATCH & CONTROL</span><h3>Fixtures</h3></div><button className="primary-button" disabled={busy} onClick={() => void addFixture()}><Plus size={16}/> Add fixture</button></div>
            {loading ? <div className="empty-state">Loading fixtures…</div> : fixtures.length === 0 ? <div className="empty-state"><Lightbulb size={25}/><strong>No fixtures patched yet</strong><span>Add a fixture to begin testing in simulator mode.</span></div> : (
              <div className="fixture-layout">
                <div className="fixture-list">{fixtures.map(fixture => <button key={fixture.id} className={selected?.id === fixture.id ? "fixture-item selected" : "fixture-item"} onClick={() => setSelectedId(fixture.id)}><span className="fixture-avatar"><Lightbulb size={17}/></span><span className="fixture-meta"><strong>{fixture.name}</strong><small>U{fixture.universe} · Address {fixture.address} · {fixture.channels.length} ch</small></span></button>)}</div>
                {selected && <div className="fixture-editor">
                  <div className="fixture-title"><div><h4>{selected.name}</h4><span>Universe {selected.universe} · Start address {selected.address}</span></div><button className="icon-button danger" title="Delete fixture" onClick={() => void run(() => api.deleteFixture(selected.id))}><Trash2 size={16}/></button></div>
                  {selected.channels.map((channel, index) => <div className="channel-control" key={index}><div className="channel-top"><span>{String(index + 1).padStart(2, "0")} · {channel.name}</span><strong>{channel.value}</strong></div><input aria-label={channel.name} type="range" min="0" max="255" value={channel.value} onChange={e => void updateChannel(selected, index, Number(e.target.value))}/><div className="range-labels"><span>0</span><span>255</span></div></div>)}
                </div>}
              </div>
            )}
          </section>

          <section className="panel" id="scenes-panel">
            <div className="panel-header"><div><span className="eyebrow">RECALLABLE LOOKS</span><h3>Scenes</h3></div><div className="fade-control"><label htmlFor="fade">Fade</label><input id="fade" type="number" min="0" max="60" step="0.5" value={fade} onChange={e => setFade(Math.max(0, Math.min(60, Number(e.target.value))))}/><span>sec</span></div></div>
            <div className="record-row"><input value={sceneName} onChange={e => setSceneName(e.target.value)} placeholder="Name this lighting look…" maxLength={64}/><button className="primary-button" disabled={busy || !sceneName.trim() || fixtures.length === 0} onClick={() => void recordScene()}><Save size={16}/> Record scene</button></div>
            {scenes.length === 0 ? <div className="empty-state compact">No scenes recorded. Set your fixture values and save your first look.</div> : <div className="scene-grid">{scenes.map(scene => <div className="scene-card" key={scene.id}><div className="scene-symbol"><Zap size={18}/></div><div className="scene-info"><strong>{scene.name}</strong><small>{new Date(scene.created_at).toLocaleString()}</small></div><button className="recall-button" disabled={busy} onClick={() => void run(() => api.recallScene(scene.id, fade))}>GO <span>→</span></button></div>)}</div>}
          </section>

          <footer className="footer-note"><Activity size={15}/><span>Local simulator mode · No physical DMX signal is being transmitted</span><span className="footer-spacer"/><CircleHelp size={15}/><span>V1 foundation</span></footer>
        </div>
      </section>
    </main>
  );
}

export default App;
