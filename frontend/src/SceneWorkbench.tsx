import { useEffect, useMemo, useRef, useState } from "react";
import { Copy, Play, RotateCcw, Save, Trash2, Zap } from "lucide-react";
import { api } from "./api";
import type { Fixture, FixtureGroup, Scene } from "./types";

interface Props {
  fixtures: Fixture[];
  scenes: Scene[];
  groups: FixtureGroup[];
  selectedIds: string[];
  onSelectionChange: (ids: string[]) => void;
  onRefresh: () => void;
  fadeSeconds: number;
  onFadeChange: (value: number) => void;
  busy: boolean;
  onRecord: (name: string) => void;
  onDelete: (scene: Scene) => void;
}
const groups = [
  { id: "intensity", label: "INTENSITY", attrs: ["dimmer", "intensity"] },
  { id: "color", label: "COLOR", attrs: ["red", "green", "blue", "white", "amber", "uv", "cyan", "magenta", "lime", "warm_white", "cold_white"] },
  { id: "position", label: "POSITION", attrs: ["pan", "pan_fine", "tilt", "tilt_fine"] },
  { id: "beam", label: "BEAM", attrs: ["shutter", "gobo", "prism", "focus", "zoom", "iris", "color_wheel"] }
];
export function SceneWorkbench({ fixtures, scenes, groups: fixtureGroups, selectedIds, onSelectionChange, onRefresh, fadeSeconds, onFadeChange, busy, onRecord, onDelete }: Props) {
  const [name, setName] = useState("");
  const [activeScene, setActiveScene] = useState("");
  const [filter, setFilter] = useState("all");
  const [groupSelection, setGroupSelection] = useState("selected");
  const [message, setMessage] = useState("READY · PROGRAMMER ACTIVE");
  const [pending, setPending] = useState<string[]>([]);
  const [draftValues, setDraftValues] = useState<Record<string, number>>({});
  const draftRef = useRef<Record<string, number>>({});
  const selected = useMemo(() => fixtures.filter(f => selectedIds.includes(f.id)), [fixtures, selectedIds]);
  const selectedScene = scenes.find(scene => scene.id === activeScene) ?? null;
  const visible = filter === "all" ? fixtures : fixtures.filter(f => f.channels.some(c => groups.find(g => g.id === filter)?.attrs.includes(c.attribute)));
  useEffect(() => {
    if (!activeScene && scenes[0]) { setActiveScene(scenes[0].id); setName(scenes[0].name); }
    else if (activeScene && !scenes.some(scene => scene.id === activeScene)) { setActiveScene(scenes[0]?.id ?? ""); setName(scenes[0]?.name ?? ""); }
  }, [scenes, activeScene]);
  useEffect(() => {
    const next: Record<string, number> = {};
    fixtures.forEach(fixture => fixture.channels.forEach((channel, index) => {
      next[`${fixture.id}:${index}`] = channel.value;
    }));
    draftRef.current = next;
    setDraftValues(next);
  }, [fixtures]);
  function changeDraft(fixture: Fixture, index: number, value: number) {
    const key = `${fixture.id}:${index}`;
    draftRef.current = { ...draftRef.current, [key]: value };
    setDraftValues(draftRef.current);
  }
  async function commitChannel(fixture: Fixture, index: number) {
    const key = `${fixture.id}:${index}`;
    const value = draftRef.current[key] ?? fixture.channels[index].value;
    if (value === fixture.channels[index].value) return;
    setPending(current => current.includes(key) ? current : [...current, key]);
    try {
      await api.setChannel(fixture.id, index, value);
      setMessage(`LIVE · ${fixture.name} / ${fixture.channels[index].name} · ${value}/255`);
      onRefresh();
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "CHANNEL UPDATE FAILED");
    } finally { setPending(current => current.filter(item => item !== key)); }
  }
  async function updateSelectedScene() {
    if (!selectedScene || !name.trim()) return;
    try {
      await api.updateScene(selectedScene.id, name.trim(), selectedIds);
      setMessage(`UPDATED · ${name.trim()} · ${selectedIds.length || fixtures.length} FIXTURES`);
      onRefresh();
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "SCENE UPDATE FAILED");
    }
  }
  async function clearProgrammer() {
    try {
      await api.clearProgrammer();
      setMessage("PROGRAMMER CLEARED · PLAYBACK LAYERS VISIBLE");
      onRefresh();
    } catch (error) { setMessage(error instanceof Error ? error.message : "PROGRAMMER CLEAR FAILED"); }
  }
  async function recall(scene: Scene) {
    setActiveScene(scene.id);
    try {
      await api.clearProgrammer();
      await api.recallScene(scene.id, fadeSeconds);
      setMessage(`GO · ${scene.name} · FADE ${fadeSeconds.toFixed(1)}s`);
      onRefresh();
    } catch (error) { setMessage(error instanceof Error ? error.message : "SCENE RECALL FAILED"); }
  }
  function toggleFixture(id: string) {
    setGroupSelection("selected");
    onSelectionChange(selectedIds.includes(id) ? selectedIds.filter(item => item !== id) : [...selectedIds, id]);
  }
  function selectGroup(value: string) {
    setGroupSelection(value);
    if (value === "all") onSelectionChange(fixtures.map(fixture => fixture.id));
    else if (value === "selected") return;
    else onSelectionChange(fixtureGroups.find(group => group.id === value)?.fixture_ids ?? []);
  }
  return <section className="scene-workbench">
    <div className="sw-toolbar">
      <div className="sw-product"><span className="sw-mark">K</span><div><strong>SCENE WORKBENCH</strong><small>PROGRAMMER / LOOKS / LIVE CONTROL</small></div></div>
      <div className="sw-toolbar-center"><i/> {fixtures.length} FIXTURES <b>·</b> {scenes.length} SCENES <b>·</b> {selected.length} SELECTED</div>
      <label className="sw-fade">FADE <input type="number" min="0" max="60" step="0.5" value={fadeSeconds} onChange={e => onFadeChange(Math.max(0, Math.min(60, Number(e.target.value))))}/> <span>SEC</span></label>
    </div>
    <div className="sw-layout">
      <aside className="sw-scene-pool">
        <div className="sw-section-head"><div><small>SHOW LIBRARY</small><strong>SCENE POOL</strong></div><span>{String(scenes.length).padStart(2,"0")}</span></div>
        <div className="sw-record">
          <input value={name} onChange={e => setName(e.target.value)} placeholder="New scene name…" maxLength={64}/>
          <button disabled={busy || !name.trim() || !fixtures.length} onClick={() => { onRecord(name.trim()); setName(""); }}><Save size={13}/> STORE NEW</button>
          <button className="sw-update-button" disabled={busy || !selectedScene || !name.trim() || !selected.length} onClick={() => void updateSelectedScene()}><Save size={13}/> UPDATE SELECTED</button>
        </div>
        <div className="sw-scene-list">
          {scenes.map((scene, i) => <div key={scene.id} className={activeScene === scene.id ? "sw-scene active" : "sw-scene"}>
            <button className="sw-scene-select" onClick={() => { setActiveScene(scene.id); setName(scene.name); }}><span className="sw-scene-index">{String(i+1).padStart(2,"0")}</span><span className="sw-scene-name"><strong>{scene.name}</strong><small>{new Date(scene.created_at).toLocaleDateString()}</small></span></button>
            <button className="sw-scene-go" title={`Recall ${scene.name}`} disabled={busy} onClick={() => void recall(scene)}><Play size={13}/></button>
            <button className="sw-scene-delete" title="Delete scene" onClick={() => onDelete(scene)}><Trash2 size={12}/></button>
          </div>)}
          {!scenes.length && <div className="sw-empty">NO SCENES STORED<br/>Build a look with the faders and store it here.</div>}
        </div>
        <div className="sw-pool-foot"><Zap size={12}/> SELECT A LOOK · PRESS GO TO RECALL</div>
      </aside>
      <main className="sw-editor">
        <div className="sw-editor-head"><div><small>LIVE PROGRAMMER</small><strong>{selectedScene ? `Editing: ${selectedScene.name}` : "Fixture faders"}</strong><span>Build a look with the faders, then store a new scene or update the selected one.</span></div><div className="sw-editor-tools">
          <select value={filter} onChange={e => setFilter(e.target.value)}><option value="all">ALL ATTRIBUTES</option>{groups.map(g => <option key={g.id} value={g.id}>{g.label}</option>)}</select>
          <label className="sw-group-select">GROUP <select value={groupSelection} onChange={event => selectGroup(event.target.value)}><option value="all">All fixtures</option><option value="selected">Current selection</option>{fixtureGroups.map(group => <option key={group.id} value={group.id}>{group.name}</option>)}</select></label><button onClick={() => { setGroupSelection("all"); onSelectionChange(fixtures.map(f => f.id)); }}>ALL</button><button onClick={() => { setGroupSelection("selected"); onSelectionChange([]); }}>CLEAR</button><button onClick={() => void clearProgrammer()} disabled={busy}><RotateCcw size={12}/> CLEAR PROGRAMMER</button>
        </div></div>
        <div className="sw-fixture-tabs">{visible.map(f => <button key={f.id} className={selectedIds.includes(f.id) ? "selected" : ""} onClick={() => toggleFixture(f.id)}><i/>{f.name}<small>U{f.universe} · {f.address}</small></button>)}</div>
        <div className="sw-fader-area">
          {!selected.length ? <div className="sw-no-selection">SELECT FIXTURES TO OPEN THEIR FADER BANK</div> : selected.map(fixture => <section className="sw-fixture-bank" key={fixture.id}>
            <div className="sw-bank-head"><div><strong>{fixture.name}</strong><small>UNIVERSE {fixture.universe} <b>·</b> ADDRESS {fixture.address} <b>·</b> {fixture.channels.length} CHANNELS</small></div><span>LIVE</span></div>
            <div className="sw-faders">{fixture.channels.map((channel, index) => {
              const color = channel.attribute === "red" ? "red" : channel.attribute === "green" ? "green" : channel.attribute === "blue" ? "blue" : channel.attribute === "dimmer" || channel.attribute === "intensity" ? "gold" : "neutral";
              return <div className="sw-fader" key={index}>
                <div className="sw-fader-value">{draftValues[fixture.id + ":" + index] ?? channel.value}</div>
                <div className={`sw-fader-track ${color}`}><input aria-label={`${fixture.name} ${channel.name}`} type="range" min="0" max="255" value={draftValues[fixture.id + ":" + index] ?? channel.value} disabled={pending.includes(fixture.id + ":" + index)} onChange={e => changeDraft(fixture,index,Number(e.target.value))} onPointerUp={() => void commitChannel(fixture,index)} onKeyUp={() => void commitChannel(fixture,index)}/></div>
                <strong>{channel.name}</strong><small>CH {String(fixture.address + index).padStart(3,"0")}</small>
              </div>;
            })}</div>
          </section>)}
        </div>
        <div className="sw-status"><span>{message}</span><span>DMX VALUES 0–255 <b>·</b> GRAND MASTER IN TOP BAR</span></div>
      </main>
      <aside className="sw-inspector">
        <div className="sw-section-head"><div><small>SCENE EDITOR</small><strong>STORE SCOPE</strong></div><Copy size={14}/></div>
        <div className="sw-inspector-block"><span>SELECTED FIXTURES</span><strong>{selected.length} / {fixtures.length}</strong><small>{selected.length ? selected.map(f => f.name).join(" · ") : "No fixture selected"}</small></div>
        <div className="sw-inspector-block"><span>SCENE RECALL TIME</span><strong>{fadeSeconds.toFixed(1)} <small>SECONDS</small></strong><input type="range" min="0" max="15" step="0.5" value={Math.min(fadeSeconds,15)} onChange={e => onFadeChange(Number(e.target.value))}/></div>
        <div className="sw-inspector-block"><span>ACTIVE LOOK</span><strong>{scenes.find(s => s.id === activeScene)?.name ?? "LIVE PROGRAMMER"}</strong><small>Store the current output as a new scene, then recall it from the pool.</small></div>
        <div className="sw-quick-actions"><button onClick={() => { setGroupSelection("selected"); onSelectionChange(fixtures.filter(f => f.channels.some(c => c.attribute === "dimmer" || c.attribute === "intensity")).map(f => f.id)); }}>DIMMERS</button><button onClick={() => { setGroupSelection("selected"); onSelectionChange(fixtures.filter(f => f.channels.some(c => ["red","green","blue","white"].includes(c.attribute))).map(f => f.id)); }}>COLOR FIXTURES</button><button onClick={() => { setGroupSelection("selected"); onSelectionChange([]); }}>DESELECT ALL</button></div>
        <div className="sw-inspector-note">SCENE DATA IS CAPTURED FROM THE LIVE PROGRAMMER AT STORE TIME.</div>
      </aside>
    </div>
  </section>;
}
