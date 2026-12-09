# Church DMX — Architecture Review and Product Roadmap

Status: design baseline for the next implementation phase.
Target: reliable, local-first church lighting console.
Branch reviewed: main.

## 1. Product direction

Build a real-time lighting console that is approachable for volunteers but has a professional programming model underneath. Borrow concepts, not UI complexity:

- grandMA3: patch, fixture groups, presets, cues, sequences, playback, phasers and priorities.
- Daslight 5: approachable scene/effect workflow, stacked FX, speed/size/phase controls, tap tempo and touch-friendly controls.
- Likey: quick, visual live operation and a low-friction operator workflow.

Out of scope for the first production milestone: 2D/3D stage visualizer, pixel mapping, audio-reactive analysis, timecode and remote multi-user programming.

## 2. Review of the current repository

The current React + TypeScript frontend and Rust + Axum + Tokio + SQLite backend are a sound prototype foundation. CI currently builds the frontend and runs Rust tests. The backend is loopback-bound by default, uses parameterized SQL, validates fixture address overlap, and has a simulator-only transport. The current app is not hardware-ready.

### Existing strengths
- Clear language split: React/TypeScript for UI, Rust for real-time engine and hardware I/O.
- SQLite persistence and JSON patch import/export.
- Basic fixture patch editor and 512-slot universe view.
- Scene snapshot recording, timed recall, blackout and grand master.
- Unit tests for address overlap, output scaling and fade channel interpolation.
- Hardware output is honestly marked as simulator-only.

### Important limitations and risks
1. The engine is currently an in-memory fixture map plus a few global values, not a layered lighting state engine.
2. Fixture personality is embedded in each patched fixture as name/attribute/value entries. There is no reusable fixture profile library, channel-function ranges, 16-bit attributes, wheel data, mode definitions or profile versioning.
3. Only a small fixed set of string channel attributes is supported. This cannot describe real fixtures robustly: multiple dimmers, CCT, CTO, UV, gobo, prism, focus, zoom, iris, macros, control channels, pan/tilt fine, etc.
4. A scene stores channel values keyed by fixture ID. It is not a cue in a sequence and has no tracking, timing per attribute, cue parts, follow/wait, loop or playback state.
5. Scene recall is a Tokio task interpolating at about 30 steps per second. It is a useful prototype but should be replaced by a single deterministic frame/tick engine and command queue. Cancellation and concurrent edits need explicit semantics.
6. The frontend polls every 2.5 seconds even though a WebSocket endpoint exists. Live control should use WebSocket events/state snapshots, with reconnect and resync.
7. Dragging a channel fader currently sends API updates while it moves. That can cause excessive database writes and event traffic. Live values must be in memory; persist deliberate programmer/store actions, not every rendered frame.
8. The fixture editor has no profile save/reuse, copy fixture, multi-select patch, auto-address workflow, channel-function editor or fixture library search.
9. There are no groups, palettes/presets, programmer/clear, cue lists, playback executors, effect instances, effect priorities or per-playback controls.
10. The output transport is only a simulator. There is no USB driver, Art-Net or sACN sender, output health monitor, frame scheduler or hardware discovery.
11. Persistence needs versioned migrations, transactional show-file save/load, backup/restore and schema validation. Patch import must validate all fixtures as a single transaction rather than leaving a partially imported patch.
12. The current UI is a single long dashboard with scroll-to-section navigation. As the feature set grows, this will become hard to operate. Move to dedicated workspaces and a persistent live/playback area.
13. Add integration tests for API behavior, persistence/restart, WebSocket reconnect, overlapping operations and output frame correctness. Add property tests for DMX address and effect math.

## 3. Target architecture

### Frontend
- React + TypeScript remains appropriate.
- Use explicit workspaces: Live, Patch, Groups, Presets, Effects, Cues, Playback, Output/Settings.
- Use WebSocket for state/event updates; HTTP REST for commands and resource editing.
- Keep a local optimistic programmer state for smooth fader interaction; debounce/coalesce network commands and never write every frame to SQLite.
- Touch-friendly playback buttons and large, configurable executor tiles.
- A compact always-visible status strip: output armed/offline, active interface, active universes, master, blackout, active playbacks and BPM.

