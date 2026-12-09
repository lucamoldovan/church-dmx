import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import type { Fixture } from "./types";

type Props = { fixtures: Fixture[]; selectedIds: string[]; onApplied: () => void };
const labels: Record<string, string> = {
  dimmer: "DIMMER", intensity: "INTENSITY", red: "RED", green: "GREEN", blue: "BLUE",
  white: "WHITE", amber: "AMBER", uv: "UV", cyan: "CYAN", magenta: "MAGENTA",
  lime: "LIME", warm_white: "WARM WHITE", cold_white: "COLD WHITE", pan: "PAN",
  pan_fine: "PAN FINE", tilt: "TILT", tilt_fine: "TILT FINE", focus: "FOCUS",
  zoom: "ZOOM", iris: "IRIS", gobo: "GOBO", prism: "PRISM", color_wheel: "COLOR WHEEL"
};

export function ProgrammerPanel({ fixtures, selectedIds, onApplied }: Props) {
  const [values, setValues] = useState<Record<string, number>>({});
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState("");
  const pendingWrites = useRef(0);
  const writeQueues = useRef<Record<string, Promise<void>>>({});
  const selected = useMemo(() => fixtures.filter(f => selectedIds.includes(f.id)), [fixtures, selectedIds]);
  useEffect(() => { setValues({}); }, [selectedIds]);
  const attributes = useMemo(() => {
    const found = new Set<string>();
    selected.forEach(f => f.channels.forEach(c => { if (labels[c.attribute]) found.add(c.attribute); }));
    return [...found].sort((a, b) => a.localeCompare(b));
  }, [selected]);
  function currentValue(attribute: string) {
    if (values[attribute] !== undefined) return values[attribute];
    const current = selected.flatMap(f => f.channels.filter(c => c.attribute === attribute).map(c => c.value));
    return current.length ? Math.round(current.reduce((sum, value) => sum + value, 0) / current.length) : 0;
  }
  async function apply(attribute: string, value: number) {
    setValues(current => ({ ...current, [attribute]: value }));
    pendingWrites.current += 1;
    setBusy(true);
    const previous = writeQueues.current[attribute] ?? Promise.resolve();
    const next = previous.catch(() => undefined).then(async () => {
      await Promise.all(selected.flatMap(f => f.channels.map((channel, index) =>
        channel.attribute === attribute ? api.setChannel(f.id, index, value) : Promise.resolve(undefined)
      )));
    });
    writeQueues.current[attribute] = next;
    try {
      await next;
      setFeedback("PROGRAMMER VALUES UPDATED");
      onApplied();
    } catch (error) {
      setFeedback(error instanceof Error ? error.message : "Could not update selected fixtures");
    } finally {
      pendingWrites.current = Math.max(0, pendingWrites.current - 1);
      setBusy(pendingWrites.current > 0);
    }
  }

  return <section className="panel programmer-panel">
    <div className="panel-header">
      <div><span className="eyebrow">LIVE PROGRAMMER · TEMPORARY VALUES</span><h3>Programmer</h3></div>
      <span className="programmer-count">{selected.length} FIXTURES SELECTED</span>
    </div>
    {!selected.length ? <div className="programmer-empty">Select fixtures in the Selection Grid to edit their attributes.</div> : <>
      <div className="programmer-targets">{selected.map((fixture, index) => <span key={fixture.id}>{index + 1}. {fixture.name}</span>)}</div>
      <div className="programmer-attributes">
        {attributes.length ? attributes.map(attribute => <div className="programmer-attribute" key={attribute}>
          <div className="programmer-attribute-heading"><strong>{labels[attribute]}</strong><span>ENCODER</span></div>
          <div className="programmer-encoder-row">
            <button type="button" disabled={busy || currentValue(attribute) <= 0} aria-label={`Decrease ${labels[attribute]}`}
              onClick={() => void apply(attribute, Math.max(0, currentValue(attribute) - 1))}>−</button>
            <input className="programmer-encoder-value" type="number" min="0" max="255" step="1"
              value={currentValue(attribute)} disabled={busy} aria-label={`${labels[attribute]} value`}
              onChange={event => setValues(current => ({ ...current, [attribute]: Math.max(0, Math.min(255, Number(event.target.value) || 0)) }))}
              onBlur={() => void apply(attribute, currentValue(attribute))}
              onKeyDown={event => { if (event.key === "Enter") event.currentTarget.blur(); }}/>
            <button type="button" disabled={busy || currentValue(attribute) >= 255} aria-label={`Increase ${labels[attribute]}`}
              onClick={() => void apply(attribute, Math.min(255, currentValue(attribute) + 1))}>+</button>
          </div>
          <input type="range" min="0" max="255" value={currentValue(attribute)} disabled={busy}
            onChange={event => void apply(attribute, Number(event.target.value))} aria-label={labels[attribute]}/>
          <div className="programmer-range-labels"><span>0</span><span>255</span></div>
        </div>) : <div className="programmer-empty">Selected fixtures do not share supported attributes.</div>}
      </div>
      <div className="programmer-footnote">Values are sent to the temporary programmer layer. They are not written into fixture patch definitions. {feedback && ` · ${feedback}`}</div>
    </>}
  </section>;
}
