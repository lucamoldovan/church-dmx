# Church DMX

A local-first, browser-operated DMX lighting controller for church production.

## Implemented

- React + TypeScript lighting desk
- Rust + Axum engine and SQLite persistence
- Editable fixture patch editor: name, universe, start address, channel count, channel names and channel attributes
- Starter fixture personalities: RGB, RGBW-style PAR, single dimmer and basic moving head
- DMX address validation and overlap detection per universe
- Multiple universes and a 512-slot-per-universe live monitor
- Per-channel live faders, grand master (scales dimmer and RGBW output) and software blackout (zeros light output while preserving movement/control channels)
- Scene recording, timed recall and scene deletion
- Continuous channel fades for dimmer, RGBW, pan and tilt; discrete channels switch at the end of the fade
- Patch export/import as versioned JSON
- REST API and WebSocket event stream
- Loopback-only API binding by default; request body limit and no permissive CORS

## Important hardware status

**The current output transport is still the simulator.** The app does not yet transmit DMX over USB, Art-Net or sACN. Do not treat the interface as a live lighting console until a real output driver has been implemented and tested with the exact interface model.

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

## Patch import/export

Use **Export patch** to save fixture definitions and channel values as a JSON file. **Import patch** adds those fixtures to the current patch. Existing fixtures are not replaced; conflicting addresses are rejected by the backend.

## Not yet implemented

- USB DMX output (requires exact adapter identification and testing)
- Art-Net and sACN output
- Fixture group management
- Dedicated playback executor / cue stacks
- Full show-file import/export including scene contents
- Backup/restore UI and deeper hardware diagnostics
- Visualizer and effects generator (intentionally out of scope for now)

## Safety

Test with simulator mode first. Verify fixture personalities, addresses and output behavior before connecting fixtures to a live service. Software blackout is an output override, not a substitute for safe electrical isolation or a physical emergency procedure.
