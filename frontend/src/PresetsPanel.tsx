import { useEffect, useMemo, useState } from "react";
import { BookmarkPlus, Save, Trash2, WandSparkles } from "lucide-react";
import { api } from "./api";
import type { Fixture, Preset, PresetFamily } from "./types";

type Props = { fixtures: Fixture[]; selectedIds: string[]; onApplied: () => void };
const families: { value: PresetFamily; label: string }[] = [
  { value: "dimmer", label: "DIMMER" }, { value: "position", label: "POSITION" },
  { value: "color", label: "COLOR" }, { value: "beam", label: "BEAM" },
  { value: "focus", label: "FOCUS" }, { value: "all", label: "ALL ATTRIBUTES" }
];

export function PresetsPanel({ fixtures, selectedIds, onApplied }: Props) {
  const [presets, setPresets] = useState<Preset[]>([]);
  const [selectedPresetId, setSelectedPresetId] = useState("");
  const [name, setName] = useState("");
  const [family, setFamily] = useState<PresetFamily>("color");
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState("PRESET POOL READY");
  const [search, setSearch] = useState("");
  const selectedFixtures = useMemo(() => fixtures.filter(fixture => selectedIds.includes(fixture.id)), [fixtures, selectedIds]);
  const selectedPreset = presets.find(preset => preset.id === selectedPresetId) ?? null;
  const visiblePresets = useMemo(() => presets.filter(preset => preset.name.toLowerCase().includes(search.toLowerCase()) || preset.family.includes(search.toLowerCase())), [presets, search]);

  async function refresh(preferredId?: string) {
    const next = await api.presets();
    const selected = next.find(preset => preset.id === preferredId)
      ?? next.find(preset => preset.id === selectedPresetId)
      ?? next[0]
      ?? null;
    setPresets(next);
    setSelectedPresetId(selected?.id ?? "");
    setName(selected?.name ?? "");
    setFamily(selected?.family ?? "color");
  }
  useEffect(() => { void refresh().catch(error => setFeedback(error instanceof Error ? error.message : "PRESET LOAD FAILED")); }, []);

  function captureValues() {
    return Object.fromEntries(selectedFixtures.map(fixture => {
      const values = Object.fromEntries(fixture.channels
         .filter(channel => !["shutter", "control"].includes(channel.attribute) && (family === "all" || (
          family === "dimmer" ? ["dimmer", "intensity"].includes(channel.attribute) :
          family === "position" ? ["pan", "pan_fine", "tilt", "tilt_fine"].includes(channel.attribute) :
          family === "color" ? ["red", "green", "blue", "white", "amber", "uv", "cyan", "magenta", "lime", "warm_white", "cold_white", "color_wheel"].includes(channel.attribute) :
          family === "beam" ? ["gobo", "prism", "iris", "zoom"].includes(channel.attribute) :
          channel.attribute === "focus"
        ))).map(channel => [channel.attribute, channel.value]));
      return [fixture.id, values];
    }).filter(([, values]) => Object.keys(values as object).length > 0));
  }

  async function store(overwrite = false) {
    if (!name.trim() || !selectedFixtures.length) return;
    setBusy(true);
    try {
      const values = captureValues();
      if (!Object.keys(values).length) throw new Error("Selected fixtures do not expose attributes in this preset family.");
      const input = { name: name.trim(), family, values };
      const saved = overwrite && selectedPreset ? await api.updatePreset(selectedPreset.id, input) : await api.createPreset(input);
      await refresh(saved.id);
      setFeedback(`${overwrite ? "UPDATED" : "STORED"} · ${saved.name.toUpperCase()} · ${Object.keys(values).length} FIXTURES`);
    } catch (error) { setFeedback(error instanceof Error ? error.message : "PRESET STORE FAILED"); }
    finally { setBusy(false); }
  }

  async function apply() {
    if (!selectedPreset || !selectedIds.length) return;
    setBusy(true);
    try {
      await api.clearProgrammer();
      await api.applyPreset(selectedPreset.id, selectedIds);
      setFeedback(`APPLIED · ${selectedPreset.name.toUpperCase()} · ${selectedIds.length} TARGETS`);
      onApplied();
    } catch (error) { setFeedback(error instanceof Error ? error.message : "PRESET APPLY FAILED"); }
    finally { setBusy(false); }
  }

  async function remove() {
    if (!selectedPreset || !window.confirm(`Delete preset “${selectedPreset.name}”? This cannot be undone.`)) return;
    setBusy(true);
    try { await api.deletePreset(selectedPreset.id); await refresh(); setFeedback("PRESET DELETED"); }
    catch (error) { setFeedback(error instanceof Error ? error.message : "PRESET DELETE FAILED"); }
    finally { setBusy(false); }
  }

  return <section className="panel presets-panel" id="presets-panel">
    <div className="panel-header">
      <div><span className="eyebrow">ATTRIBUTE PALETTES · PERSISTENT POOL</span><h3>Presets</h3></div>
      <span className="eyebrow">{presets.length} STORED</span>
    </div>
    <div className="preset-workbench">
      <div className="preset-pool">
        <div className="preset-pool-heading"><strong>PRESET POOL</strong><small>{presets.length} SAVED</small></div>
        <input className="preset-search" value={search} onChange={event => setSearch(event.target.value)} placeholder="Search presets…"/>
        {visiblePresets.length ? visiblePresets.map((preset, index) => <button key={preset.id}
          className={selectedPresetId === preset.id ? "preset-slot active" : "preset-slot"}
          onClick={() => { setSelectedPresetId(preset.id); setName(preset.name); setFamily(preset.family); }}>
          <span>{String(index + 1).padStart(2, "0")}</span><strong>{preset.name}</strong><small>{preset.family.toUpperCase()}</small>
        </button>) : <div className="preset-empty">{presets.length ? "NO MATCHING PRESETS" : "NO PRESETS STORED"}</div>}
      </div>
      <div className="preset-editor">
        <div className="preset-editor-head"><div><strong>{selectedPreset ? selectedPreset.name : "NEW PRESET"}</strong><small>{selectedPreset ? `UPDATED ${new Date(selectedPreset.updated_at).toLocaleString()}` : "CAPTURE SELECTED FIXTURE VALUES"}</small></div><span>{selectedFixtures.length} SELECTED FIXTURES</span></div>
        <div className="preset-form-row">
          <label>NAME<input value={name} onChange={event => setName(event.target.value)} maxLength={64} placeholder="e.g. Warm front wash"/></label>
          <label>ATTRIBUTE FAMILY<select value={family} onChange={event => setFamily(event.target.value as PresetFamily)}>{families.map(item => <option key={item.value} value={item.value}>{item.label}</option>)}</select></label>
        </div>
        <div className="preset-actions">
          <button className="primary-button" disabled={busy || !name.trim() || !selectedFixtures.length} onClick={() => void store(false)}><BookmarkPlus size={14}/> Store new</button>
          <button className="secondary-button" disabled={busy || !selectedPreset || !selectedFixtures.length} onClick={() => void store(true)}><Save size={14}/> Update from selection</button>
          <button className="secondary-button preset-apply" disabled={busy || !selectedPreset || !selectedIds.length} onClick={() => void apply()}><WandSparkles size={14}/> Apply to selection</button>
          <button className="icon-button danger" disabled={busy || !selectedPreset} title="Delete preset" onClick={() => void remove()}><Trash2 size={14}/></button>
        </div>
        <div className="preset-foot"><span>{feedback}</span><span>VALUES ARE MATCHED BY ATTRIBUTE, NOT CHANNEL ADDRESS</span></div>
        {selectedPreset && <div className="preset-inspector">
          {Object.entries(selectedPreset.values).map(([fixtureId, values]) => <div key={fixtureId}><strong>{fixtures.find(fixture => fixture.id === fixtureId)?.name ?? fixtureId}</strong>{Object.entries(values).map(([attribute, value]) => <span key={attribute}>{attribute.toUpperCase()} <b>{value}</b></span>)}</div>)}
        </div>}
      </div>
    </div>
  </section>;
}
