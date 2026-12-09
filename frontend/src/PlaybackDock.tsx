import { useEffect, useMemo, useState } from "react";
import { ArrowDown, Pause, Play, Square } from "lucide-react";
import { api } from "./api";
import type { CueSequenceSummary, Scene, SequencePlaybackState } from "./types";

type Assignment = "" | `scene:${string}` | `sequence:${string}`;
type Slot = { assignment: Assignment; label: string };

interface PlaybackDockProps {
  scenes: Scene[];
  sequences: CueSequenceSummary[];
  fadeSeconds: number;
  onRefresh: () => void;
  onError: (message: string) => void;
}

const initialSlots: Slot[] = Array.from({ length: 8 }, (_, index) => ({
  assignment: "",
  label: `EXEC ${101 + index}`
}));

export function PlaybackDock({ scenes, sequences, fadeSeconds, onRefresh, onError }: PlaybackDockProps) {
  const [slots, setSlots] = useState<Slot[]>(() => {
    try {
      const saved = window.localStorage.getItem("kavora.executor-bank.v1");
      if (saved) {
        const parsed = JSON.parse(saved) as Slot[];
        if (Array.isArray(parsed) && parsed.length === 8 && parsed.every(slot => typeof slot.assignment === "string" && typeof slot.label === "string")) return parsed;
      }
    } catch { /* Start with an empty executor bank when saved preferences are unavailable. */ }
    return initialSlots;
  });
  const [busySlot, setBusySlot] = useState<number | null>(null);
  const [playback, setPlayback] = useState<Record<string, SequencePlaybackState | null>>({});
  const [feedback, setFeedback] = useState("PLAYBACK READY");
  const [levels, setLevels] = useState<Record<string, number>>({});

  function levelFor(id: string) { return levels[id] ?? 100; }

  async function commitLevel(id: string) {
    try {
      await api.setSequenceLevel(id, levelFor(id) / 100);
      setFeedback(`FADER · ${sequences.find(item => item.id === id)?.name ?? "SEQUENCE"} · ${levelFor(id)}%`);
    } catch (error) {
      const message = error instanceof Error ? error.message : "PLAYBACK FADER FAILED";
      setFeedback(`ERROR · ${message}`);
      onError(message);
    }
  }

  const assignedSequences = useMemo(
    () => [...new Set(slots.flatMap(slot => slot.assignment.startsWith("sequence:") ? [slot.assignment.slice(9)] : []))],
    [slots]
  );

  useEffect(() => {
    try { window.localStorage.setItem("kavora.executor-bank.v1", JSON.stringify(slots)); } catch { /* Playback remains usable without local preference storage. */ }
  }, [slots]);

  useEffect(() => {
    let cancelled = false;
    if (!assignedSequences.length) { setPlayback({}); return; }
    Promise.all(assignedSequences.map(async id => {
      try { return [id, (await api.sequence(id)).playback] as const; }
      catch { return [id, null] as const; }
    })).then(entries => {
      if (!cancelled) setPlayback(Object.fromEntries(entries));
    });
    return () => { cancelled = true; };
  }, [assignedSequences.join("|")]);

  function assign(index: number, assignment: Assignment) {
    setSlots(current => current.map((slot, i) => i === index ? { ...slot, assignment } : slot));
  }

  async function execute(index: number, action: "go" | "back" | "pause" | "resume" | "stop") {
    const assignment = slots[index]?.assignment;
    if (!assignment || busySlot !== null) return;
    setBusySlot(index);
    try {
      if (assignment.startsWith("scene:")) {
        if (action !== "go") return;
        const id = assignment.slice(6);
        const scene = scenes.find(item => item.id === id);
        await api.recallScene(id, fadeSeconds);
        setFeedback(`GO · ${scene?.name ?? "SCENE"} · EXEC ${101 + index}`);
      } else if (assignment.startsWith("sequence:")) {
        const id = assignment.slice(9);
        const sequence = sequences.find(item => item.id === id);
        const next = await api.sequenceTransport(id, action);
        setPlayback(current => ({ ...current, [id]: next }));
        setFeedback(`${action.toUpperCase()} · ${sequence?.name ?? "SEQUENCE"} · EXEC ${101 + index}`);
      }
      onRefresh();
    } catch (error) {
      const message = error instanceof Error ? error.message : "PLAYBACK COMMAND FAILED";
      setFeedback(`ERROR · ${message}`);
      onError(message);
    } finally {
      setBusySlot(null);
    }
  }

  return <section className="playback-dock" aria-label="Playback executors">
    <div className="playback-dock-head">
      <div className="playback-dock-title"><span className="playback-live-dot"/><strong>PLAYBACK</strong><small>EXECUTOR BANK · PAGE 1</small></div>
      <div className="playback-dock-feedback">{feedback}</div>
      <div className="playback-dock-page">BANK 1 · 8 EXECUTORS</div>
    </div>
    <div className="playback-executors">
      {slots.map((slot, index) => {
        const isScene = slot.assignment.startsWith("scene:");
        const id = slot.assignment.startsWith("scene:") ? slot.assignment.slice(6) : slot.assignment.startsWith("sequence:") ? slot.assignment.slice(9) : "";
        const sequenceState = id ? playback[id] : null;
        const assigned = isScene ? scenes.find(item => item.id === id) : sequences.find(item => item.id === id);
        const running = !!sequenceState?.current_cue_number && !sequenceState.paused;
        return <div className={`playback-executor ${running ? "running" : ""} ${isScene ? "scene-executor" : ""}`} key={slot.label}>
          <div className="executor-number">{slot.label}</div>
          <select aria-label={`Assign ${slot.label}`} value={slot.assignment} onChange={event => assign(index, event.target.value as Assignment)}>
            <option value="">— UNASSIGNED —</option>
            <optgroup label="SCENES">{scenes.map(scene => <option key={scene.id} value={`scene:${scene.id}`}>{scene.name}</option>)}</optgroup>
            <optgroup label="SEQUENCES">{sequences.map(sequence => <option key={sequence.id} value={`sequence:${sequence.id}`}>{sequence.name}</option>)}</optgroup>
          </select>
          <div className="executor-assignment" title={assigned?.name ?? "No playback assigned"}>{assigned?.name ?? "EMPTY EXECUTOR"}</div>
          {!isScene && id ? <div className="executor-level">
            <div><span>LEVEL</span><strong>{levelFor(id)}%</strong></div>
            <input aria-label={`Playback level for ${assigned?.name ?? "sequence"}`} type="range" min="0" max="100" step="1"
              value={levelFor(id)}
              onChange={event => setLevels(current => ({ ...current, [id]: Number(event.target.value) }))}
              onPointerUp={() => void commitLevel(id)}
              onKeyUp={() => void commitLevel(id)} />
          </div> : null}
          <div className="executor-controls">
            <button className="executor-go" disabled={!slot.assignment || busySlot !== null} onClick={() => void execute(index, "go")} title="Go / Recall"><Play size={13}/><span>GO</span></button>
            {isScene ? null : <>
              <button disabled={!slot.assignment || busySlot !== null} onClick={() => void execute(index, "back")} title="Previous cue"><ArrowDown size={12}/></button>
              <button disabled={!slot.assignment || busySlot !== null} onClick={() => void execute(index, sequenceState?.paused ? "resume" : "pause")} title={sequenceState?.paused ? "Resume" : "Pause"}>{sequenceState?.paused ? <Play size={12}/> : <Pause size={12}/>}</button>
              <button disabled={!slot.assignment || busySlot !== null} onClick={() => void execute(index, "stop")} title="Stop sequence"><Square size={11}/></button>
            </>}
          </div>
          <div className="executor-state">{isScene ? "SCENE RECALL" : sequenceState?.paused ? "PAUSED" : sequenceState?.current_cue_number ? `CUE ${sequenceState.current_cue_number}` : slot.assignment ? "READY" : "NOT ASSIGNED"}</div>
        </div>;
      })}
    </div>
  </section>;
}
