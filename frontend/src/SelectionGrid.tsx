import { useEffect, useMemo, useState } from "react";
import type { MouseEvent } from "react";
import { api } from "./api";
import type { Fixture, GridPosition } from "./types";

type Props = {
  fixtures: Fixture[];
  selectedIds: string[];
  onSelectionChange: (ids: string[]) => void;
};

type Cell = { x: number; y: number; z: number };
const key = (x: number, y: number, z: number) => `${x}:${y}:${z}`;

function matricksGroups(ids: string[], group: number, wings: boolean) {
  if (!ids.length) return [];
  const count = Math.max(1, Math.min(ids.length, 32, group));
  const buckets = Array.from({ length: count }, () => [] as string[]);
  ids.forEach((id, index) => buckets[index % count].push(id));
  return buckets.map(bucket => {
    if (!wings || bucket.length < 3) return bucket;
    const mirrored: string[] = [];
    let left = 0;
    let right = bucket.length - 1;
    while (left <= right) {
      mirrored.push(bucket[left++]);
      if (left <= right) mirrored.push(bucket[right--]);
    }
    return mirrored;
  });
}

export function SelectionGrid({ fixtures, selectedIds, onSelectionChange }: Props) {
  const [positions, setPositions] = useState<GridPosition[]>([]);
  const [setup, setSetup] = useState(false);
  const [z, setZ] = useState(0);
  const [zoom, setZoom] = useState(1);
  const [dragId, setDragId] = useState<string | null>(null);
  const [cursor, setCursor] = useState<Cell>({ x: 0, y: 0, z: 0 });
  const [feedback, setFeedback] = useState("OPERATE · Click fixtures to select");
  const [group, setGroup] = useState(1);
  const [wings, setWings] = useState(false);
  const [step, setStep] = useState(0);
  const [editX, setEditX] = useState(0);
  const [editY, setEditY] = useState(0);
  const [editZ, setEditZ] = useState(0);

  useEffect(() => {
    let alive = true;
    api.grid().then(value => { if (alive) setPositions(value); })
      .catch(error => { if (alive) setFeedback(error instanceof Error ? error.message : "Grid unavailable"); });
    return () => { alive = false; };
  }, [fixtures]);

  const fixtureById = useMemo(() => new Map(fixtures.map(f => [f.id, f])), [fixtures]);
  const positionById = useMemo(() => new Map(positions.map(p => [p.fixture_id, p])), [positions]);
  const visible = positions.filter(p => p.z === z && fixtureById.has(p.fixture_id));
  const bounds = useMemo(() => {
    const all = visible.length ? visible : [{ x: 0, y: 0, z }];
    const minX = Math.min(0, ...all.map(p => p.x));
    const maxX = Math.max(7, ...all.map(p => p.x));
    const minY = Math.min(0, ...all.map(p => p.y));
    const maxY = Math.max(3, ...all.map(p => p.y));
    return { minX, maxX, minY, maxY, columns: maxX - minX + 1, rows: maxY - minY + 1 };
  }, [visible, z]);
  const cells = useMemo(() => {
    const map = new Map<string, GridPosition>();
    visible.forEach(p => map.set(key(p.x, p.y, p.z), p));
    return map;
  }, [visible]);
  const transformed = useMemo(() => matricksGroups(selectedIds, group, wings), [selectedIds, group, wings]);
  const activeSubselection = new Set(transformed.length ? transformed[step % transformed.length] : []);

  useEffect(() => {
    const first = selectedIds.length ? positionById.get(selectedIds[0]) : undefined;
    if (first) { setEditX(first.x); setEditY(first.y); setEditZ(first.z); }
  }, [selectedIds, positionById]);

  async function commit(next: GridPosition[]) {
    const previous = positions;
    setPositions(next);
    try {
      const saved = await api.saveGrid(next);
      setPositions(saved);
      setFeedback("GRID POSITIONS SAVED");
    } catch (error) {
      setPositions(previous);
      setFeedback(error instanceof Error ? error.message : "Could not save grid positions");
    }
  }

  function selectFixture(id: string, event: MouseEvent) {
    if (setup) return;
    if (event.shiftKey && selectedIds.length) {
      const anchor = positionById.get(selectedIds[selectedIds.length - 1]);
      const target = positionById.get(id);
      if (anchor && target && anchor.z === target.z) {
        const ids = positions.filter(p => p.z === z && p.x >= Math.min(anchor.x, target.x) && p.x <= Math.max(anchor.x, target.x)
          && p.y >= Math.min(anchor.y, target.y) && p.y <= Math.max(anchor.y, target.y))
          .sort((a, b) => a.y - b.y || a.x - b.x).map(p => p.fixture_id);
        onSelectionChange(ids);
        return;
      }
    }
    if (event.ctrlKey || event.metaKey) {
      onSelectionChange(selectedIds.includes(id) ? selectedIds.filter(item => item !== id) : [...selectedIds, id]);
    } else {
      onSelectionChange([id]);
    }
  }

  function dropAt(x: number, y: number) {
    if (!dragId) return;
    const source = positionById.get(dragId);
    if (!source) return;
    const dx = x - source.x;
    const dy = y - source.y;
    const moving = (selectedIds.includes(dragId) ? selectedIds : [dragId]).filter(id => positionById.has(id));
    const movingSet = new Set(moving);
    const targets = new Set(moving.map(id => {
      const p = positionById.get(id)!;
      return key(p.x + dx, p.y + dy, p.z);
    }));
    const occupied = positions.find(p => targets.has(key(p.x, p.y, p.z)) && !movingSet.has(p.fixture_id));
    if (occupied) {
      setFeedback(`CELL OCCUPIED · ${fixtureById.get(occupied.fixture_id)?.name ?? "Fixture"}`);
      setDragId(null);
      return;
    }
    const next = positions.map(p => movingSet.has(p.fixture_id) ? { ...p, x: p.x + dx, y: p.y + dy } : p);
    setDragId(null);
    void commit(next);
  }

  function applyCoordinates() {
    if (!selectedIds.length) return;
    const first = positionById.get(selectedIds[0]);
    if (!first) return;
    const moving = selectedIds.filter(id => positionById.has(id));
    const movingSet = new Set(moving);
    const dx = editX - first.x;
    const dy = editY - first.y;
    const dz = editZ - first.z;
    const targets = new Set(moving.map(id => {
      const p = positionById.get(id)!;
      return key(p.x + dx, p.y + dy, p.z + dz);
    }));
    const occupied = positions.find(p => targets.has(key(p.x, p.y, p.z)) && !movingSet.has(p.fixture_id));
    if (occupied) { setFeedback("COORDINATE MOVE BLOCKED · TARGET CELL OCCUPIED"); return; }
    void commit(positions.map(p => movingSet.has(p.fixture_id) ? { ...p, x: p.x + dx, y: p.y + dy, z: p.z + dz } : p));
  }

  function stepFixture(direction: -1 | 1) {
    const ordered = visible.slice().sort((a, b) => a.y - b.y || a.x - b.x).map(p => p.fixture_id);
    if (!ordered.length) return;
    const current = selectedIds[0];
    const index = Math.max(0, ordered.indexOf(current));
    onSelectionChange([ordered[(index + direction + ordered.length) % ordered.length]]);
  }

  const allZ = [...new Set(positions.map(p => p.z))].sort((a, b) => a - b);
  const gridCells = [];
  for (let y = bounds.minY; y <= bounds.maxY; y++) {
    for (let x = bounds.minX; x <= bounds.maxX; x++) gridCells.push({ x, y, position: cells.get(key(x, y, z)) });
  }

  return <section className="panel selection-grid-panel" id="selection-grid-panel">
    <div className="panel-header grid-panel-header">
      <div><span className="eyebrow">SPATIAL PROGRAMMING</span><h3>Selection Grid</h3></div>
      <div className="grid-toolbar">
        <button className={setup ? "secondary-button grid-mode setup" : "secondary-button grid-mode"} onClick={() => { setSetup(!setup); setFeedback(!setup ? "SETUP · Drag fixtures to reposition" : "OPERATE · Click fixtures to select"); }}>{setup ? "✓ SETUP" : "OPERATE"}</button>
        <button className="secondary-button" onClick={() => setZoom(v => Math.max(.65, +(v - .1).toFixed(2)))} aria-label="Zoom out">−</button>
        <span className="grid-zoom">{Math.round(zoom * 100)}%</span>
        <button className="secondary-button" onClick={() => setZoom(v => Math.min(1.5, +(v + .1).toFixed(2)))} aria-label="Zoom in">+</button>
        <button className="secondary-button" onClick={() => setZoom(1)}>FIT</button>
        {setup && <div className="grid-coordinate-editor"><label>X <input type="number" min={-32} max={32} value={editX} onChange={e => setEditX(Number(e.target.value))}/></label><label>Y <input type="number" min={-32} max={32} value={editY} onChange={e => setEditY(Number(e.target.value))}/></label><label>Z <input type="number" min={-32} max={32} value={editZ} onChange={e => setEditZ(Number(e.target.value))}/></label><button className="secondary-button" disabled={!selectedIds.length} onClick={applyCoordinates}>MOVE SELECTED</button></div>}
      </div>
    </div>
    <div className="grid-subbar">
      <label>LAYOUT Z <select value={z} onChange={e => setZ(Number(e.target.value))}>{allZ.map(layer => <option key={layer} value={layer}>{layer}</option>)}</select></label>
      <span>ORIGIN 0 / 0</span><span>SELECTED {selectedIds.length}</span><span>{setup ? "POSITION EDIT" : "SELECTION MODE"}</span>
      <span className="grid-feedback">{feedback}</span>
    </div>
    <div className="selection-grid-viewport" onWheel={event => { if (event.ctrlKey) { event.preventDefault(); setZoom(value => Math.max(.65, Math.min(1.5, +(value + (event.deltaY < 0 ? .05 : -.05)).toFixed(2)))); } }}>
      <div className="selection-grid-canvas" style={{ transform: `scale(${zoom})`, transformOrigin: "top left" }}>
        <div className="selection-grid" style={{ gridTemplateColumns: `repeat(${bounds.columns}, 88px)`, gridTemplateRows: `repeat(${bounds.rows}, 66px)` }}>
          {gridCells.map(cell => {
            const fixture = cell.position ? fixtureById.get(cell.position.fixture_id) : undefined;
            const selected = fixture ? selectedIds.includes(fixture.id) : false;
            const active = fixture && activeSubselection.has(fixture.id);
            return <div key={key(cell.x, cell.y, z)} className={cell.x === 0 && cell.y === 0 ? "grid-cell origin-cell" : "grid-cell"}
              onDragOver={event => { if (setup) event.preventDefault(); }}
              onDrop={event => { event.preventDefault(); dropAt(cell.x, cell.y); }}
              onClick={event => {
                if (fixture) { selectFixture(fixture.id, event); return; }
                setCursor({ x: cell.x, y: cell.y, z });
                if (!setup && (event.ctrlKey || event.metaKey)) setFeedback(`CURSOR · ${cell.x} / ${cell.y}`);
              }}>
              {fixture ? <button draggable={setup} onDragStart={event => { event.dataTransfer.setData("text/plain", fixture.id); setDragId(fixture.id); }}
                onDragEnd={() => setDragId(null)}
                onClick={event => { event.stopPropagation(); selectFixture(fixture.id, event); }}
                className={`grid-fixture-tile${selected ? " selected" : ""}${active ? " active-step" : ""}${setup ? " draggable" : ""}`}
                title={`${fixture.name} · X ${cell.x} Y ${cell.y} Z ${z}`}>
                <strong>{fixture.name}</strong><small>{fixture.channels.length} CH · U{fixture.universe}</small><span className="grid-tile-index">{selected ? selectedIds.indexOf(fixture.id) + 1 : fixture.address}</span>
              </button> : <div className={cursor.x === cell.x && cursor.y === cell.y && cursor.z === z ? "grid-empty cursor" : "grid-empty"}>
                <span>{cell.x},{cell.y}</span>
              </div>}
              {cell.x === 0 && cell.y === 0 && <span className="grid-origin-label">ORIGIN</span>}
            </div>;
          })}
        </div>
      </div>
    </div>
    <div className="grid-bottom-bar">
      <div className="grid-selection-actions">
        <button onClick={() => onSelectionChange(fixtures.map(f => f.id))}>ALL</button>
        <button onClick={() => onSelectionChange([])}>CLEAR</button>
        <button onClick={() => onSelectionChange(fixtures.filter(f => !selectedIds.includes(f.id)).map(f => f.id))}>INVERT</button>
        <button onClick={() => onSelectionChange(selectedIds.filter((_, i) => i % 2 === 0))}>ODD</button>
        <button onClick={() => onSelectionChange(selectedIds.filter((_, i) => i % 2 === 1))}>EVEN</button>
        <button onClick={() => stepFixture(-1)}>PREV</button><button onClick={() => stepFixture(1)}>NEXT</button>
      </div>
      <div className="grid-matricks">
        <span className="eyebrow">MATRICKS · SELECTION DISTRIBUTION</span>
        <label>GROUP <input type="number" min="1" max="32" value={group} onChange={e => setGroup(Math.max(1, Math.min(32, Number(e.target.value) || 1)))}/></label>
        <label><input type="checkbox" checked={wings} onChange={e => setWings(e.target.checked)}/> WINGS</label>
        <button onClick={() => setStep(v => Math.max(0, v - 1))}>PREV</button>
        <button onClick={() => setStep(v => v + 1)}>NEXT</button>
        <span>STEP {transformed.length ? step % transformed.length + 1 : 0}/{transformed.length}</span>
      </div>
    </div>
    <div className="grid-footer-note">GRID POSITIONS ARE INDEPENDENT OF DMX PATCH ADDRESSES · {setup ? "SETUP MODE: drag selected fixtures together" : "CTRL/CMD CLICK: ADD OR REMOVE · SHIFT CLICK: RECTANGLE"}</div>
  </section>;
}
