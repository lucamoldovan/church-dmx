import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Activity, AlertTriangle, CircleHelp, Download, Lightbulb, Plus,
  Power, Radio, Save, SlidersHorizontal, Trash2, Upload, Zap, X, Pencil
} from "lucide-react";
import { api } from "./api";
import { ProgrammerPanel } from "./ProgrammerPanel";
import { PlaybackDock } from "./PlaybackDock";
import { PresetsPanel } from "./PresetsPanel";
import { SimpleDesk } from "./SimpleDesk";
import { SceneWorkbench } from "./SceneWorkbench";
import { ConsoleNavigation, ConsoleTopBar, type ConsoleDestination } from "./ConsoleNavigation";
import type { CueSequenceDocument, CueSequenceSummary, EffectSummary, EffectWaveform, EngineStatus, Fixture, FixtureChannel, FixtureGroup, Scene, SequencePlaybackState, ShowFile, UniverseSnapshot } from "./types";

type ChannelAttribute = FixtureChannel["attribute"];
type FixtureDraft = Omit<Fixture, "id"> & { id?: string };

const attributes: { value: ChannelAttribute; label: string }[] = [
  { value: "dimmer", label: "Dimmer" }, { value: "intensity", label: "Intensity" },
  { value: "red", label: "Red" }, { value: "green", label: "Green" }, { value: "blue", label: "Blue" },
  { value: "white", label: "White" }, { value: "amber", label: "Amber" }, { value: "uv", label: "UV" },
  { value: "cyan", label: "Cyan" }, { value: "magenta", label: "Magenta" }, { value: "lime", label: "Lime" },
  { value: "warm_white", label: "Warm white" }, { value: "cold_white", label: "Cold white" },
  { value: "pan", label: "Pan (coarse)" }, { value: "pan_fine", label: "Pan (fine)" },
  { value: "tilt", label: "Tilt (coarse)" }, { value: "tilt_fine", label: "Tilt (fine)" },
  { value: "shutter", label: "Shutter / Strobe" }, { value: "gobo", label: "Gobo" },
  { value: "prism", label: "Prism" }, { value: "focus", label: "Focus" },
  { value: "zoom", label: "Zoom" }, { value: "iris", label: "Iris" },
  { value: "color_wheel", label: "Color wheel" }, { value: "control", label: "Control" },
  { value: "other", label: "Other / Discrete" }
];

const profiles: { name: string; channels: FixtureChannel[] }[] = [
  { name: "LED PAR · Dimmer + RGB (4ch)", channels: [
    { name: "Dimmer", attribute: "dimmer", value: 0 },
    { name: "Red", attribute: "red", value: 0 },
    { name: "Green", attribute: "green", value: 0 },
    { name: "Blue", attribute: "blue", value: 0 }
  ]},
  { name: "LED PAR · RGBW (5ch)", channels: [
    { name: "Dimmer", attribute: "dimmer", value: 0 },
    { name: "Red", attribute: "red", value: 0 },
    { name: "Green", attribute: "green", value: 0 },
    { name: "Blue", attribute: "blue", value: 0 },
    { name: "White", attribute: "white", value: 0 }
  ]},
  { name: "LED PAR · RGB (3ch)", channels: [
    { name: "Red", attribute: "red", value: 0 },
    { name: "Green", attribute: "green", value: 0 },
    { name: "Blue", attribute: "blue", value: 0 }
  ]},
  { name: "Single dimmer (1ch)", channels: [
    { name: "Dimmer", attribute: "dimmer", value: 0 }
  ]},
  { name: "Moving head · basic (8ch)", channels: [
    { name: "Pan", attribute: "pan", value: 0 },
    { name: "Tilt", attribute: "tilt", value: 0 },
    { name: "Red", attribute: "red", value: 0 },
    { name: "Green", attribute: "green", value: 0 },
    { name: "Blue", attribute: "blue", value: 0 },
    { name: "Shutter", attribute: "shutter", value: 0 },
    { name: "Dimmer", attribute: "dimmer", value: 0 },
    { name: "Control", attribute: "other", value: 0 }
  ]}
];

function blankDraft(count: number): FixtureDraft {
  return { name: `LED PAR ${count + 1}`, universe: 1, address: 1, channels: profiles[0].channels.map(c => ({ ...c })) };
}

