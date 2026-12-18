import { useEffect, useMemo, useRef, useState } from "react";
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

const PAGE_SIZE = 32;

export function SimpleDesk({
  fixtures, universes, scenes, groups, selectedIds, onSelectionChange,
  onRefresh, fadeSeconds, onFadeChange, blackout, onBlackout
}: SimpleDeskProps) {
  const [mode, setMode] = useState<DeskMode>("fixtures");
  const [page, setPage] = useState(0);
  const [universe, setUniverse] = useState(1);
  const [fixtureFilter, setFixtureFilter] = useState("all");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("READY · LIVE MIXER");
  const [drafts, setDrafts] = useState<Record<string, number>>({});
  const draftsRef = useRef<Record<string, number>>({});
  const [mixerLevel, setMixerLevel] = useState(0);
  const mixerLevelRef = useRef(0);

  const availableUniverses = useMemo(() => [...new Set(fixtures.map(f => f.universe))].sort((a,b) => a-b), [fixtures]);
  const activeUniverse = availableUniverses.includes(universe) ? universe : (availableUniverses[0] ?? 1);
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

  const mixerFixtures = visibleFixtures;
  useEffect(() => {
    const next: Record<string, number> = {};
    fixtures.forEach(fixture => fixture.channels.forEach((channel, index) => {
      next[`${fixture.id}:${index}`] = channel.value;
    }));
    draftsRef.current = next;
    setDrafts(next);
  }, [fixtures]);
  useEffect(() => {
    const levels = mixerFixtures.flatMap(fixture => fixture.channels
      .filter(channel => channel.attribute === "dimmer" || channel.attribute === "intensity")
      .map(channel => channel.value));
    const average = levels.length ? Math.round(levels.reduce((sum, value) => sum + value, 0) / levels.length) : 0;
    mixerLevelRef.current = average;
    setMixerLevel(average);
  }, [fixtureFilter, fixtures, selectedIds]);
  const pageChannels = useMemo(() => {
    const first = page * PAGE_SIZE + 1;
    const last = first + PAGE_SIZE - 1;
    const result: DeskChannel[] = [];
    fixtures.filter(f => f.universe === activeUniverse).forEach(fixture => {
      fixture.channels.forEach((channel, channelIndex) => {
        const address = fixture.address + channelIndex;
        if (address >= first && address <= last) result.push({ fixture, channelIndex, address, name: channel.name, value: channel.value });
      });
    });
    return result.sort((a,b) => a.address - b.address);
  }, [fixtures, page, activeUniverse]);

  function changeValue(item: DeskChannel, value: number) {
    const key = `${item.fixture.id}:${item.channelIndex}`;
    draftsRef.current = { ...draftsRef.current, [key]: value };
    setDrafts(draftsRef.current);
  }

  async function setValue(item: DeskChannel, value: number) {
    const key = `${item.fixture.id}:${item.channelIndex}`;
    if ((draftsRef.current[key] ?? item.value) === item.value && value === item.value) return;
    draftsRef.current = { ...draftsRef.current, [key]: value };
    setDrafts(draftsRef.current);
    setMessage(`SENDING · U${item.fixture.universe} / ${item.address} · ${value}`);
    try {
      await api.setChannel(item.fixture.id, item.channelIndex, value);
      setMessage(`OK · ${item.fixture.name} / ${item.name} = ${value}`);
      onRefresh();
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "CHANNEL UPDATE FAILED");
    }
  }

  async function clearProgrammer() {
    setBusy(true);
    try {
      await api.clearProgrammer();
      setMessage("PROGRAMMER CLEARED · PLAYBACK LAYERS VISIBLE");
      onRefresh();
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "PROGRAMMER CLEAR FAILED");
    } finally { setBusy(false); }
  }

  async function commitMixerLevel(value = mixerLevelRef.current) {
    const targets = mixerFixtures.flatMap(fixture => fixture.channels.map((channel, index) => ({
      fixture, index, channel
    })).filter(item => item.channel.attribute === "dimmer" || item.channel.attribute === "intensity"));
    if (!targets.length) { setMessage("NO DIMMER CHANNELS IN THIS MIXER SELECTION"); return; }
    setBusy(true);
    try {
      await Promise.all(targets.map(({ fixture, index }) => api.setChannel(fixture.id, index, value)));
      setMessage(`GROUP LEVEL · ${fixtureFilter === "all" ? "ALL FIXTURES" : fixtureFilter === "selected" ? "SELECTION" : groups.find(group => group.id === fixtureFilter)?.name ?? "GROUP"} · ${Math.round(value / 255 * 100)}%`);
      onRefresh();
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "GROUP LEVEL UPDATE FAILED");
    } finally { setBusy(false); }
  }

  async function zeroAllChannels() {
    setBusy(true);
    try {
      await Promise.all(fixtures.flatMap(f => f.channels.map((_, i) => api.setChannel(f.id, i, 0))));
      onRefresh();
      setMessage("ALL PATCHED CHANNELS SET TO ZERO");
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "RELEASE FAILED");
    } finally { setBusy(false); }
  }

  const pageCount = Math.max(1, Math.ceil(512 / PAGE_SIZE));
  const universeValues = universes.find(u => u.universe === activeUniverse)?.values ?? [];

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
        <button className="desk-danger" disabled={busy || !fixtures.length} onClick={() => void zeroAllChannels()}><RotateCcw size={13}/> ZERO ALL</button>
        <button className="secondary-button" disabled={busy} onClick={() => void clearProgrammer()}>CLEAR PROGRAMMER</button>
        <button className={blackout ? "desk-blackout active" : "desk-blackout"} onClick={onBlackout}><Power size={14}/> BLACKOUT</button>
      </div>

      <div className="live-mixer-strip">
        <div className="live-mixer-label"><strong>LIVE MIXER</strong><small>{mixerFixtures.length} FIXTURES · DIMMER / INTENSITY</small></div>
        <input aria-label="Selected group intensity" type="range" min="0" max="255" value={mixerLevel} disabled={busy || !mixerFixtures.some(fixture => fixture.channels.some(channel => channel.attribute === "dimmer" || channel.attribute === "intensity"))}
          onChange={event => { mixerLevelRef.current = Number(event.target.value); setMixerLevel(mixerLevelRef.current); }}
          onPointerUp={() => void commitMixerLevel()} onKeyUp={() => void commitMixerLevel()}/>
        <strong className="live-mixer-value">{Math.round(mixerLevel / 255 * 100)}%</strong>
        <button className="secondary-button" disabled={busy} onClick={() => { mixerLevelRef.current = 255; setMixerLevel(255); void commitMixerLevel(255); }}>FULL</button>
        <button className="secondary-button" disabled={busy} onClick={() => { mixerLevelRef.current = 0; setMixerLevel(0); void commitMixerLevel(0); }}>ZERO</button>
      </div>
      {mode === "fixtures" ? (
        <div className="desk-fixture-table">
          <div className="desk-table-head"><span>FIXTURE / PATCH</span><span>CHANNEL FADERS</span><span>SELECT</span></div>
          {visibleFixtures.length === 0 ? <div className="empty-state compact">No fixtures in this selection.</div> : visibleFixtures.map(fixture => {
            const chosen = selectedIds.includes(fixture.id);
            return <div className={chosen ? "desk-fixture-row selected" : "desk-fixture-row"} key={fixture.id}>
              <button className="desk-fixture-name" onClick={() => onSelectionChange(chosen ? selectedIds.filter(id => id !== fixture.id) : [...selectedIds, fixture.id])}>
                <strong>{fixture.name}</strong><small>U{fixture.universe} · {fixture.address} · {fixture.channels.length} CH</small>
              </button>
              <div className="desk-fixture-channel-bank">
                {fixture.channels.map((channel, channelIndex) => <div className="desk-fixture-channel" key={channelIndex}>
                  <span title={channel.name}>{channel.name}</span>
                  <input aria-label={`${fixture.name} ${channel.name}`} type="range" min="0" max="255" value={drafts[fixture.id + ":" + channelIndex] ?? channel.value}
                    onChange={e => changeValue({ fixture, channelIndex, address: fixture.address + channelIndex, name: channel.name, value: channel.value }, Number(e.target.value))}
                    onPointerUp={() => void setValue({ fixture, channelIndex, address: fixture.address + channelIndex, name: channel.name, value: channel.value }, draftsRef.current[fixture.id + ":" + channelIndex] ?? channel.value)}
                    onKeyUp={() => void setValue({ fixture, channelIndex, address: fixture.address + channelIndex, name: channel.name, value: channel.value }, draftsRef.current[fixture.id + ":" + channelIndex] ?? channel.value)}/>
                  <b>{drafts[fixture.id + ":" + channelIndex] ?? channel.value}</b>
                  <button title="Set channel to zero" onClick={() => { changeValue({ fixture, channelIndex, address: fixture.address + channelIndex, name: channel.name, value: channel.value }, 0); void setValue({ fixture, channelIndex, address: fixture.address + channelIndex, name: channel.name, value: channel.value }, 0); }}>0</button>
                </div>)}
              </div>
              <button className={chosen ? "desk-select-toggle on" : "desk-select-toggle"} onClick={() => onSelectionChange(chosen ? selectedIds.filter(id => id !== fixture.id) : [...selectedIds, fixture.id])}>{chosen ? "SEL" : "—"}</button>
            </div>;
          })}
        </div>
      ) : (
        <>
          <div className="desk-channel-toolbar">
            <label>UNIVERSE <select value={activeUniverse} onChange={e => { setUniverse(Number(e.target.value)); setPage(0); }}>{availableUniverses.map(u => <option key={u} value={u}>{u}</option>)}</select></label>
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
                {item ? <><strong title={item.fixture.name}>{item.fixture.name}</strong><small>{item.name}</small><input aria-label={`DMX channel ${address}`} type="range" min="0" max="255" value={drafts[item.fixture.id + ":" + item.channelIndex] ?? value} onChange={e => changeValue(item, Number(e.target.value))} onPointerUp={() => void setValue(item, draftsRef.current[item.fixture.id + ":" + item.channelIndex] ?? value)} onKeyUp={() => void setValue(item, draftsRef.current[item.fixture.id + ":" + item.channelIndex] ?? value)}/><b>{drafts[item.fixture.id + ":" + item.channelIndex] ?? value}</b></> : <div className="desk-unpatched">UNPATCHED</div>}
              </div>;
            })}
          </div>
        </>
      )}

      <div className="desk-playback">
        <div className="desk-playback-title"><Zap size={14}/> CUE / SCENE PLAYBACK</div>
        {scenes.length ? scenes.map(scene => <button key={scene.id} className="desk-scene-go" onClick={async () => {
          try { await api.clearProgrammer(); await api.recallScene(scene.id, fadeSeconds); setMessage(`GO · ${scene.name}`); onRefresh(); }
          catch (error) { setMessage(error instanceof Error ? error.message : "SCENE RECALL FAILED"); }
        }}><span>{scene.name}</span><b>GO</b></button>) : <span className="desk-empty-scenes">No scenes stored yet.</span>}
      </div>
      <div className="desk-status-line"><span>{message}</span><span>SIMULATOR OUTPUT · GRAND MASTER CONTROL ABOVE</span></div>
    </section>
  );
}
