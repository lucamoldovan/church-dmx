# KAVORA — Lighting Control

KAVORA is a local-first DMX lighting console project for live production. Its operator interface takes inspiration from the dense, hands-on workflows of grandMA3, Daslight 5 and QLC+, while keeping its own name and visual identity.

## Product and development references

- [Daslight 5 functional reference](docs/reference/DASLIGHT-5-FUNCTIONAL-REFERENCE.md) — feature inventory, workspace behavior, scene/effect models, Super Scenes, mappings, Touch, tools and UI interaction requirements.
- [Daslight parity implementation plan](docs/roadmap/DASLIGHT-PARITY-IMPLEMENTATION-PLAN.md) — KAVORA-specific UI specification, existing architecture constraints, staged roadmap and acceptance tests.

> **Hardware status:** KAVORA currently outputs to a simulator only. It does not transmit DMX over USB, Art-Net or sACN. Do not connect real fixtures expecting a signal.

## Console workspaces

- **Live** — fixture selection, programmer, fixture groups, cue sequences, scenes and live effects in one busking workspace.
- **Simple Desk** — direct channel control with 32-channel pages, universe selection and channel monitoring.
- **Patch** — fixture definitions, channel attributes, universe/start address validation and fixture groups.
- **Fixture Grid** — spatial selection with persistent X/Y/Z positions and multi-selection workflows.
- **Programmer** — numeric attribute entry, increment/decrement controls and continuous faders. Programmer values live in a temporary layer and do not rewrite fixture patch definitions.
- **Sequences** — tracked cue lists with GO/BACK/PAUSE/RESUME/STOP, cue recording, cue-name/fade/delay editing and safe cue deletion while stopped.
- **Presets** — persistent Dimmer, Position, Color, Beam, Focus and All attribute palettes; shutter/strobe and fixture-control channels are excluded for safety. Values are matched by semantic attribute, not by raw DMX channel offset.
- **Scenes** — record and recall complete or selected-fixture looks.
- **Effects** — deterministic sine, triangle, saw, square, step and seeded-random waveforms, group targeting, speed, size, center, phase, fixture spread and square duty.
- **DMX Output** — simulator universe monitoring and output status.

## Playback

The dock contains four browser-local executor pages with eight slots each (32 total). Slots can recall scenes or control sequences. Sequence executors expose GO, BACK, PAUSE/RESUME, STOP, an independent level and momentary FLASH.

Executor assignments, page selection and fader positions are stored in the browser's local storage. Sequence transport and fader state are currently keyed by sequence ID in the running backend; the same sequence cannot be assigned twice in the current UI. Server-side executor layouts and independent playback instances are not yet implemented.

## Engine and persistence

- React + TypeScript frontend.
- Rust + Axum + Tokio backend with SQLite persistence.
- Additive, versioned SQLite migrations.
- Fixture patch overlap validation per universe and atomic patch batch import.
- Owner-aware attribute layers with HTP/LTP and Replace/Add/Multiply behavior.
- Programmer, playback, effect and momentary FLASH layers are resolved independently.
- Playback faders scale dimmer/intensity, or RGB emitter channels only on fixtures without a dedicated intensity channel. Pan, tilt, shutter and control attributes are not scaled.
- Tracked cue sequences preserve unchanged attribute values between cues.
- Complete KAVORA show JSON includes patch, groups, scenes, sequences, cues (including cue delay), grid positions and optional preset pools.
- Show import replaces the SQLite show and grid data in one transaction, with rollback if any insert fails.
- Fixture personality edits remap stored scene/cue values by semantic channel; fixture deletion cleans up group, scene, cue, grid and preset references. Older show files without the optional preset field remain importable without deleting the persistent preset pool.
- REST API and WebSocket event stream.
- Loopback-only API binding by default, request body limit and no permissive CORS.
- Simulator frame loop runs at approximately 30 Hz and emits complete 512-slot universe frames.

## Development

Requirements: Node.js 20+, npm, Rust stable and Cargo.

Backend terminal:

```sh
cd backend
cargo run
```

Frontend terminal, from the repository root:

```sh
npm install
npm run dev
```

On Windows PowerShell, use `npm.cmd install` and `npm.cmd run dev` if script execution blocks `npm.ps1`.

Open `http://127.0.0.1:5173`. The API listens at `http://127.0.0.1:8787`.

The backend binds to loopback by default. Do not set `BIND_ADDRESS=0.0.0.0` or expose it to a LAN until authentication, authorization and deployment hardening are implemented.

## Hardware roadmap

USB-DMX adapters do not share one universal protocol. ENTTEC Open DMX USB and DMX USB Pro use different output mechanisms. Identify the exact adapter model before selecting or enabling a driver.

Before a hardware beta, KAVORA still needs:

- Art-Net and sACN output with explicit network-interface and universe configuration.
- A driver for the exact USB interface model, tested against real fixtures.
- Output arming, connection/fault states, stale-frame detection, safe shutdown and device-loss recovery.
- Reusable fixture personalities with multiple modes, channel-function ranges, 16-bit coarse/fine pairing, movement ranges and wheel metadata.
- Server-side executor layouts, independent playback instances, Temp/Release and crossfade.
- Programmer active/inactive layers, Off, Blind, Preview and programmer parts.
- Cue follow/wait, per-attribute timing, cue parts, loops and restart recovery.
- Full preset recipes/references and preset references inside cues.
- Multi-step phaser editing, direction/width/wings/blocks, BPM/tap-tempo, effect stacks and reusable templates.
- Automated API integration, restart-recovery, WebSocket reconnect and multi-hour simulator soak tests.
- Scheduled backups, restore points and recovery UX.

## Safety

Use simulator mode while developing. Verify fixture personalities, addresses and output behavior before connecting fixtures to a live service. Software blackout is an output override, not a substitute for safe electrical isolation or a physical emergency procedure.