### Backend
Split the Rust application into modules with clear boundaries:
- domain: fixture profiles, patched fixtures, groups, presets, cues, sequences, effects, playbacks and show file.
- programmer: temporary live values, selection, clear/store, blind/live editing.
- engine: deterministic frame clock, command queue, layer merger, fade/effect evaluation and output snapshots.
- effects: pure time-based effect functions and effect composition.
- playback: sequence state machines, cue transitions, priorities, speed/phase/size, go/back/pause/stop.
- output: transport trait and drivers (simulator first, then the exact USB interface, then Art-Net/sACN).
- persistence: SQLite repositories, schema migrations, atomic show-file save/load and backups.
- api: REST commands, WebSocket snapshots/events, validation and error reporting.

A single engine loop should own live state. UI and API handlers submit typed commands to it. The loop evaluates a complete frame at a fixed cadence (target 30–44 Hz initially), merges all layers, applies masters/blackout/limits, then sends one coherent DMX frame per configured universe to the output transport. Hardware I/O must never block UI/API handlers.

### Core data model
- FixtureProfile: manufacturer, model, mode, footprint, channel definitions, channel functions, capabilities, profile version and source.
- PatchedFixture: profile/mode reference, fixture label, universe, start address, orientation/inversions, per-fixture limits and optional position metadata.
- FixtureGroup: ordered fixture IDs and selection/order metadata.
- Preset: typed values for one attribute family (intensity, color, position, beam, focus, etc.), with references or absolute values.
- Cue: a snapshot/recipe of values plus fade, delay, follow, wait, tracking and cue-part data.
- Sequence: ordered cues and playback settings.
- EffectDefinition: reusable effect template with target attributes, waveform/steps, parameters and defaults.
- EffectInstance: effect definition + target group/fixtures + speed, size, phase, direction, width, offset and overrides.
- Playback: active sequence/effect, current cue/phase, fader, speed, priority, status and executor assignment.
- ShowFile: versioned manifest containing patch, groups, presets, effects, sequences, playback layouts and metadata.

Use typed enums/structured channel functions instead of arbitrary strings for attribute semantics. Preserve unknown imported channel functions so unsupported fixture data is not silently discarded.

## 4. How the effects engine should work

Do not build an effects engine as a pile of UI animations or hard-coded presets. Build a deterministic, composable engine that calculates fixture attribute values from elapsed time.

An effect instance has:
- target: one or more fixtures or a group;
- attribute: dimmer, color components, pan, tilt, zoom, etc.;
- generator: waveform, step sequence, chase or static mapping;
- parameters: speed, size/amplitude, center/offset, phase spread, direction, duty/width and phase;
- timing: free-running, BPM-synced or manual;
- blend: replace/absolute or add/relative, with explicit priority;
- limits: clamp to fixture/show limits and safe movement ranges.

### First effect generators
1. Sine — smooth breathing, dimmer waves and slow movement.
2. Triangle — linear up/down fades.
3. Saw/ramp — chase and sweep.
4. Square — alternating looks or controlled strobe patterns (with conservative defaults).
5. Step/chase — discrete sequences across fixtures.
6. Random — deterministic seeded random values, with controllable update rate.
7. Static/curve — user-editable value curves.

### Phase and fixture ordering
Every fixture gets a phase offset. Support all-together, evenly spread, mirrored, grouped/blocks and custom phase offset. Use group order as the default fixture order. This enables a wave to travel across front wash fixtures or alternate left/right groups without a stage visualizer.

### Effect composition and playback
Allow multiple effects to be stacked on a playback/FX rack. For example, a slow blue color cycle, a dimmer sine wave at a different phase and a subtle pan movement. Each effect writes only to its declared attributes. The layer merger resolves collisions based on playback priority and blend mode. A higher-priority manual programmer value should override an effect; clearing the programmer restores the underlying playback.

### Timing
Use monotonic elapsed time, not accumulated frame increments, to avoid drift. Provide BPM, tap tempo, beat division and phase reset. A paused effect freezes its phase; resume behavior is explicit. All effects should be reproducible in simulator tests by supplying a fixed clock/time.

### Safety and quality
- Clamp output to 0–255 and fixture-specific ranges.
- Do not interpolate discrete channel functions through unsafe intermediate values.
- Never allow a generic effect to target shutter/strobe/control channels by default.
- Provide a global effect stop/stomp action and per-playback stop.
- Test effect math independently from hardware and UI.

## 5. Output architecture and hardware

