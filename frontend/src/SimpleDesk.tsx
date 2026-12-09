import { useMemo, useState } from "react";
import { ChevronLeft, ChevronRight, Power, RotateCcw, Zap } from "lucide-react";
import type { Fixture, FixtureGroup, Scene, UniverseSnapshot } from "./types";
import { api } from "./api";

type DeskMode = "fixtures" | "channels";

interface SimpleDeskProps {
  fixtures: Fixture[];
  universes: UniverseSnapshot[];
  scenes: Scene[];
  groups: FixtureGroup[];
  selectedIds: string[];
  onSelectionChange: (ids: string[]) => void;
  onRefresh: () => void;
  fadeSeconds: number;
  onFadeChange: (value: number) => void;
  blackout: boolean;
  onBlackout: () => void;
}

interface DeskChannel {
  fixture: Fixture;
  channelIndex: number;
  address: number;
  name: string;
  value: number;
}

const PAGE_SIZE = 16;

export function SimpleDesk({
  fixtures, universes, scenes, groups, selectedIds, onSelectionChange,
  onRefresh, fadeSeconds, onFadeChange, blackout, onBlackout
}: SimpleDeskProps) {
  const [mode, setMode] = useState<DeskMode>("fixtures");
  const [page, setPage] = useState(0);
  const [universe, setUniverse] = useState(1);
  const [fixtureFilter, setFixtureFilter] = useState("all");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("READY · DIRECT CHANNEL CONTROL");
  const [master, setMaster] = useState(100);

  const availableUniverses = useMemo(() => [...new Set(fixtures.map(f => f.universe))].sort((a,b) => a-b), [fixtures]);
  const selectedFixtures = useMemo(() => {
    const ids = new Set(selectedIds);
    return fixtures.filter(f => ids.has(f.id));
  }, [fixtures, selectedIds]);
  const visibleFixtures = useMemo(() => {
    const source = fixtureFilter === "selected" ? selectedFixtures
      : fixtureFilter === "all" ? fixtures
      : fixtures.filter(f => groups.find(g => g.id === fixtureFilter)?.fixture_ids.includes(f.id));
    return source;
  }, [fixtureFilter, fixtures, groups, selectedFixtures]);

  const pageChannels = useMemo(() => {
    const first = page * PAGE_SIZE + 1;
    const last = first + PAGE_SIZE - 1;
    const result: DeskChannel[] = [];
    fixtures.filter(f => f.universe === universe).forEach(fixture => {
      fixture.channels.forEach((channel, channelIndex) => {
        const address = fixture.address + channelIndex;
        if (address >= first && address <= last) result.push({ fixture, channelIndex, address, name: channel.name, value: channel.value });
      });
    });
    return result.sort((a,b) => a.address - b.address);
  }, [fixtures, page, universe]);

  async function setValue(item: DeskChannel, value: number) {
    setMessage(`SENDING · U${item.fixture.universe} / ${item.address} · ${value}`);
    try {
      await api.setChannel(item.fixture.id, item.channelIndex, value);
      setMessage(`OK · ${item.fixture.name} / ${item.name} = ${value}`);
      onRefresh();
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "CHANNEL UPDATE FAILED");
    }
  }

  async function setFixtureAttribute(fixture: Fixture, attribute: string, value: number) {
    const matches = fixture.channels.map((channel, index) => ({ channel, index })).filter(x => x.channel.attribute === attribute);
    if (!matches.length) return;
    try {
      await Promise.all(matches.map(x => api.setChannel(fixture.id, x.index, value)));
      onRefresh();
      setMessage(`OK · ${fixture.name} · ${attribute.toUpperCase()} ${value}`);
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "FIXTURE UPDATE FAILED");
    }
  }

  async function releaseAll() {
    setBusy(true);
    try {
      await Promise.all(fixtures.flatMap(f => f.channels.map((_, i) => api.setChannel(f.id, i, 0))));
      onRefresh();
      setMessage("ALL PATCHED CHANNELS RELEASED");
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "RELEASE FAILED");
    } finally { setBusy(false); }
  }

  const pageCount = Math.max(1, Math.ceil(512 / PAGE_SIZE));
  const universeValues = universes.find(u => u.universe === universe)?.values ?? [];

  return (
    <section className="panel simple-desk" id="simple-desk-panel">
      <div className="panel-header">
        <div><span className="eyebrow">TRADITIONAL DMX CONTROL</span><h3>Simple Desk</h3></div>
        <div className="simple-desk-status">{fixtures.length} FIXTURES · {availableUniverses.length} UNIVERSES</div>
      </div>
      <div className="desk-toolbar">
        <div className="desk-mode-switch">
          <button className={mode === "fixtures" ? "active" : ""} onClick={() => setMode("fixtures")}>FIXTURE FADERS</button>
          <button className={mode === "channels" ? "active" : ""} onClick={() => setMode("channels")}>DMX CHANNELS</button>
        </div>
        <label className="desk-select">GROUP
          <select value={fixtureFilter} onChange={e => setFixtureFilter(e.target.value)}>
            <option value="all">All fixtures</option>
            <option value="selected">Current selection</option>
            {groups.map(group => <option key={group.id} value={group.id}>{group.name}</option>)}
          </select>
        </label>
        <label className="desk-fade">FADE
          <input type="number" min="0" max="60" step="0.5" value={fadeSeconds} onChange={e => onFadeChange(Math.max(0, Math.min(60, Number(e.target.value))))}/>
          <span>s</span>
        </label>
        <button className="desk-danger" disabled={busy || !fixtures.length} onClick={() => void releaseAll()}><RotateCcw size={13}/> RELEASE ALL</button>
        <button className={blackout ? "desk-blackout active" : "desk-blackout"} onClick={onBlackout}><Power size={14}/> BLACKOUT</button>
      </div>

      {mode === "fixtures" ? (
        <div className="desk-fixture-table">
          <div className="desk-table-head"><span>FIXTURE / PATCH</span><span>DIMMER</span><span>RED</span><span>GREEN</span><span>BLUE</span><span>SELECT</span></div>
          {visibleFixtures.length === 0 ? <div className="empty-state compact">No fixtures in this selection.</div> : visibleFixtures.map(fixture => {
            const dimmer = fixture.channels.find(c => c.attribute === "dimmer" || c.attribute === "intensity");
            const red = fixture.channels.find(c => c.attribute === "red");
            const green = fixture.channels.find(c => c.attribute === "green");
            const blue = fixture.channels.find(c => c.attribute === "blue");
            const chosen = selectedIds.includes(fixture.id);
            return <div className={chosen ? "desk-fixture-row selected" : "desk-fixture-row"} key={fixture.id}>
              <button className="desk-fixture-name" onClick={() => onSelectionChange(chosen ? selectedIds.filter(id => id !== fixture.id) : [...selectedIds, fixture.id])}>
                <strong>{fixture.name}</strong><small>U{fixture.universe} · {fixture.address} · {fixture.channels.length} CH</small>
              </button>
              {[["dimmer",dimmer],["red",red],["green",green],["blue",blue]].map(([attribute, channel]) => {
                const ch = channel as typeof dimmer;
                return <div className="desk-mini-fader" key={attribute as string}>
                  {ch ? <><input aria-label={`${fixture.name} ${attribute}`} type="range" min="0" max="255" value={ch.value} onChange={e => void setFixtureAttribute(fixture, attribute as string, Number(e.target.value))}/><b>{ch.value}</b></> : <span className="desk-na">—</span>}
                </div>;
              })}
              <button className={chosen ? "desk-select-toggle on" : "desk-select-toggle"} onClick={() => onSelectionChange(chosen ? selectedIds.filter(id => id !== fixture.id) : [...selectedIds, fixture.id])}>{chosen ? "SEL" : "—"}</button>
            </div>;
          })}
        </div>
      ) : (
        <>
          <div className="desk-channel-toolbar">
            <label>UNIVERSE <select value={universe} onChange={e => { setUniverse(Number(e.target.value)); setPage(0); }}>{availableUniverses.map(u => <option key={u} value={u}>{u}</option>)}</select></label>
            <button className="secondary-button" disabled={page === 0} onClick={() => setPage(p => Math.max(0,p-1))}><ChevronLeft size={14}/> PREVIOUS</button>
            <strong>PAGE {page + 1} / {pageCount} · CH {page * PAGE_SIZE + 1}–{(page + 1) * PAGE_SIZE}</strong>
            <button className="secondary-button" disabled={page >= pageCount - 1} onClick={() => setPage(p => Math.min(pageCount - 1,p+1))}>NEXT <ChevronRight size={14}/></button>
          </div>
          <div className="desk-channel-grid">
            {Array.from({ length: PAGE_SIZE }, (_, offset) => {
              const address = page * PAGE_SIZE + offset + 1;
              const item = pageChannels.find(channel => channel.address === address);
              const value = universeValues[address - 1] ?? item?.value ?? 0;
              return <div className={item ? "desk-channel-strip patched" : "desk-channel-strip"} key={address}>
                <div className="desk-channel-address">CH {address}</div>
                {item ? <><strong title={item.fixture.name}>{item.fixture.name}</strong><small>{item.name}</small><input aria-label={`DMX channel ${address}`} type="range" min="0" max="255" value={value} onChange={e => void setValue(item, Number(e.target.value))}/><b>{value}</b></> : <div className="desk-unpatched">UNPATCHED</div>}
              </div>;
            })}
          </div>
        </>
      )}

      <div className="desk-playback">
        <div className="desk-playback-title"><Zap size={14}/> CUE / SCENE PLAYBACK</div>
        {scenes.length ? scenes.map(scene => <button key={scene.id} className="desk-scene-go" onClick={async () => {
          try { await api.recallScene(scene.id, fadeSeconds); setMessage(`GO · ${scene.name}`); onRefresh(); }
          catch (error) { setMessage(error instanceof Error ? error.message : "SCENE RECALL FAILED"); }
        }}><span>{scene.name}</span><b>GO</b></button>) : <span className="desk-empty-scenes">No scenes stored yet.</span>}
      </div>
      <div className="desk-status-line"><span>{message}</span><span>SIMULATOR · GRAND MASTER {master}%</span></div>
    </section>
  );
}
