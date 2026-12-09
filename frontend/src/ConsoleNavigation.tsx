import { Activity, Aperture, Bookmark, Boxes, CircleGauge, Command, Layers3, Lightbulb, Monitor, Radio, SlidersHorizontal, Sparkles, Zap } from "lucide-react";

export type ConsoleDestination = "live" | "desk" | "patch" | "grid" | "programmer" | "cues" | "looks" | "effects" | "dmx" | "presets";

interface ConsoleNavigationProps {
  active: ConsoleDestination;
  onNavigate: (destination: ConsoleDestination) => void;
}

const destinations: { id: ConsoleDestination; label: string; icon: typeof Zap; section?: string }[] = [
  { id: "live", label: "LIVE", icon: Activity },
  { id: "desk", label: "SIMPLE DESK", icon: SlidersHorizontal, section: "simple-desk-panel" },
  { id: "patch", label: "PATCH", icon: Lightbulb, section: "fixture-panel" },
  { id: "grid", label: "FIXTURE GRID", icon: Boxes, section: "selection-grid-panel" },
  { id: "programmer", label: "PROGRAMMER", icon: CircleGauge, section: "programmer-panel" },
  { id: "cues", label: "SEQUENCES", icon: Layers3, section: "sequences-panel" },
  { id: "presets", label: "PRESETS", icon: Bookmark, section: "presets-panel" },
  { id: "looks", label: "SCENES", icon: Monitor, section: "scenes-panel" },
  { id: "effects", label: "EFFECTS", icon: Sparkles, section: "effects-panel" },
  { id: "dmx", label: "DMX OUTPUT", icon: Radio, section: "fixture-panel" }
];

export function ConsoleNavigation({ active, onNavigate }: ConsoleNavigationProps) {
  return <aside className="console-nav-rail">
    <button className="console-brand" title="KAVORA lighting console" onClick={() => onNavigate("live")}>
      <span className="console-brand-mark"><Aperture size={21}/></span>
      <strong>K</strong>
    </button>
    <div className="console-nav-caption">CONSOLE</div>
    <nav className="console-nav-list" aria-label="Console workspaces">
      {destinations.map(item => {
        const Icon = item.icon;
        return <button key={item.id} title={item.label} aria-label={item.label}
          className={active === item.id ? "console-nav-button active" : "console-nav-button"}
          onClick={() => onNavigate(item.id)}>
          <Icon size={17}/><span>{item.label}</span>
        </button>;
      })}
    </nav>
    <div className="console-nav-bottom"><Command size={15}/><span>SHOW CONTROL</span></div>
  </aside>;
}

interface ConsoleTopBarProps {
  title: string;
  subtitle: string;
  online: boolean;
  transport: string;
  master: number;
  blackout: boolean;
  onMasterChange: (value: number) => void;
  onBlackout: () => void;
  onRefresh: () => void;
}

export function ConsoleTopBar({ title, subtitle, online, transport, master, blackout, onMasterChange, onBlackout, onRefresh }: ConsoleTopBarProps) {
  return <header className="console-topbar">
    <div className="console-title-block">
      <span className="console-overline">KAVORA / LIGHTING CONTROL SYSTEM</span>
      <div className="console-title-line"><h1>{title}</h1><span className="console-subtitle">{subtitle}</span></div>
    </div>
    <div className="console-topbar-tools">
      <div className="console-engine-state"><i className={online ? "online" : "offline"}/><span>{online ? "ENGINE ONLINE" : "ENGINE OFFLINE"}</span><small>{transport.toUpperCase()}</small></div>
      <div className="console-master">
        <label htmlFor="console-master-fader">GRAND MASTER</label>
        <input id="console-master-fader" type="range" min="0" max="100" value={master} onChange={event => onMasterChange(Number(event.target.value))}/>
        <strong>{master}%</strong>
      </div>
      <button className={blackout ? "console-blackout engaged" : "console-blackout"} onClick={onBlackout}><Zap size={15}/><span>{blackout ? "BLK ON" : "BLACKOUT"}</span></button>
      <button className="console-refresh" title="Refresh engine status" onClick={onRefresh}><Activity size={15}/></button>
    </div>
  </header>;
}
