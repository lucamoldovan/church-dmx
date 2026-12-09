# KAVORA — Lighting Control

A professional, local-first DMX lighting console for venues, live events and production teams.

## Implemented

- React + TypeScript lighting desk
- Rust + Axum engine and SQLite persistence
- Editable fixture patch editor: name, universe, start address, channel count, channel names and channel attributes
- Starter fixture personalities: RGB, RGBW-style PAR, single dimmer and basic moving head
- DMX address validation and overlap detection per universe
- Multiple universes and a 512-slot-per-universe live monitor
- Per-channel live faders, grand master (scales dimmer and RGBW output) and software blackout (zeros light output while preserving movement/control channels)
- Scene recording, timed recall and scene deletion
- Owner-aware live attribute layers: fixture baseline, scene playback, programmer and effects
- Programmer Clear reveals the underlying playback instead of stopping it
- HTP intensity and LTP color/position resolution, plus Replace/Add/Multiply layer primitives
- Deterministic effect generators: sine, triangle, saw, square, step and seeded random
- Effect phase spread across ordered fixtures, quick templates and live start/stop controls
- A 30 Hz monotonic simulator frame loop that evaluates effects and submits complete 512-slot universe frames
- Versioned SQLite migrations that preserve existing prototype data
- Reusable fixture groups with validated membership and automatic cleanup when fixtures are deleted
- Cue sequences with sparse tracked values, automatic cue numbering, configurable fades and GO/BACK/PAUSE/RESUME/STOP transport
- Complete KAVORA show files (versioned JSON) export and validated atomic import for fixtures, scenes, groups, sequences and cues
- Atomic patch import: full-batch validation and transaction rollback on any conflict
- A consolidated dashboard snapshot endpoint to keep WebSocket-driven UI refreshes to one request
- REST API and WebSocket event stream
- Separate Sunday Mode and advanced Show Builder workspaces over the same engine
- Loopback-only API binding by default; request body limit and no permissive CORS

## Important hardware status

**The current output transport is still the simulator.** A fixed-cadence frame loop now evaluates the live layers and feeds a simulator output adapter, but the app does not yet transmit DMX over USB, Art-Net or sACN. Do not treat the interface as a live lighting console until a real output driver has been implemented and tested with the exact interface model and fixtures.

USB-DMX adapters do not share one universal protocol. ENTTEC Open DMX USB and DMX USB Pro use different output mechanisms. The USB Pro uses its documented serial packet protocol; Open DMX USB output timing is handled differently. Identify the exact model before selecting or enabling a driver.

## Development

Requirements: Node.js 20+, npm, Rust stable and Cargo.

Terminal 1:

```sh
cd backend
cargo run
```

Terminal 2, from the repository root:

```sh
npm install
npm run dev
```

Open `http://127.0.0.1:5173`. The API listens at `http://127.0.0.1:8787`.

The backend binds to loopback by default. Do not set `BIND_ADDRESS=0.0.0.0` or expose it to a LAN until authentication, authorization and deployment hardening are implemented.

## Patch and show files

Use **Export patch** to save fixture definitions and channel values as a JSON file. **Import patch** adds those fixtures to the current patch. Existing fixtures are not replaced; conflicting addresses are rejected by the backend.

Use **Export complete show** in Show Builder to save the patch, scenes, fixture groups and cue sequences together as a versioned KAVORA show file. **Import show** replaces the current show only after a confirmation prompt; the backend validates all references and address overlaps before a single SQLite transaction commits the replacement. Export a backup before importing a different show.

## Not yet implemented

- USB DMX output (requires exact adapter identification and testing)
- Art-Net and sACN output
- Reusable fixture personalities/profiles and full channel-function ranges
- Reusable attribute presets
- Configurable playback executor surfaces and fader modes
- Reusable fixture personality library with multiple modes, channel functions and 16-bit attributes
- Attribute presets/palettes, preset faders and configurable playback executors
- Persistent effect definitions and reusable effect presets
- Automatic scheduled backups, restore points and deeper hardware diagnostics
- USB DMX output, Art-Net and sACN transports
- Visualizer (intentionally out of scope for now)

## Safety

Test with simulator mode first. Verify fixture personalities, addresses and output behavior before connecting fixtures to a live service. Software blackout is an output override, not a substitute for safe electrical isolation or a physical emergency procedure.