function App() {
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [fixtures, setFixtures] = useState<Fixture[]>([]);
  const [scenes, setScenes] = useState<Scene[]>([]);
  const [universes, setUniverses] = useState<UniverseSnapshot[]>([]);
  const [selectedId, setSelectedId] = useState("");
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [sceneName, setSceneName] = useState("");
  const [fade, setFade] = useState(2);
  const [cueFade, setCueFade] = useState(2);
  const [master, setMaster] = useState(100);
  const [editor, setEditor] = useState<FixtureDraft | null>(null);
  const [profileName, setProfileName] = useState(profiles[0].name);
  const [activeTab, setActiveTab] = useState<"fixtures" | "universes">("fixtures");
  const [activeDestination, setActiveDestination] = useState<ConsoleDestination>("live");
  const [effects, setEffects] = useState<EffectSummary[]>([]);
  const [effectWaveform, setEffectWaveform] = useState<EffectWaveform>("sine");
  const [effectAttribute, setEffectAttribute] = useState<ChannelAttribute>("dimmer");
  const [effectSpeed, setEffectSpeed] = useState(0.5);
  const [effectSize, setEffectSize] = useState(0.5);
  const [effectCenter, setEffectCenter] = useState(0.5);
  const [effectPhase, setEffectPhase] = useState(0);
  const [effectSpread, setEffectSpread] = useState(0.5);
  const [effectDuty, setEffectDuty] = useState(0.5);
  const [groups, setGroups] = useState<FixtureGroup[]>([]);
  const [groupName, setGroupName] = useState("");
  const [groupFixtureIds, setGroupFixtureIds] = useState<string[]>([]);
  const [effectGroupId, setEffectGroupId] = useState("all");
  const [sequences, setSequences] = useState<CueSequenceSummary[]>([]);
  const [sequenceName, setSequenceName] = useState("");
  const [selectedSequenceId, setSelectedSequenceId] = useState("");
  const [sequenceDocument, setSequenceDocument] = useState<CueSequenceDocument | null>(null);
  const [sequencePlayback, setSequencePlayback] = useState<SequencePlaybackState | null>(null);
  const [sequenceLevel, setSequenceLevel] = useState(100);
  const [sequenceLevels, setSequenceLevels] = useState<Record<string, number>>({});
  const [sequenceFlash, setSequenceFlash] = useState(false);
  const flashSequenceIdRef = useRef("");
  const [cueName, setCueName] = useState("");
  const [editingCueId, setEditingCueId] = useState("");
  const [editingCueName, setEditingCueName] = useState("");
  const [editingCueFade, setEditingCueFade] = useState(2);
  const [editingCueDelay, setEditingCueDelay] = useState(0);
  const [cueDelay, setCueDelay] = useState(0);
  const [commandText, setCommandText] = useState("");
  const [commandFeedback, setCommandFeedback] = useState("READY — type HELP for available commands.");
  const [commandHistory, setCommandHistory] = useState<string[]>([]);


  const selected = useMemo(() => fixtures.find(f => f.id === selectedId) ?? fixtures[0], [fixtures, selectedId]);

  const refresh = useCallback(async () => {
    try {
      const snapshot = await api.snapshot();
      setStatus(snapshot.status);
      setFixtures(snapshot.fixtures);
      setScenes(snapshot.scenes);
      setUniverses(snapshot.universes);
      setEffects(snapshot.effects);
      setGroups(snapshot.groups);
      setSequences(snapshot.sequences);
      setSelectedSequenceId(current => snapshot.sequences.some(sequence => sequence.id === current) ? current : (snapshot.sequences[0]?.id ?? ""));
      setMaster(Math.round(snapshot.status.master * 100));
      setSelectedId(current => snapshot.fixtures.some(f => f.id === current) ? current : (snapshot.fixtures[0]?.id ?? ""));
      setSelectedIds(current => { const valid = current.filter(id => snapshot.fixtures.some(f => f.id === id)); return valid.length ? valid : (snapshot.fixtures[0] ? [snapshot.fixtures[0].id] : []); });
      setError("");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not reach the lighting engine.");
    } finally { setLoading(false); }
  }, []);

  useEffect(() => {
    let socket: WebSocket | null = null;
    let reconnectTimer = 0;
    let fallbackTimer = 0;
    let refreshTimer = 0;
    let retryDelay = 500;
    let stopped = false;

    const startFallback = () => {
      if (!fallbackTimer && !stopped) {
        fallbackTimer = window.setInterval(() => void refresh(), 2500);
      }
    };
    const stopFallback = () => {
      if (fallbackTimer) window.clearInterval(fallbackTimer);
      fallbackTimer = 0;
    };
    const queueRefresh = () => {
      if (refreshTimer) window.clearTimeout(refreshTimer);
      refreshTimer = window.setTimeout(() => {
        refreshTimer = 0;
        void refresh();
      }, 80);
    };
    const connect = () => {
      if (stopped) return;
      const protocol = window.location.protocol === "https:" ? "wss:" : "ws:";
      socket = new WebSocket(`${protocol}//${window.location.host}/ws`);
      socket.onopen = () => {
        retryDelay = 500;
        stopFallback();
        void refresh();
      };
      socket.onmessage = queueRefresh;
      socket.onerror = () => socket?.close();
      socket.onclose = () => {
        startFallback();
        if (!stopped) {
          reconnectTimer = window.setTimeout(connect, retryDelay);
          retryDelay = Math.min(retryDelay * 2, 10000);
        }
      };
    };

    void refresh();
    connect();
    return () => {
      stopped = true;
      stopFallback();
      window.clearTimeout(reconnectTimer);
      window.clearTimeout(refreshTimer);
      socket?.close();
    };
  }, [refresh]);

  useEffect(() => {
    if (!selectedSequenceId) {
      setSequenceDocument(null);
      setSequencePlayback(null);
      return;
    }
    let cancelled = false;
    api.sequence(selectedSequenceId).then(document => {
      if (cancelled) return;
      setSequenceDocument(document);
      setSequencePlayback(document.playback);
    }).catch(error => {
      if (!cancelled) setError(error instanceof Error ? error.message : "Could not load cue sequence.");
    });
    return () => { cancelled = true; };
  }, [selectedSequenceId]);

  async function run(action: () => Promise<unknown>) {
    setBusy(true); setError("");
    try { await action(); await refresh(); }
    catch (e) { setError(e instanceof Error ? e.message : "The operation failed."); }
    finally { setBusy(false); }
  }

  async function executeCommand(raw: string) {
    const line = raw.trim();
    if (!line) return;
    setCommandHistory(current => [line, ...current].slice(0, 5));
    setCommandText("");
    const [verb, ...parts] = line.split(/\s+/);
    const command = verb.toUpperCase();
    const argument = parts.join(" ").trim();

    if (command === "HELP") {
      setCommandFeedback("HELP · FIXTURE <name> · FULL · DIMMER <0–100> · CLEAR · SCENE <name> · GO · BACK · PAUSE · RESUME · STOP · BLACKOUT · STATUS");
      return;
    }
    if (command === "STATUS") {
      setCommandFeedback(`STATUS · ${status ? "ENGINE ONLINE" : "ENGINE OFFLINE"} · ${fixtures.length} FIXTURES · ${universes.length} UNIVERSES · ${status?.transport ?? "NO TRANSPORT"}`);
      return;
    }
    if (command === "FIXTURE") {
      if (!argument) { setCommandFeedback("ERROR · FIXTURE requires a fixture name."); return; }
      const match = fixtures.find(fixture => fixture.name.toLowerCase() === argument.toLowerCase())
        ?? fixtures.find(fixture => fixture.name.toLowerCase().includes(argument.toLowerCase()));
      if (!match) { setCommandFeedback(`NOT FOUND · No fixture matches "${argument}".`); return; }
      setSelectedId(match.id);
      setSelectedIds([match.id]);
      setActiveTab("fixtures");
      setCommandFeedback(`SELECTED · ${match.name} · U${match.universe} · ${match.address}`);
      return;
    }
    if (command === "FULL" || command === "DIMMER") {
      if (!selected) { setCommandFeedback("ERROR · No fixture selected."); return; }
      const channelIndex = selected.channels.findIndex(channel => channel.attribute === "dimmer" || channel.attribute === "intensity");
      if (channelIndex < 0) { setCommandFeedback("ERROR · Selected fixture has no dimmer attribute."); return; }
      const percent = command === "FULL" ? 100 : Number(argument);
      if (!Number.isFinite(percent) || percent < 0 || percent > 100) {
        setCommandFeedback("ERROR · DIMMER expects a value from 0 to 100.");
        return;
      }
      await run(async () => { await api.setChannel(selected.id, channelIndex, Math.round(percent * 2.55)); });
      setCommandFeedback(`OK · ${selected.name} DIMMER ${Math.round(percent)}%`);
      return;
    }
    if (command === "CLEAR") {
      await run(() => api.clearProgrammer());
      setCommandFeedback("OK · PROGRAMMER CLEARED");
      return;
    }
    if (command === "BLACKOUT") {
      if (!status) { setCommandFeedback("ERROR · Engine is offline."); return; }
      await run(() => api.blackout(!status.blackout));
      setCommandFeedback(status.blackout ? "OK · BLACKOUT RELEASED" : "WARNING · BLACKOUT ACTIVE");
      return;
    }
    if (command === "SCENE") {
      if (!argument) { setCommandFeedback("ERROR · SCENE requires a scene name."); return; }
      const scene = scenes.find(item => item.name.toLowerCase() === argument.toLowerCase())
        ?? scenes.find(item => item.name.toLowerCase().includes(argument.toLowerCase()));
      if (!scene) { setCommandFeedback(`NOT FOUND · No scene matches "${argument}".`); return; }
      await run(async () => { await api.clearProgrammer(); await api.recallScene(scene.id, fade); });
      setCommandFeedback(`OK · RECALLING SCENE ${scene.name}`);
      return;
    }
    if (["GO", "BACK", "PAUSE", "RESUME", "STOP"].includes(command)) {
      if (!selectedSequenceId) { setCommandFeedback("ERROR · No sequence selected."); return; }
      await transportSequence(command.toLowerCase() as "go" | "back" | "pause" | "resume" | "stop");
      setCommandFeedback(`OK · SEQUENCE ${command}`);
      return;
    }
    setCommandFeedback(`UNKNOWN COMMAND · "${command}". Type HELP for command list.`);
  }

  function startNewFixture() {
    const draft = blankDraft(fixtures.length);
    const used = fixtures.filter(f => f.universe === 1).map(f => f.address + f.channels.length);
    draft.address = used.length ? Math.min(Math.max(...used), 512) : 1;
    setProfileName(profiles[0].name);
    setEditor(draft);
  }

  function applyProfile(name: string) {
    const profile = profiles.find(p => p.name === name);
    if (!profile || !editor) return;
    setProfileName(name);
    setEditor({ ...editor, channels: profile.channels.map(c => ({ ...c })) });
  }

  function updateDraft<K extends keyof FixtureDraft>(key: K, value: FixtureDraft[K]) {
    setEditor(current => current ? { ...current, [key]: value } : current);
  }

  function updateDraftChannel(index: number, patch: Partial<FixtureChannel>) {
    setEditor(current => current ? {
      ...current,
      channels: current.channels.map((channel, i) => i === index ? { ...channel, ...patch } : channel)
    } : current);
  }

  async function saveFixture() {
    if (!editor) return;
    await run(async () => {
      const payload = { name: editor.name, universe: Number(editor.universe), address: Number(editor.address), channels: editor.channels };
      const saved = editor.id ? await api.updateFixture(editor.id, payload) : await api.createFixture(payload);
      setSelectedId(saved.id);
      setSelectedIds([saved.id]);
      setEditor(null);
    });
  }

  async function updateChannel(fixture: Fixture, index: number, value: number) {
    setFixtures(current => current.map(item => item.id === fixture.id
      ? { ...item, channels: item.channels.map((channel, i) => i === index ? { ...channel, value } : channel) } : item));
    try { await api.setChannel(fixture.id, index, value); setError(""); }
    catch (e) { setError(e instanceof Error ? e.message : "Could not update channel."); void refresh(); }
  }

  async function recordScene(name = sceneName) {
    if (!name.trim()) return;
    await run(async () => { await api.recordScene(name.trim(), selectedIds); setSceneName(""); });
  }

  async function exportShowFile() {
    try {
      const show = await api.exportShow();
      const blob = new Blob([JSON.stringify(show, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = `kavora-show-${new Date().toISOString().slice(0, 10)}.json`;
      anchor.click();
      URL.revokeObjectURL(url);
      setError("");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not export the show file.");
    }
  }

  async function importShowFile(file?: File) {
    if (!file) return;
    try {
      const show = JSON.parse(await file.text()) as ShowFile;
      if (show.format !== "kavora-show" || show.version !== 1 || !Array.isArray(show.fixtures)
        || !Array.isArray(show.scenes) || !Array.isArray(show.groups) || !Array.isArray(show.sequences)) {
        throw new Error("This is not a supported KAVORA show file.");
      }
      const confirmed = window.confirm("Import this show and replace the current patch, scenes, groups and cue sequences? Export a backup first if you need to keep the current show.");
      if (!confirmed) return;
      await run(() => api.importShow(show));
      const refreshed = await api.snapshot();
      const nextSequenceId = refreshed.sequences[0]?.id ?? "";
      setSelectedSequenceId(nextSequenceId);
      if (nextSequenceId) {
        const document = await api.sequence(nextSequenceId);
        setSequenceDocument(document);
        setSequencePlayback(document.playback);
      } else {
        setSequenceDocument(null);
        setSequencePlayback(null);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not import the show file.");
    }
  }

  async function createSequence() {
    if (!sequenceName.trim()) return;
    await run(async () => {
      const sequence = await api.createSequence(sequenceName.trim());
      setSequenceName("");
      setSelectedSequenceId(sequence.id);
    });
  }

  async function recordCue() {
    if (!selectedSequenceId || !cueName.trim()) return;
    await run(async () => {
      await api.recordCue(selectedSequenceId, cueName.trim(), cueFade, cueDelay);
      setCueName("");
      const document = await api.sequence(selectedSequenceId);
      setSequenceDocument(document);
      setSequencePlayback(document.playback);
    });
  }

  function beginCueEdit(cue: CueSequenceDocument["cues"][number]) {
    setEditingCueId(cue.id);
    setEditingCueName(cue.name);
    setEditingCueFade(cue.fade_seconds);
    setEditingCueDelay(cue.delay_seconds);
  }

  async function saveCueEdit() {
    if (!selectedSequenceId || !editingCueId || !editingCueName.trim()) return;
    await run(async () => {
      await api.updateCue(selectedSequenceId, editingCueId, editingCueName.trim(), editingCueFade, editingCueDelay);
      const document = await api.sequence(selectedSequenceId);
      setSequenceDocument(document);
      setSequencePlayback(document.playback);
      setEditingCueId("");
    });
  }

  async function removeCue(cue: CueSequenceDocument["cues"][number]) {
    if (!selectedSequenceId || !window.confirm(`Delete cue ${cue.cue_number} · ${cue.name}?`)) return;
    await run(async () => {
      await api.deleteCue(selectedSequenceId, cue.id);
      const document = await api.sequence(selectedSequenceId);
      setSequenceDocument(document);
      setSequencePlayback(document.playback);
      if (editingCueId === cue.id) setEditingCueId("");
    });
  }

  async function transportSequence(action: "go" | "back" | "pause" | "resume" | "stop") {
    if (!selectedSequenceId) return;
    await run(async () => {
      if (action === "go" || action === "back") await api.clearProgrammer();
      if (action === "stop" && flashSequenceIdRef.current === selectedSequenceId) {
        await api.setSequenceFlash(selectedSequenceId, false);
        flashSequenceIdRef.current = "";
        setSequenceFlash(false);
      }
      const playback = await api.sequenceTransport(selectedSequenceId, action);
      setSequencePlayback(playback);
      const document = await api.sequence(selectedSequenceId);
      setSequenceDocument(document);
      setSequencePlayback(document.playback ?? playback);
    });
  }

  useEffect(() => {
    setSequenceLevel(sequenceLevels[selectedSequenceId] ?? 100);
  }, [selectedSequenceId, sequenceLevels]);

  async function applySequenceLevel(value: number) {
    setSequenceLevel(value);
    if (!selectedSequenceId) return;
    try {
      await api.setSequenceLevel(selectedSequenceId, value / 100);
      setSequenceLevels(current => ({ ...current, [selectedSequenceId]: value }));
    } catch (e) {
      setSequenceLevel(sequenceLevels[selectedSequenceId] ?? 100);
      setError(e instanceof Error ? e.message : "Sequence level update failed.");
    }
  }

  async function setFlash(enabled: boolean) {
    const targetId = enabled ? selectedSequenceId : (flashSequenceIdRef.current || selectedSequenceId);
    if (!targetId) return;
    if (enabled && flashSequenceIdRef.current && flashSequenceIdRef.current !== targetId) {
      setError("The previous sequence FLASH is still releasing. Wait for its release confirmation before flashing another sequence.");
      return;
    }
    if (enabled && flashSequenceIdRef.current === targetId) return;
    if (!enabled && !flashSequenceIdRef.current) return;
    if (enabled) flashSequenceIdRef.current = targetId;
    setSequenceFlash(enabled);
    try {
      await api.setSequenceFlash(targetId, enabled);
      if (!enabled && flashSequenceIdRef.current === targetId) flashSequenceIdRef.current = "";
    } catch (e) {
      if (enabled) {
        if (flashSequenceIdRef.current === targetId) flashSequenceIdRef.current = "";
        setSequenceFlash(false);
      } else {
        // Keep the owner ID so the operator can retry release; never pretend
        // a failed network request actually extinguished the flash layer.
        flashSequenceIdRef.current = targetId;
        setSequenceFlash(true);
      }
      setError(e instanceof Error ? e.message : "Sequence flash failed.");
    }
  }

  useEffect(() => {
    const activeFlashSequence = flashSequenceIdRef.current;
    if (!activeFlashSequence || activeFlashSequence === selectedSequenceId) return;
    void api.setSequenceFlash(activeFlashSequence, false).then(() => {
      if (flashSequenceIdRef.current === activeFlashSequence) flashSequenceIdRef.current = "";
      setSequenceFlash(false);
    }).catch(error => {
      flashSequenceIdRef.current = activeFlashSequence;
      setSequenceFlash(true);
      setError(error instanceof Error ? error.message : "Could not release sequence flash. Retry releasing FLASH.");
    });
  }, [selectedSequenceId]);

  async function createGroup() {
    if (!groupName.trim() || groupFixtureIds.length === 0) return;
    await run(async () => {
      await api.createGroup(groupName.trim(), groupFixtureIds);
      setGroupName("");
      setGroupFixtureIds([]);
    });
  }

  async function startEffect() {
    const selectedGroup = groups.find(group => group.id === effectGroupId);
    const candidateIds = selectedGroup ? selectedGroup.fixture_ids : fixtures.map(fixture => fixture.id);
    const targets = candidateIds.filter(id => fixtures.some(fixture => fixture.id === id && fixture.channels.some(channel => channel.attribute === effectAttribute)));
    if (!targets.length) {
      setError(`No patched fixtures expose the ${effectAttribute} attribute.`);
      return;
    }
    await run(() => api.startEffect({
      fixture_ids: targets,
      attribute: effectAttribute,
      parameters: {
        waveform: effectWaveform,
        speed_hz: effectSpeed,
        size: effectSize,
        center: effectCenter,
        phase_offset: effectPhase,
        phase_spread: effectSpread,
        duty_cycle: effectDuty,
        seed: Math.floor(Date.now())
      }
    }));
  }

  async function changeMaster(value: number) {
    setMaster(value);
    try { const next = await api.setMaster(value / 100); setStatus(next); }
    catch (e) { setError(e instanceof Error ? e.message : "Master update failed."); }
  }

  function exportPatch() {
    const payload = { format: "kavora-patch", version: 1, exported_at: new Date().toISOString(), fixtures };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url; anchor.download = "kavora-patch.json"; anchor.click();
    URL.revokeObjectURL(url);
  }

  async function importPatch(file?: File) {
    if (!file) return;
    try {
      const parsed = JSON.parse(await file.text()) as { format?: string; version?: number; fixtures?: Fixture[] };
      if (parsed.format !== "kavora-patch" || parsed.version !== 1 || !Array.isArray(parsed.fixtures)) {
        throw new Error("This is not a supported KAVORA patch file.");
      }
      await run(async () => {
        // The backend validates the complete patch and commits it in one transaction.
        // A conflict cannot leave half of an imported show in the live patch.
        await api.importPatch(parsed.fixtures!.map(fixture => ({
          name: fixture.name,
          universe: fixture.universe,
          address: fixture.address,
          channels: fixture.channels.map(c => ({
            name: c.name, attribute: c.attribute, value: c.value
          }))
        })));
      });
    } catch (e) { setError(e instanceof Error ? e.message : "Could not import patch."); }
  }

  return (
    <main className="app-shell">
      <ConsoleNavigation active={activeDestination} onNavigate={destination => {
        setActiveDestination(destination);
        if (destination === "dmx") setActiveTab("universes");
        if (destination === "patch") setActiveTab("fixtures");
      }}/>
      <section className="workspace console-workspace">
        <ConsoleTopBar
          title={({ live: "Live", desk: "Faders", patch: "Patch", programmer: "Programmer", cues: "Sequences", looks: "Scenes", groups: "Groups", effects: "Effects", dmx: "DMX Output", presets: "Presets" } as const)[activeDestination]}
          subtitle={({ live: "PLAYBACK / BUSKING", desk: "DIRECT CHANNEL CONTROL", patch: "FIXTURE PATCH / PROFILE MANAGEMENT", programmer: "FIXTURE CONTROLS", cues: "CUE STACKS / TRACKED PLAYBACK", looks: "SCENES / LOOKS", groups: "FIXTURE GROUPS", effects: "LIVE EFFECTS", dmx: "UNIVERSE MONITORING", presets: "PRESETS / PALETTES" } as const)[activeDestination]}
          online={!!status}
          transport={status?.transport ?? "offline"}
          master={master}
          blackout={!!status?.blackout}
          onMasterChange={value => void changeMaster(value)}
          onBlackout={() => { if (status) void run(() => api.blackout(!status.blackout)); }}
          onRefresh={() => void refresh()}
        />
        {error && <div className="error-banner"><AlertTriangle size={17}/><span>{error}</span><button onClick={() => setError("")}>Dismiss</button></div>}

        <div className={`content console-content console-view-${activeDestination}`}>
          <SceneWorkbench
            fixtures={fixtures} scenes={scenes} groups={groups} selectedIds={selectedIds}
            onSelectionChange={ids => { setSelectedIds(ids); if (ids[0]) setSelectedId(ids[0]); }}
            onRefresh={() => void refresh()} fadeSeconds={fade} onFadeChange={setFade}
            busy={busy} onRecord={name => void recordScene(name)}
            onDelete={scene => { if (window.confirm(`Delete scene ${scene.name}?`)) void run(() => api.deleteScene(scene.id)); }}
          />
          <>
            <section className="hero-panel">
            <div className="hero-copy"><div className="eyebrow">OUTPUT STATUS</div><h2>{status ? "Your lighting engine is ready." : "Waiting for lighting engine"}</h2><p>{status ? "Patch fixtures, control channels, record lighting looks and recall scenes." : "Start the Rust backend to connect this control surface."}</p></div>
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
              <button className="secondary-button" style={{ marginTop: 10 }} disabled={!status || busy} onClick={() => void run(() => api.clearProgrammer())}>
                <X size={15}/> Clear programmer
              </button>
            </div>
            <button className={status?.blackout ? "blackout-card engaged" : "blackout-card"} disabled={!status || busy} onClick={() => void run(() => api.blackout(!status?.blackout))}>
              <Power size={22}/><span>{status?.blackout ? "BLACKOUT ACTIVE" : "BLACKOUT"}</span><small>{status?.blackout ? "Click to restore dimmer output" : "Set patched dimmer channels to zero"}</small>
            </button>
          </section>

          <section className="panel show-file-panel">
            <div><span className="eyebrow">SHOW MANAGEMENT</span><h3>Show files & backups</h3><p>Export your complete patch, groups, scenes and tracked cue sequences into one portable file.</p></div>
            <div className="header-actions">
              <button className="secondary-button" disabled={busy} onClick={() => void exportShowFile()}><Download size={15}/> Export complete show</button>
              <label className="secondary-button file-button"><Upload size={15}/> Import show<input type="file" accept="application/json,.json" onChange={e => { void importShowFile(e.target.files?.[0]); e.currentTarget.value = ""; }}/></label>
            </div>
          </section>

          <SimpleDesk fixtures={fixtures} universes={universes} scenes={scenes} groups={groups} selectedIds={selectedIds} onSelectionChange={ids => { setSelectedIds(ids); if (ids[0]) setSelectedId(ids[0]); }} onRefresh={() => void refresh()} fadeSeconds={fade} onFadeChange={setFade} blackout={!!status?.blackout} onBlackout={() => { if (status) void run(() => api.blackout(!status.blackout)); }}/>
          <div id="programmer-panel"><ProgrammerPanel fixtures={fixtures} selectedIds={selectedIds}/></div>
          <PresetsPanel fixtures={fixtures} selectedIds={selectedIds} onApplied={() => void refresh()}/>

          <section className="panel" id="fixture-panel">
            <div className="panel-header">
              <div><span className="eyebrow">PATCH & CONTROL</span><h3>Fixtures</h3></div>
              <div className="header-actions">
                <button className="secondary-button" onClick={exportPatch} disabled={!fixtures.length}><Download size={15}/> Export patch</button>
                <label className="secondary-button file-button"><Upload size={15}/> Import patch<input type="file" accept="application/json,.json" onChange={e => { void importPatch(e.target.files?.[0]); e.currentTarget.value = ""; }}/></label>
                <button className="primary-button" disabled={busy} onClick={startNewFixture}><Plus size={16}/> Add fixture</button>
              </div>
            </div>
            <div className="tab-row">
              <button className={activeTab === "fixtures" ? "tab active" : "tab"} onClick={() => setActiveTab("fixtures")}>Fixture control</button>
              <button className={activeTab === "universes" ? "tab active" : "tab"} onClick={() => setActiveTab("universes")}>Universe monitor ({universes.length})</button>
            </div>
            {activeTab === "universes" ? (
              <div className="universe-monitor">
                {universes.length === 0 ? <div className="empty-state compact">No patched universes yet.</div> : universes.map(universe => (
                  <div className="universe-card" key={universe.universe}>
                    <div className="universe-title"><strong>Universe {universe.universe}</strong><span>512 DMX slots</span></div>
                    <div className="slot-grid">{universe.values.map((value, i) => <div key={i} className={value ? "slot filled" : "slot"} title={`Channel ${i + 1}: ${value}`}><small>{i + 1}</small><b>{value}</b></div>)}</div>
                  </div>
                ))}
              </div>
            ) : loading ? <div className="empty-state">Loading fixtures…</div> : fixtures.length === 0 ? (
              <div className="empty-state"><Lightbulb size={25}/><strong>No fixtures patched yet</strong><span>Add a fixture to begin testing in simulator mode.</span></div>
            ) : (
              <div className="fixture-layout">
                <div className="fixture-list">{fixtures.map(fixture => <button key={fixture.id} className={selected?.id === fixture.id ? "fixture-item selected" : "fixture-item"} onClick={() => { setSelectedId(fixture.id); setSelectedIds([fixture.id]); }}><span className="fixture-avatar"><Lightbulb size={17}/></span><span className="fixture-meta"><strong>{fixture.name}</strong><small>U{fixture.universe} · Address {fixture.address} · {fixture.channels.length} ch</small></span></button>)}</div>
                {selected && <div className="fixture-editor">
                  <div className="fixture-title"><div><h4>{selected.name}</h4><span>Universe {selected.universe} · Start address {selected.address}</span></div><div className="header-actions"><button className="secondary-button compact-button" onClick={() => { setEditor({ ...selected, channels: selected.channels.map(c => ({ ...c })) }); setProfileName("Custom"); }}><SlidersHorizontal size={14}/> Edit profile</button><button className="icon-button danger" title="Delete fixture" onClick={() => { if (window.confirm(`Delete ${selected.name}?`)) void run(() => api.deleteFixture(selected.id)); }}><Trash2 size={16}/></button></div></div>
                  {selected.channels.map((channel, index) => <div className="channel-control" key={index}><div className="channel-top"><span>{String(index + 1).padStart(2, "0")} · {channel.name}</span><strong>{channel.value}</strong></div><input aria-label={channel.name} type="range" min="0" max="255" value={channel.value} onChange={e => void updateChannel(selected, index, Number(e.target.value))}/><div className="range-labels"><span>0</span><span>255</span></div></div>)}
                </div>}
              </div>
            )}
          </section>

          <section className="panel" id="sequences-panel">
            <div className="panel-header"><div><span className="eyebrow">CUE STACKS</span><h3>Sequences & executors</h3></div><span className="eyebrow">{sequences.length} SEQUENCES</span></div>
            <div className="record-row">
              <input value={sequenceName} onChange={e => setSequenceName(e.target.value)} placeholder="New cue sequence name…" maxLength={64}/>
              <button className="primary-button" disabled={busy || !sequenceName.trim()} onClick={() => void createSequence()}><Plus size={15}/> Create sequence</button>
            </div>
            {sequences.length > 0 && <div className="sequence-tabs">{sequences.map(sequence => <button key={sequence.id} className={selectedSequenceId === sequence.id ? "sequence-tab active" : "sequence-tab"} onClick={() => setSelectedSequenceId(sequence.id)}><span>{sequence.name}</span><small>{sequence.cue_count} cues</small></button>)}</div>}
            {sequenceDocument && <div className="sequence-console">
              <div className="sequence-console-head">
                <div><span className="eyebrow">SELECTED SEQUENCE</span><h4>{sequenceDocument.sequence.name}</h4><small>{sequenceDocument.cues.length} cues · tracked playback</small></div>
                <div className="sequence-position"><span>LIVE CUE</span><strong>{sequencePlayback?.current_cue_number ?? "—"}</strong><small>{sequencePlayback?.paused ? "PAUSED" : sequencePlayback?.current_cue_number ? "PLAYING" : "STOPPED"}</small></div>
              </div>
              <div className="sequence-transport">
                <button className="secondary-button" disabled={busy || !sequenceDocument.cues.length} onClick={() => void transportSequence("back")}>◀ Back</button>
                <button className="primary-button go-button" disabled={busy || !sequenceDocument.cues.length} onClick={() => void transportSequence("go")}>GO <span>→</span></button>
                {sequencePlayback?.paused
                  ? <button className="secondary-button" disabled={busy} onClick={() => void transportSequence("resume")}>Resume</button>
                  : <button className="secondary-button" disabled={busy || !sequencePlayback?.current_cue_number} onClick={() => void transportSequence("pause")}>Pause</button>}
                <button className="secondary-button" disabled={busy || !sequencePlayback?.current_cue_number} onClick={() => void transportSequence("stop")}>Stop</button>
              </div>
              <div className="sequence-executor">
                <label><span>SEQUENCE LEVEL</span><strong>{sequenceLevel}%</strong>
                  <input aria-label="Sequence playback level" type="range" min="0" max="100" value={sequenceLevel}
                    onChange={event => setSequenceLevel(Number(event.target.value))}
                    onPointerUp={event => void applySequenceLevel(Number(event.currentTarget.value))}
                    onKeyUp={event => void applySequenceLevel(Number(event.currentTarget.value))}/>
                </label>
                <button className={sequenceFlash ? "sequence-flash active" : "sequence-flash"}
                  disabled={busy || !sequencePlayback?.current_cue_number}
                  onPointerDown={() => void setFlash(true)} onPointerUp={() => void setFlash(false)}
                  onPointerLeave={() => void setFlash(false)} onPointerCancel={() => void setFlash(false)}
                  onKeyDown={event => { if (event.key === " " || event.key === "Enter") { event.preventDefault(); void setFlash(true); } }}
                  onKeyUp={event => { if (event.key === " " || event.key === "Enter") { event.preventDefault(); void setFlash(false); } }}>
                  FLASH
                </button>
              </div>
              <div className="record-row cue-record-row">
                <input value={cueName} onChange={e => setCueName(e.target.value)} placeholder="Cue name (e.g. Worship intro)…" maxLength={64}/>
                <label className="cue-timing-input">FADE <input aria-label="Cue fade seconds" type="number" min="0" max="60" step="0.1" value={cueFade} onChange={e => setCueFade(Math.max(0, Math.min(60, Number(e.target.value))))}/> s</label>
                <label className="cue-timing-input">DELAY <input aria-label="Cue delay seconds" type="number" min="0" max="60" step="0.1" value={cueDelay} onChange={e => setCueDelay(Math.max(0, Math.min(60, Number(e.target.value))))}/> s</label>
                <button className="primary-button" disabled={busy || !cueName.trim() || fixtures.length === 0} onClick={() => void recordCue()}><Save size={15}/> Record cue</button>
              </div>
              {sequenceDocument.cues.length === 0 ? <div className="empty-state compact">Set your fixtures to the first look, then record Cue 1. Change only what should be different before recording the next cue — unchanged values track automatically.</div> :
                <div className="cue-list">{sequenceDocument.cues.map(cue => <div key={cue.id} className={sequencePlayback?.current_cue_number === cue.cue_number ? "cue-row active" : "cue-row"}>
                  <strong>{cue.cue_number}</strong>
                  {editingCueId === cue.id ? <>
                    <input className="cue-edit-name" aria-label="Cue name" value={editingCueName} maxLength={64} onChange={event => setEditingCueName(event.target.value)}/>
                    <input className="cue-edit-fade" aria-label="Cue fade seconds" type="number" min="0" max="60" step="0.1" value={editingCueFade} onChange={event => setEditingCueFade(Math.max(0, Math.min(60, Number(event.target.value))))}/>
                    <input className="cue-edit-delay" aria-label="Cue delay seconds" type="number" min="0" max="60" step="0.1" value={editingCueDelay} onChange={event => setEditingCueDelay(Math.max(0, Math.min(60, Number(event.target.value))))}/>
                    <button className="cue-action" disabled={busy || !editingCueName.trim() || sequencePlayback?.current_cue_number != null} onClick={() => void saveCueEdit()}>SAVE</button>
                    <button className="cue-action" onClick={() => setEditingCueId("")}>CANCEL</button>
                  </> : <>
                    <span>{cue.name}</span><small>D {cue.delay_seconds.toFixed(1)}s · F {cue.fade_seconds.toFixed(1)}s</small>
                    {sequencePlayback?.current_cue_number === cue.cue_number && <em>{sequencePlayback.paused ? "PAUSED" : "LIVE"}</em>}
                    <button className="cue-action" disabled={busy || sequencePlayback?.current_cue_number != null} title="Edit cue name and fade" onClick={() => beginCueEdit(cue)}><Pencil size={11}/> EDIT</button>
                    <button className="cue-action danger" disabled={busy || sequencePlayback?.current_cue_number != null} title="Delete cue" onClick={() => void removeCue(cue)}><Trash2 size={11}/> DELETE</button>
                  </>}
                </div>)}</div>}
              <div className="sequence-footer"><span>GO advances · BACK returns · PAUSE holds · STOP releases this sequence</span><button className="icon-button danger" title="Delete sequence" onClick={() => { if (window.confirm(`Delete sequence ${sequenceDocument.sequence.name} and all its cues?`)) void run(async () => { await api.deleteSequence(selectedSequenceId); setSequenceDocument(null); setSequencePlayback(null); }); }}><Trash2 size={14}/></button></div>
            </div>}
            {sequences.length === 0 && <div className="empty-state compact">Create a sequence to build a repeatable service or show rundown.</div>}
          </section>

          <section className="panel" id="scenes-panel">
            <div className="panel-header"><div><span className="eyebrow">RECALLABLE LOOKS</span><h3>Scenes / playback</h3></div><div className="fade-control"><label htmlFor="fade">Fade</label><input id="fade" type="number" min="0" max="60" step="0.5" value={fade} onChange={e => setFade(Math.max(0, Math.min(60, Number(e.target.value))))}/><span>sec</span></div></div>
            <div className="record-row"><input value={sceneName} onChange={e => setSceneName(e.target.value)} placeholder="Name this lighting look…" maxLength={64}/><button className="primary-button" disabled={busy || !sceneName.trim() || fixtures.length === 0} onClick={() => void recordScene()}><Save size={16}/> Store scene</button></div><div className="programmer-footnote">{selectedIds.length ? `STORE SCOPE · ${selectedIds.length} SELECTED FIXTURES` : "STORE SCOPE · ALL PATCHED FIXTURES (select fixtures in Patch or Groups to limit the scope)"}</div>
            {scenes.length === 0 ? <div className="empty-state compact">No scenes recorded. Set your fixture values and save your first look.</div> : <div className="scene-grid">{scenes.map(scene => <div className="scene-card" key={scene.id}><div className="scene-symbol"><Zap size={18}/></div><div className="scene-info"><strong>{scene.name}</strong><small>{new Date(scene.created_at).toLocaleString()}</small></div><button className="recall-button" disabled={busy} onClick={() => void run(async () => { await api.clearProgrammer(); await api.recallScene(scene.id, fade); })}>GO <span>→</span></button><button className="icon-button danger" title="Delete scene" onClick={() => { if (window.confirm(`Delete scene ${scene.name}?`)) void run(() => api.deleteScene(scene.id)); }}><Trash2 size={14}/></button></div>)}</div>}
          </section>
          <section className="panel" id="groups-panel">
            <div className="panel-header"><div><span className="eyebrow">FIXTURE SELECTION</span><h3>Groups</h3></div><span className="eyebrow">{groups.length} SAVED</span></div>
            <div className="record-row"><input value={groupName} onChange={e => setGroupName(e.target.value)} placeholder="New group name…" maxLength={64}/><button className="secondary-button" disabled={!selectedIds.length} onClick={() => setGroupFixtureIds(selectedIds)}>USE CURRENT SELECTION</button><button className="primary-button" disabled={busy || !groupName.trim() || groupFixtureIds.length === 0} onClick={() => void createGroup()}><Plus size={15}/> Save group</button></div>
            <div className="group-pick-list">{fixtures.map(fixture => <label key={fixture.id} className="group-pick"><input type="checkbox" checked={groupFixtureIds.includes(fixture.id)} onChange={e => setGroupFixtureIds(current => e.target.checked ? [...current, fixture.id] : current.filter(id => id !== fixture.id))}/><span>{fixture.name}</span><small>U{fixture.universe} · {fixture.channels.length} ch</small></label>)}</div>
            {groups.length > 0 && <div className="scene-grid">{groups.map(group => <div className="scene-card" key={group.id}><div className="scene-symbol"><Lightbulb size={18}/></div><div className="scene-info"><strong>{group.name}</strong><small>{group.fixture_ids.length} fixtures</small></div><button className="recall-button" onClick={() => { setSelectedIds(group.fixture_ids); setSelectedId(group.fixture_ids[0] ?? ""); }}>SELECT</button><button className="icon-button danger" title="Delete group" onClick={() => { if (window.confirm(`Delete group ${group.name}?`)) void run(() => api.deleteGroup(group.id)); }}><Trash2 size={14}/></button></div>)}</div>}
          </section>

          <section className="panel" id="effects-panel">
            <div className="panel-header"><div><span className="eyebrow">LIVE BUSKING</span><h3>Effects rack</h3></div><span className="eyebrow">{effects.length} RUNNING</span></div>
            <div className="header-actions" style={{ marginBottom: 14 }}>
              <button className="secondary-button" onClick={() => { setEffectWaveform("sine"); setEffectAttribute("dimmer"); setEffectSpeed(0.25); setEffectSize(0.5); }}>Breathing</button>
              <button className="secondary-button" onClick={() => { setEffectWaveform("saw"); setEffectAttribute("blue"); setEffectSpeed(0.12); setEffectSize(0.7); }}>Color sweep</button>
              <button className="secondary-button" onClick={() => { setEffectWaveform("triangle"); setEffectAttribute("dimmer"); setEffectSpeed(0.5); setEffectSize(0.65); }}>Wave chase</button>
            </div>
            <div className="field-grid">
              <label className="field"><span>Target group</span><select value={effectGroupId} onChange={e => setEffectGroupId(e.target.value)}><option value="all">All matching fixtures</option>{groups.map(group => <option key={group.id} value={group.id}>{group.name}</option>)}</select></label>
              <label className="field"><span>Waveform</span><select value={effectWaveform} onChange={e => setEffectWaveform(e.target.value as EffectWaveform)}>{(["sine", "triangle", "saw", "square", "step", "random"] as EffectWaveform[]).map(w => <option key={w} value={w}>{w[0].toUpperCase() + w.slice(1)}</option>)}</select></label>
              <label className="field"><span>Attribute</span><select value={effectAttribute} onChange={e => setEffectAttribute(e.target.value as ChannelAttribute)}>{(["dimmer", "intensity", "red", "green", "blue", "white", "amber", "uv", "cyan", "magenta", "lime", "warm_white", "cold_white", "pan", "tilt"] as ChannelAttribute[]).map(a => <option key={a} value={a}>{a[0].toUpperCase() + a.slice(1)}</option>)}</select></label>
              <label className="field"><span>Speed (Hz)</span><input type="number" min="0.01" max="20" step="0.05" value={effectSpeed} onChange={e => setEffectSpeed(Math.max(0.01, Math.min(20, Number(e.target.value))))}/></label>
              <label className="field"><span>Size / Amplitude</span><input type="number" min="0" max="1" step="0.05" value={effectSize} onChange={e => setEffectSize(Math.max(0, Math.min(1, Number(e.target.value))))}/></label>
            </div>
            <div className="phaser-controls">
              <div className="phaser-controls-head"><strong>PHASER PARAMETERS</strong><small>MODULATION · PHASE · DISTRIBUTION</small></div>
              <label><span>Center <b>{Math.round(effectCenter * 100)}%</b></span><input type="range" min="0" max="1" step="0.01" value={effectCenter} onChange={e => setEffectCenter(Number(e.target.value))}/></label>
              <label><span>Phase offset <b>{Math.round(effectPhase * 360)}°</b></span><input type="range" min="0" max="1" step="0.01" value={effectPhase} onChange={e => setEffectPhase(Number(e.target.value))}/></label>
              <label><span>Fixture spread <b>{Math.round(effectSpread * 360)}°</b></span><input type="range" min="0" max="1" step="0.01" value={effectSpread} onChange={e => setEffectSpread(Number(e.target.value))}/></label>
              <label><span>Square duty <b>{Math.round(effectDuty * 100)}%</b></span><input type="range" min="0.05" max="0.95" step="0.01" value={effectDuty} onChange={e => setEffectDuty(Number(e.target.value))}/></label>
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end", marginTop: 12 }}>
              <button className="primary-button" disabled={busy || !status || !fixtures.some(f => f.channels.some(ch => ch.attribute === effectAttribute))} onClick={() => void startEffect()}><Zap size={15}/> Start on matching fixtures</button>
            </div>
            {effects.length === 0 ? <div className="empty-state compact">No effects running. Start an effect and it will layer over cue playback; the programmer remains the highest-priority override.</div> : (
              <div className="scene-grid">{effects.map(effect => <div className="scene-card" key={effect.id}><div className="scene-symbol"><Activity size={18}/></div><div className="scene-info"><strong>{effect.waveform} · {effect.attribute}</strong><small>{effect.fixture_count} fixtures · {effect.speed_hz} Hz · size {effect.size}</small></div><button className="recall-button" disabled={busy} onClick={() => void run(() => api.stopEffect(effect.id))}>STOP</button></div>)}</div>
            )}
          </section>
          <footer className="footer-note"><Activity size={15}/><span>Local simulator mode · No physical DMX signal is being transmitted</span><span className="footer-spacer"/><CircleHelp size={15}/><span>Patch editor · Universe monitor</span></footer>
          </>
          <section className="command-console" aria-label="Console command line">
            <div className="command-console-label">CMD</div>
            <input
              aria-label="Console command"
              value={commandText}
              onChange={event => setCommandText(event.target.value)}
              onKeyDown={event => { if (event.key === "Enter") void executeCommand(commandText); }}
              placeholder="Type a command… (HELP)"
              autoComplete="off"
              spellCheck={false}
            />
            <button className="secondary-button" disabled={!commandText.trim() || busy} onClick={() => void executeCommand(commandText)}>ENTER</button>
            <div className="command-console-feedback">{commandFeedback}</div>
            {commandHistory.length > 0 && <div className="command-console-history">{commandHistory.map((item, index) => <span key={index}>{item}</span>)}</div>}
          </section>
        </div>
        <PlaybackDock
          scenes={scenes}
          sequences={sequences}
          fadeSeconds={fade}
          onRefresh={() => void refresh()}
          onError={message => setError(message)}
        />
      </section>

      {editor && <div className="modal-backdrop" role="presentation" onMouseDown={e => { if (e.target === e.currentTarget) setEditor(null); }}>
        <section className="fixture-modal" role="dialog" aria-modal="true" aria-labelledby="fixture-modal-title">
          <header className="modal-header"><div><span className="eyebrow">FIXTURE PATCH EDITOR</span><h2 id="fixture-modal-title">{editor.id ? "Edit fixture" : "Add fixture"}</h2></div><button className="icon-button" onClick={() => setEditor(null)} aria-label="Close editor"><X size={18}/></button></header>
          <div className="modal-body">
            {!editor.id && <label className="field"><span>Start from profile</span><select value={profileName} onChange={e => applyProfile(e.target.value)}>{profiles.map(p => <option key={p.name}>{p.name}</option>)}</select></label>}
            <div className="field-grid">
              <label className="field"><span>Fixture name</span><input value={editor.name} maxLength={80} onChange={e => updateDraft("name", e.target.value)}/></label>
              <label className="field"><span>Universe</span><input type="number" min="1" max="65535" step="1" value={editor.universe} onChange={e => updateDraft("universe", Number(e.target.value))}/></label>
              <label className="field"><span>Start address</span><input type="number" min="1" max="512" step="1" value={editor.address} onChange={e => updateDraft("address", Number(e.target.value))}/></label>
              <div className="field field-readonly"><span>Footprint</span><strong>{editor.channels.length} channels · Ends at {Number(editor.address) + editor.channels.length - 1}</strong></div>
            </div>
            <div className="channel-editor-heading"><div><strong>DMX channel personality</strong><small>Set a name and attribute for every slot.</small></div><button className="secondary-button" onClick={() => updateDraft("channels", [...editor.channels, { name: `Channel ${editor.channels.length + 1}`, attribute: "other", value: 0 }])} disabled={editor.channels.length >= 512}><Plus size={14}/> Add channel</button></div>
            <div className="channel-table">
              {editor.channels.map((channel, index) => <div className="channel-edit-row" key={index}>
                <span className="channel-number">{String(index + 1).padStart(2, "0")}</span>
                <input aria-label={`Channel ${index + 1} name`} value={channel.name} maxLength={40} onChange={e => updateDraftChannel(index, { name: e.target.value })}/>
                <select aria-label={`Channel ${index + 1} attribute`} value={channel.attribute} onChange={e => updateDraftChannel(index, { attribute: e.target.value as ChannelAttribute })}>{attributes.map(a => <option key={a.value} value={a.value}>{a.label}</option>)}</select>
                <button className="icon-button danger" aria-label={`Remove channel ${index + 1}`} onClick={() => updateDraft("channels", editor.channels.filter((_, i) => i !== index))} disabled={editor.channels.length <= 1}><X size={15}/></button>
              </div>)}
            </div>
            <p className="modal-hint">The address range must fit inside channel 512 and must not overlap another fixture in the same universe.</p>
          </div>
          <footer className="modal-footer"><button className="secondary-button" onClick={() => setEditor(null)}>Cancel</button><button className="primary-button" disabled={busy || !editor.name.trim() || !editor.channels.length || editor.channels.some(c => !c.name.trim()) || Number(editor.address) + editor.channels.length - 1 > 512 || Number(editor.address) < 1 || Number(editor.universe) < 1 || !Number.isInteger(Number(editor.address)) || !Number.isInteger(Number(editor.universe))} onClick={() => void saveFixture()}><Save size={15}/> Save fixture</button></footer>
        </section>
      </div>}
    </main>
  );
}

export default App;