Define a DmxOutput interface that accepts complete 512-byte universe frames. Implement:
1. Simulator output with frame recording and a virtual channel monitor.
2. USB output only after exact make/model/firmware is identified and protocol is confirmed.
3. Art-Net and sACN as separate network transports, configurable per universe and network interface.

Do not assume all USB-DMX adapters use the same protocol. ENTTEC documentation distinguishes its products and describes the DMX USB Pro API; the exact device model must be identified before implementing a driver. The USB interface should be exclusively owned by this application while active.

Provide output states: Disconnected, Connected/Disarmed, Armed, Sending, Fault. Require explicit operator arming before physical output. Surface stale-frame/driver errors. Define and test what happens on app shutdown or output loss; blackout behavior must be explicit and must not be presented as a substitute for electrical safety.

## 6. Church-focused operator experience

Default workspaces:
- Live: immediate groups, intensity, color, position, blackout, master and active playback tiles.
- Patch: profile library, fixture editor, address map, duplicate/copy, auto-address and universe validation.
- Groups: user-defined groups such as front wash, stage wash, backlight, movers, practicals or choir.
- Presets: intensity, color, position and beam palettes.
- Effects: simple wizard (choose group, attribute, effect, speed, size, direction, phase) plus advanced controls.
- Cues: cue list editor with store/update, fade/delay/follow and cue order.
- Playback: configurable buttons/faders for sequences and effects; clear GO, pause, back, stop and flash actions.
- Output: simulator/hardware selection, universe routing, interface diagnostics, output arming and network settings.

Provide a simple mode by default and an advanced mode for detailed timing, priorities and effect parameters. Keep critical live controls visible and predictable.

## 7. Implementation order

### Phase 0 — Stabilize and test the foundation
- Add versioned DB migrations and transactional patch import.
- Replace per-slider persistence with in-memory commands and commit/store operations.
- Switch frontend to WebSocket updates with reconnect/resync.
- Add command validation, integration tests, API error display and show backup.
- Split backend modules before feature growth.

### Phase 1 — Proper fixture system
- Fixture profile library and user-created profiles.
- Channel functions/ranges and multi-attribute support.
- Patch editor with copy, auto-address, multiple selection and address map.
- Group creation and fixture ordering.
- Import/export profiles and patch.

### Phase 2 — Programmer and presets
- Select fixtures/groups.
- Live programmer values and Clear.
- Color, intensity, position and beam presets.
- Store/update presets and recall with transition timing.
- Programmer priority over playbacks.

### Phase 3 — Cues, sequences and playback
- Store looks as cues, not just independent scene blobs.
- Cue lists with GO, BACK, PAUSE and STOP.
- Fade/delay/follow/wait, tracking and cue priorities.
- Configurable playback/executor buttons and faders.

### Phase 4 — Effects engine
- Deterministic effect clock and frame engine.
- Sine/triangle/saw/square/step/random generators.
- Speed, size, phase, direction, spread and BPM sync.
- Stackable effect racks and playback priority/blending.
- Save effects as reusable templates and store them in cues.

### Phase 5 — Physical output
- Identify and implement the exact USB adapter.
- Hardware diagnostics and explicit output arming.
- Simulator-vs-hardware frame comparison and soak testing.
- Add Art-Net and sACN transports when useful to the installed network.

### Phase 6 — Polish
- Operator layouts, touch mode, keyboard shortcuts, MIDI/OSC mapping.
- Optional 2D visualizer only after real output and playback are stable.
- Later: timecode/audio sync if a real church workflow requires it.

## 8. Acceptance criteria before production-ready

- Restarting the app restores the complete show exactly.
- Patch import is all-or-nothing and rejects overlaps.
- No database writes occur on every engine frame or every slider pointer event.
- Every output universe emits a coherent 512-slot frame at a stable cadence.
- Blackout and master work for dimmer-only, RGB/RGBW and moving fixtures as defined by profile semantics.
- Manual programmer, presets, cues and effects resolve conflicts predictably.
- Effect output is deterministic under a test clock.
- Output disconnection/failure is visible and follows a tested safe policy.
- USB output is verified against the actual hardware and fixtures, not merely a successful serial write.
- A volunteer can select a group, set a look, store it and trigger it from a clearly labeled playback control without understanding advanced console terminology.

## 9. Immediate next engineering task

Implement Phase 0 before adding more UI features. This reduces the risk of building fixture groups, presets and effects on top of a state model that cannot reliably merge live edits, cue playback and hardware frames. Then implement the fixture profile/group model as the first user-facing feature.
