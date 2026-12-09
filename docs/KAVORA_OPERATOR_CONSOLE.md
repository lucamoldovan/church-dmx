# KAVORA operator console architecture

This document records the current operator-facing console structure and distinguishes working controls from planned desk features.

## Operator shell

- A persistent navigation rail switches between Live, Simple Desk, Patch, Fixture Grid, Programmer, Presets, Sequences, Scenes, Effects, and DMX Output workspaces.
- The system bar exposes engine connectivity, transport type, Grand Master, Blackout, and refresh.
- The bottom playback bank contains eight assignable on-screen executors (101–108). Sequence assignments have individual 0–100% faders resolved by the backend before HTP/LTP arbitration.
- Executor assignments are saved in the current browser profile. A scene assignment recalls the scene using the configured fade time. A sequence assignment supports Go, Back, Pause/Resume, and Stop through the existing sequence transport API.
- The command line remains available in each workspace.

## Working areas

| Workspace | Current operation |
| --- | --- |
| Live | Fixture selection grid, programmer, scenes, and sequence editing/transport |
| Simple Desk | Fixture faders or 32-channel DMX pages, universe selection, zero-all, blackout |
| Patch | Add/edit/delete fixtures, import/export patch, universe monitor |
| Fixture Grid | Ordered fixture selection, layout setup, Z layers, zoom |
| Programmer | Multi-fixture attribute editing using supported patched attributes |
| Presets | Persistent Dimmer, Position, Color, Beam, Focus and All attribute pools; store, update, apply to selected fixtures and delete |
| Sequences | Create sequences, record cues, cue list and sequence transport |
| Scenes | Record, recall and delete scene objects |
| Effects | Create and stop supported simulator effects |
| DMX Output | Inspect the current universe/channel output values |

## Design rules

- Prefer dense, aligned working surfaces and table/pool representations over dashboard cards.
- Use square or near-square geometry, restrained status colors, compact labels, clear focus/selection states, and predictable keyboard/mouse targets.
- Keep output state visible. Never imply physical transmission when the selected transport is the simulator.
- Every visible control must perform its labeled action or be clearly disabled; do not ship decorative controls that imply unsupported behavior.
- Keep domain operations in focused components and API modules rather than accumulating new console logic in the root application component.

## Known engineering limits

This is an actively developed console foundation, not a finished replacement for a commercial lighting desk.

- Output is still simulator-only; no Art-Net, sACN, or USB DMX transmission is enabled.
- Executor assignments remain browser-local and currently support eight slots on one page. Sequence slots have independent faders; scene slots do not yet have faders. Flash/Temp/Release, executor pages, and server-side assignment storage are not implemented. Sequence fader levels are currently in-memory server state and reset after a server restart.
- Programmer controls are currently slider-based. Full encoder banks, active/inactive layers, blind/preview, and programmer parts are not implemented.
- Preset pools now store absolute attribute values and apply them to compatible selected fixtures. Recipe/reference presets, preset references inside cues, per-fixture recipe transforms and preset playback faders remain future work.
- Executor assignments are still browser-local, limited to one eight-slot page, and not shared as part of the show. Sequence fader levels are in-memory and reset after a server restart. Scene executors do not yet have independent faders.
- The fixture profile editor currently supports manually defined channel maps; it is not yet a comprehensive manufacturer fixture library.

## Verification

Frontend build and backend tests are run by the repository GitHub Actions workflow. A successful frontend build verifies TypeScript and bundling; backend tests verify the Rust service. Neither is proof of real-world DMX output until hardware transports and hardware-in-the-loop tests are added.
