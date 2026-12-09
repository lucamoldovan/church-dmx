# KAVORA — Architecture Review and Product Roadmap

Status: design baseline for the next implementation phase.
Target: reliable, local-first professional lighting console.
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

### Current implementation status and remaining risks
1. The engine now has owner-aware attribute layers for fixture baseline, programmer, scene/cue playback and effects. HTP/LTP plus Replace/Add/Multiply are implemented and unit-tested. The simulator frame loop emits complete 512-slot frames at a fixed cadence.
2. Fixture personalities are still starter templates and per-fixture channel arrays. There is no reusable profile library, multiple modes, channel-function ranges, 16-bit attribute pairing, wheel data or profile versioning.
3. The attribute vocabulary is still limited. Real fixtures need structured support for CCT/CTO, gobo, prism, focus, zoom, iris, macros, control channels, pan/tilt fine and manufacturer-specific functions.
4. Cue sequences now support sparse tracking, automatic cue numbers, fade times and GO/BACK/PAUSE/RESUME/STOP. Attribute-level timing, follow/wait, cue parts, loops, tracking disable and sequence recovery after restart remain future work.
5. Scene and cue transitions are now owner-scoped and can coexist, but transitions still run as Tokio tasks. The long-term target remains a single deterministic engine clock and typed command queue owning all live state, fades and effects.
6. The frontend uses WebSocket events, reconnect/resync and a consolidated dashboard snapshot, with polling fallback. It still refreshes whole snapshots rather than consuming typed, versioned delta events.
7. Live fader values stay in memory; fader movement no longer writes fixture JSON to SQLite. Deliberate patch, scene, cue and show operations are persisted.
8. Fixture groups are persisted and can target effects. Fixture profiles, multi-select patching, copy/duplicate, auto-addressing and a proper channel-function editor remain to be built.
9. Programmer Clear, cue sequences and effects exist. Reusable attribute presets/palettes, preset faders, configurable playback executors and fader modes are still missing.
10. The output transport is simulator-only. USB DMX, Art-Net and sACN drivers, output arming, health states, network routing and hardware discovery remain unimplemented.
11. SQLite has additive migrations through schema version 4. Patch import is transactional; versioned KAVORA show files export/import fixtures, scenes, groups, sequences and cues with validation and atomic replacement. Scheduled backups, restore points and recovery/rollback UX remain future work.
12. Sunday Mode and Show Builder are separate workspaces over the same engine. The builder is still a vertically composed dashboard; it needs dedicated working surfaces and a persistent playback/executor area as the feature set grows.
13. CI covers frontend build and Rust unit tests. Add API integration tests, persistence/restart tests, WebSocket reconnect tests, overlapping playback tests, property tests and multi-hour simulator soak tests.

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

## 6. Volunteer-friendly operator experience

Default workspaces:
- Live: immediate groups, intensity, color, position, blackout, master and active playback tiles.
- Patch: profile library, fixture editor, address map, duplicate/copy, auto-address and universe validation.
- Groups: user-defined groups such as front wash, stage wash, backlight, movers, practicals or audience wash.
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


## 10. Confirmed product decisions — dual operator environments

Product decisions confirmed:
- Support both volunteers and an advanced programmer; do not force one interface complexity level on everyone.
- Use a hybrid workflow: quick one-touch operation for Sunday, with a conventional programmer workflow available for show preparation.
- Provide both ready-to-use effect presets and a full manual effect creator.

### One show, two environments

Sunday Mode and Show Builder are two workspaces over the same show data and the same playback/DMX engine. They are not separate applications, separate show files or separate copies of cues. A programmer creates and tests content in Show Builder, then deliberately publishes selected controls into a Sunday layout. Sunday operators see only the controls assigned to that layout.

### Sunday Mode — volunteer operation

Design for a volunteer who may not understand DMX, fixture attributes or console terminology:
- Full-screen, touch-friendly layout with large, clearly named controls.
- Configurable service sections / looks such as Welcome, Worship, Prayer, Message, Announcements and Closing. These are examples, not hard-coded workflow requirements.
- Each tile can trigger a cue, sequence, preset or approved effect playback.
- A small set of predictable controls: GO / previous where appropriate, master, blackout, and clearly visible active-look / output status.
- Optional confirmation for destructive or safety-sensitive actions; never hide output faults.
- No patch editor, raw channel values, fixture selection complexity or advanced effect parameters in the default Sunday view.
- Layouts can be tailored to the church's actual service and available operator screen.

### Show Builder — programmer operation

A dedicated workspace for the person preparing a show:
- Fixture patch, profiles, groups and fixture selection.
- Programmer with live values, clear, store and update.
- Attribute families and palettes for intensity, color, position, beam and other profile capabilities.
- Cue and sequence editor with timing, tracking and playback behavior.
- Effects library containing starter presets plus a manual creator.
- Effect creator controls for target group/fixtures, attribute, generator, speed, size/amplitude, center/offset, phase/spread, direction, width, BPM/beat division, blend and priority, with safe target filtering.
- Playback/executor layout editor to choose which cues, sequences and effects appear as volunteer-friendly Sunday tiles.
- Test/simulate the published Sunday layout before service.

### Setup — technical administration

Keep infrequent technical configuration separate from both operating environments:
- Fixture profiles and patch validation.
- DMX universe and output interface configuration.
- Simulator / hardware selection, diagnostics and explicit output arming.
- Show import/export, backups and restore.
- Network transport configuration when Art-Net or sACN is implemented.

### Publishing workflow

1. Open or create a show in Show Builder.
2. Patch fixtures and build groups/presets.
3. Create cues, sequences and effects; test them in the simulator.
4. Arrange selected playbacks into a Sunday layout with clear names and intentional button colors/icons.
5. Preview Sunday Mode using the actual volunteer layout.
6. Save a versioned show and publish the Sunday layout as part of that show.
7. On service day, open Sunday Mode. The same engine and show data are used; the operator cannot accidentally edit patching or effect definitions from the volunteer surface.

### Mode and safety rules

- Changing workspace must never stop, restart or silently alter active DMX output.
- Sunday Mode is an interaction simplification, not a separate lower-priority output engine.
- Output arming and fault state are global and visible in both environments.
- Blackout is always reachable, but must not be the only safety mechanism.
- Programmer overrides and playback priorities are resolved by the engine, not by frontend view state.
- A published Sunday layout references stable cue/sequence/effect IDs; renaming a display label must not break playback.
- Editing a show while it is live should have explicit update semantics. Do not silently replace active playback content mid-cue.

### Updated implementation order

1. Stabilize the state engine, persistence and command flow before growing the interface.
2. Build the fixture profile, patch and group foundation.
3. Implement programmer, presets, cues, sequences and playback.
4. Implement the deterministic effects engine and both preset/manual effect workflows.
5. Add the Show Builder playback-layout editor and Sunday Mode as two presentations of the same playback model.
6. Add verified physical output drivers and complete hardware safety/soak testing.
7. Polish volunteer touch operation, programmer shortcuts and setup workflows.

The two environments should be introduced as product-level workspaces once the underlying show, cue and playback IDs are stable. Avoid building a Sunday UI that is backed by temporary hard-coded buttons.


## 11. Busking and live programmer contract

The detailed operating model, layering semantics, executor behaviors and implementation slices are defined in [BUSKING_AND_PROGRAMMER.md](BUSKING_AND_PROGRAMMER.md). The Show Builder must include a Live/Busk workspace as well as dedicated programmer, preset, cue, effect and playback editing workspaces. Live busking must coexist with cue playback; it is not a separate mode that stops or replaces playback.
