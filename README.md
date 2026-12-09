# Church DMX

A local-first, browser-operated DMX lighting controller for church production.

## V1 scope

- Fixture profiles and DMX patching
- Live fixture and attribute control
- Scene recording and recall with fades
- Basic playback slots
- Universe monitoring and blackout
- USB DMX, Art-Net and sACN transport adapters
- Local show storage and backups

The first implementation deliberately excludes visualizers and effect generators.

## Architecture

- **Frontend:** React, TypeScript, Vite
- **Backend:** Rust, Tokio, Axum
- **Storage:** SQLite
- **Control API:** REST + WebSocket
- **Output:** protocol adapters behind a transport abstraction

The backend owns the lighting state and DMX output. Browser clients are control surfaces; they never transmit DMX directly.

## Development

Requirements: Node.js 20+, npm, Rust stable and Cargo.

```sh
npm install
npm run dev
```

The development UI expects the Rust API at `http://127.0.0.1:8787`.

```sh
cd backend
cargo run
```

The API binds to loopback by default. LAN access must be explicitly configured and protected before enabling remote control.

## Hardware note

USB-to-DMX adapters do not share one universal protocol. V1 starts with a simulator and a transport abstraction. A hardware driver will only be enabled after the adapter's manufacturer/model and chipset/protocol are confirmed.

## Safety

Test with the simulator first. Confirm fixture personalities, addresses, DMX output behavior and blackout behavior before connecting fixtures to a live service. Blackout is an intensity/output override; it does not replace safe electrical isolation or a physical emergency procedure.
