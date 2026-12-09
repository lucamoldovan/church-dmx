# Church DMX

A local-first, browser-operated DMX lighting controller for church production.

## Current implementation

The first working slice currently provides:

- React + TypeScript control desk
- Rust + Axum API
- SQLite persistence for fixture definitions and recorded scenes
- Fixture creation with 1-based DMX patch validation and overlap detection
- Per-channel live control
- 512-slot-per-universe output buffer in simulator mode
- Grand master and software blackout
- Scene recording, recall and timed fades
- REST endpoints and a WebSocket event stream
- Loopback-only binding by default

**Important:** this is currently a simulator-backed prototype. It does not yet transmit DMX over USB, Art-Net or sACN. No physical output is enabled until the USB adapter model is identified and its driver is implemented and tested.

## Planned V1 scope

- Fixture profiles and editable channel personalities
- Multi-universe patching and monitoring
- USB DMX output for the confirmed adapter
- Art-Net and sACN output
- Groups and basic playback slots
- Scene editing, transitions and show import/export
- Local backups and diagnostics

The first release deliberately excludes visualizers and effects generators.

## Architecture

- **Frontend:** React, TypeScript, Vite
- **Backend:** Rust, Tokio, Axum
- **Storage:** SQLite via SQLx
- **Control API:** REST + WebSocket
- **Output:** simulator now; hardware transports added behind a backend interface

The backend owns the lighting state and output buffer. Browser clients are control surfaces; they never transmit DMX directly.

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

The backend binds to loopback by default. Do not expose it to a LAN until authentication, authorization and deployment hardening are implemented.

## Hardware note

USB-to-DMX adapters do not share one universal protocol. The exact manufacturer and model (and ideally chipset) must be confirmed before selecting a driver. The simulator is the only enabled output transport at this stage.

## Safety

Test with the simulator first. Confirm fixture personalities, addresses, DMX output behavior and blackout behavior before connecting fixtures to a live service. Software blackout is an output override, not a substitute for safe electrical isolation or a physical emergency procedure.
