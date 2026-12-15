import { useEffect, useMemo, useRef, useState } from "react";
import { ArrowDown, ChevronLeft, ChevronRight, Pause, Play, Square, Zap } from "lucide-react";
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

const PAGE_SIZE = 8;
const PAGE_COUNT = 4;
const initialSlots: Slot[] = Array.from({ length: PAGE_SIZE * PAGE_COUNT }, (_, index) => ({
  assignment: "",
  label: `EXEC ${101 + index}`
}));

function readLevels(): Record<string, number> {
  try {
    const saved = window.localStorage.getItem("kavora.executor-levels.v1");
    if (!saved) return {};
    const parsed = JSON.parse(saved) as Record<string, unknown>;
    return Object.fromEntries(Object.entries(parsed).filter(([, value]) => typeof value === "number" && Number.isFinite(value))
      .map(([id, value]) => [id, Math.max(0, Math.min(100, Number(value)))]));
  } catch { return {}; }
}

export function PlaybackDock({ scenes, sequences, fadeSeconds, onRefresh, onError }: PlaybackDockProps) {
  const [slots, setSlots] = useState<Slot[]>(() => {
    try {
      const saved = window.localStorage.getItem("kavora.executor-bank.v1");
      if (saved) {
        const parsed = JSON.parse(saved) as Slot[];
        if (Array.isArray(parsed) && (parsed.length === 8 || parsed.length === PAGE_SIZE * PAGE_COUNT)
          && parsed.every(slot => slot && typeof slot.assignment === "string" && typeof slot.label === "string")) {
          return initialSlots.map((fallback, index) => ({ ...fallback, ...(parsed[index] ?? {}), label: fallback.label }));
        }
      }
    } catch { /* Start with an empty executor bank when saved preferences are unavailable. */ }
    return initialSlots;
  });
  const [page, setPage] = useState(() => {
    try { return Math.max(0, Math.min(PAGE_COUNT - 1, Number(window.localStorage.getItem("kavora.executor-page.v1")) || 0)); }
    catch { return 0; }
  });
  const [busySlots, setBusySlots] = useState<number[]>([]);
  const [playback, setPlayback] = useState<Record<string, SequencePlaybackState | null>>({});
  const [feedback, setFeedback] = useState("PLAYBACK READY");
  const [levels, setLevels] = useState<Record<string, number>>(readLevels);
  const [flashing, setFlashing] = useState<Record<string, boolean>>({});
  const flashingRef = useRef<Record<string, boolean>>({});
  const flashQueue = useRef<Promise<void>>(Promise.resolve());
  const sequencesRef = useRef(sequences);
  const onErrorRef = useRef(onError);
  useEffect(() => { sequencesRef.current = sequences; onErrorRef.current = onError; }, [sequences, onError]);

  function levelFor(id: string) { return levels[id] ?? 100; }

  async function commitLevel(id: string) {
    try {
      await api.setSequenceLevel(id, levelFor(id) / 100);
      setFeedback(`FADER · ${sequencesRef.current.find(item => item.id === id)?.name ?? "SEQUENCE"} · ${levelFor(id)}%`);
    } catch (error) {
      const message = error instanceof Error ? error.message : "PLAYBACK FADER FAILED";
      setFeedback(`ERROR · ${message}`);
      onErrorRef.current(message);
    }
  }

  function setFlash(id: string, enabled: boolean) {
    if (flashingRef.current[id] === enabled) return flashQueue.current;
    flashingRef.current = { ...flashingRef.current, [id]: enabled };
    setFlashing(current => ({ ...current, [id]: enabled }));
    const task = flashQueue.current.then(async () => {
      await api.setSequenceFlash(id, enabled);
      setFeedback(enabled ? `FLASH · ${sequencesRef.current.find(item => item.id === id)?.name ?? "SEQUENCE"}` : "FLASH RELEASED");
    }).catch(error => {
      // A failed press means no flash was established. A failed release must
      // remain visibly active so the operator can retry instead of leaving a
      // stuck output hidden behind a false/off UI state.
      const nextState = enabled ? false : true;
      flashingRef.current = { ...flashingRef.current, [id]: nextState };
      setFlashing(current => ({ ...current, [id]: nextState }));
      const message = error instanceof Error ? error.message : "FLASH COMMAND FAILED";
      setFeedback(`ERROR · ${enabled ? "FLASH PRESS" : "FLASH RELEASE"} · ${message}`);
      onErrorRef.current(message);
    });
    flashQueue.current = task;
    return task;
  }

  useEffect(() => () => {
    for (const [id, active] of Object.entries(flashingRef.current)) {
      if (active) void setFlash(id, false);
    }
  }, [page]);

  const assignedSequences = useMemo(
    () => [...new Set(slots.flatMap(slot => slot.assignment.startsWith("sequence:") ? [slot.assignment.slice(9)] : []))],
    [slots]
  );
  const visibleSequences = useMemo(
    () => [...new Set(slots.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE)
      .flatMap(slot => slot.assignment.startsWith("sequence:") ? [slot.assignment.slice(9)] : []))],
    [slots, page]
  );

  useEffect(() => {
    try { window.localStorage.setItem("kavora.executor-bank.v1", JSON.stringify(slots)); } catch { /* Executor assignments remain usable without local storage. */ }
  }, [slots]);
  useEffect(() => {
    try { window.localStorage.setItem("kavora.executor-page.v1", String(page)); } catch { /* Page selection is a local convenience. */ }
  }, [page]);
  useEffect(() => {
    try { window.localStorage.setItem("kavora.executor-levels.v1", JSON.stringify(levels)); } catch { /* Fader positions remain usable without local storage. */ }
  }, [levels]);

  useEffect(() => {
    let cancelled = false;
    if (!visibleSequences.length) { setPlayback({}); return; }
    const refreshPlayback = async () => {
      const entries = await Promise.all(visibleSequences.map(async id => {
        try { return [id, (await api.sequence(id)).playback] as const; }
        catch { return [id, null] as const; }
      }));
      if (!cancelled) setPlayback(Object.fromEntries(entries));
    };
    void refreshPlayback();
    // Sequence transport can also be operated from the sequence sheet or
    // another console surface. Keep executor lamps/readouts in sync with it.
    const timer = window.setInterval(() => void refreshPlayback(), 1000);
    return () => { cancelled = true; window.clearInterval(timer); };
  }, [visibleSequences.join("|")]);

  // Re-apply browser-saved fader positions when the dock mounts or a sequence
  // is assigned. Server playback state is intentionally in-memory.
  useEffect(() => {
    let cancelled = false;
    for (const id of assignedSequences) {
      void api.setSequenceLevel(id, levelFor(id) / 100).catch(error => {
        if (!cancelled) onError(error instanceof Error ? error.message : "Could not restore executor fader level.");
      });
    }
    return () => { cancelled = true; };
  }, [assignedSequences.join("|")]);

  useEffect(() => {
    const releaseActiveFlashes = () => {
      for (const [id, active] of Object.entries(flashingRef.current)) {
        if (active) void setFlash(id, false);
      }
    };
    const releaseWhenHidden = () => {
      if (document.visibilityState !== "visible") releaseActiveFlashes();
    };
    window.addEventListener("blur", releaseActiveFlashes);
    document.addEventListener("visibilitychange", releaseWhenHidden);
    return () => {
      window.removeEventListener("blur", releaseActiveFlashes);
      document.removeEventListener("visibilitychange", releaseWhenHidden);
      releaseActiveFlashes();
    };
  }, []);

  function assign(index: number, assignment: Assignment) {
    if (assignment.startsWith("sequence:") && slots.some((slot, slotIndex) => slotIndex !== index && slot.assignment === assignment)) {
      setFeedback("SEQUENCE ALREADY ASSIGNED · ONE EXECUTOR PER SEQUENCE");
      return;
    }
    const previous = slots[index]?.assignment;
    if (previous.startsWith("sequence:") && previous !== assignment) {
      const previousId = previous.slice(9);
      if (flashing[previousId]) void setFlash(previousId, false);
    }
    setSlots(current => current.map((slot, i) => i === index ? { ...slot, assignment } : slot));
  }

  async function execute(index: number, action: "go" | "back" | "pause" | "resume" | "stop") {
    const assignment = slots[index]?.assignment;
    if (!assignment || busySlots.includes(index)) return;
    setBusySlots(current => current.includes(index) ? current : [...current, index]);
    try {
      if (assignment.startsWith("scene:")) {
        if (action !== "go") return;
        const id = assignment.slice(6);
        const scene = scenes.find(item => item.id === id);
        await api.clearProgrammer();
        await api.recallScene(id, fadeSeconds);
        setFeedback(`GO · ${scene?.name ?? "SCENE"} · EXEC ${101 + index}`);
      } else if (assignment.startsWith("sequence:")) {
        const id = assignment.slice(9);
        const sequence = sequences.find(item => item.id === id);
        if (action === "go" || action === "back") await api.clearProgrammer();
        if (action === "stop" && flashing[id]) await setFlash(id, false);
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
      setBusySlots(current => current.filter(slotIndex => slotIndex !== index));
    }
  }

  const visibleSlots = slots.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
  return <section className="playback-dock" aria-label="Playback executors">
    <div className="playback-dock-head">
      <div className="playback-dock-title"><span className="playback-live-dot"/><strong>PLAYBACK</strong><small>EXECUTOR BANK · PAGE {page + 1}</small></div>
      <div className="playback-dock-feedback">{feedback}</div>
      <div className="playback-dock-page">
        <button aria-label="Previous executor page" disabled={page === 0} onClick={() => setPage(current => Math.max(0, current - 1))}><ChevronLeft size={13}/></button>
        <span>PAGE {page + 1} / {PAGE_COUNT}</span>
        <button aria-label="Next executor page" disabled={page === PAGE_COUNT - 1} onClick={() => setPage(current => Math.min(PAGE_COUNT - 1, current + 1))}><ChevronRight size={13}/></button>
      </div>
    </div>
    <div className="playback-executors">
      {visibleSlots.map((slot, localIndex) => {
        const index = page * PAGE_SIZE + localIndex;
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
            <button className="executor-go" disabled={!slot.assignment || busySlots.includes(index)} onClick={() => void execute(index, "go")} title="Go / Recall"><Play size={13}/><span>GO</span></button>
            {isScene ? null : <>
              <button disabled={!slot.assignment || busySlots.includes(index)} onClick={() => void execute(index, "back")} title="Previous cue"><ArrowDown size={12}/></button>
              <button disabled={!slot.assignment || busySlots.includes(index)} onClick={() => void execute(index, sequenceState?.paused ? "resume" : "pause")} title={sequenceState?.paused ? "Resume" : "Pause"}>{sequenceState?.paused ? <Play size={12}/> : <Pause size={12}/>}</button>
              <button disabled={!slot.assignment || busySlots.includes(index)} onClick={() => void execute(index, "stop")} title="Stop sequence"><Square size={11}/></button>
              <button className={flashing[id] ? "executor-flash active" : "executor-flash"} disabled={!sequenceState?.current_cue_number} title="Hold to flash; release to restore playback"
                onPointerDown={event => { event.currentTarget.setPointerCapture(event.pointerId); void setFlash(id, true); }}
                onPointerUp={() => void setFlash(id, false)}
                onPointerCancel={() => void setFlash(id, false)}
                onLostPointerCapture={() => void setFlash(id, false)}
                onPointerLeave={() => void setFlash(id, false)}
                onKeyDown={event => { if (event.key === " " || event.key === "Enter") { event.preventDefault(); if (!event.repeat) void setFlash(id, true); } }}
                onKeyUp={event => { if (event.key === " " || event.key === "Enter") { event.preventDefault(); void setFlash(id, false); } }}
                onBlur={() => void setFlash(id, false)}><Zap size={11}/><span>FLASH</span></button>
            </>}
          </div>
          <div className="executor-state">{isScene ? "SCENE RECALL" : sequenceState?.paused ? "PAUSED" : sequenceState?.current_cue_number ? `CUE ${sequenceState.current_cue_number}` : slot.assignment ? "READY" : "NOT ASSIGNED"}</div>
        </div>;
      })}
    </div>
  </section>;
}
