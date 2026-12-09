# KAVORA release readiness

This checklist is intentionally conservative. A passing build is not proof of correct output on physical fixtures.

## Current development build

Implemented and covered by CI:
- Local-first React control surface and Rust engine.
- Dedicated operator workspaces for Live, Simple Desk, Patch, Fixture Grid, Programmer, Sequences, Presets, Scenes, Effects and DMX Output.
- Programmer/playback/effect attribute layers with HTP/LTP and Replace/Add/Multiply.
- Fixture patching, basic channel attributes, fixture groups and group-targeted effects.
- Scene snapshots and tracked cue sequences with GO/BACK/PAUSE/RESUME/STOP, cue-level fade/delay timing, plus stopped-state cue name/timing editing and cue deletion.
- Persistent attribute-aware preset pools (Dimmer, Position, Color, Beam, Focus and All), with cross-fixture attribute matching and complete-show export/import.
- Four-page executor bank (32 slots) with sequence GO/BACK/PAUSE/RESUME/STOP, independently resolved sequence faders, and momentary FLASH; faders scale intensity channels (or RGB emitters on RGB-only fixtures), never movement/control channels.
- Programmer numeric encoder-style value entry, nudge controls and continuous sliders.
- Phaser parameter controls for center, phase offset, fixture spread and square duty cycle, wired to the deterministic effect engine.
- Sine, triangle, saw, square, step and seeded-random effect generators.
- Complete-show JSON export/import with validation and transactional database replacement.
- Additive SQLite migrations; the default database selection preserves the larger existing legacy database during the product rename.
- Simulator-only output at a fixed 30 Hz cadence.

Verified checkpoint 61fadbab passed the frontend production build and all 55 Rust tests. Follow-up frontend work synchronizes visible executor status with the sequence sheet; check the latest CI run before treating that final UI adjustment as verified.

## Do not use this build to drive real fixtures yet

The only output transport is the simulator. The console does not currently transmit DMX over USB, Art-Net or sACN. Do not connect it to live fixtures expecting a signal.

## Required before a first hardware beta

1. Reusable fixture personalities with manufacturer/model, multiple modes, validated footprint, channel functions and explicit 16-bit coarse/fine pairing.
2. Fixture-specific dimmer curves, movement ranges, color capabilities, wheel ranges and control-channel metadata.
3. Output transport abstraction exercised by real implementations: simulator, Art-Net, sACN and the exact USB interface model.
4. Output arming, disconnected/connected/armed/sending/fault states, stale-frame detection, explicit shutdown behavior and safe recovery after device loss.
5. Tests proving that generic effects cannot target shutter, strobe, reset, lamp-control or other dangerous channels by default.
6. Hardware tests against the exact fixture profiles and modes, checking address offsets, channel order, 8/16-bit movement, color, dimmer, shutter and blackout.
7. API integration tests, persistence/restart tests, WebSocket reconnect tests, simultaneous playback tests and a multi-hour simulator soak test.
8. User-facing backup/restore confirmation, export compatibility checks and recovery documentation.

## Recommended operator acceptance test in simulator

- Patch two different fixture types in non-overlapping addresses.
- Record a first cue, alter only one attribute, record a second cue and confirm unchanged attributes track.
- Run GO, BACK, PAUSE, RESUME and STOP while watching the universe monitor.
- Move a programmer fader during a cue fade, then clear the programmer; the underlying playback should continue rather than jump or stop.
- Run a color or dimmer effect over a cue, then stop it and confirm the cue layer is revealed.
- Test grand master and blackout on both a fixture with a dedicated dimmer and an RGB-only fixture.
- Export a complete show, import it into a clean database, and compare fixture addresses, groups, scenes and cue values.
- Attempt an invalid overlapping patch/show import and confirm the original show remains intact.

## Known feature gaps

- Reusable fixture profiles and full 16-bit semantic attribute pairing.
- Preset references inside cues, update/merge/overwrite workflows and configurable executor pages/assignments.
- Temp/Release executor modes and crossfade. FLASH is currently a momentary sequence intensity override; it is not a full MA-style executor flash/solo model.
- Cue follow/wait timing, per-attribute timing, multi-part cues, loops, tracking-mode controls and restart recovery.
- A single deterministic command-driven engine loop; transitions still use owner-scoped asynchronous tasks.
- Typed/versioned WebSocket delta events instead of whole-snapshot refreshes.
- Persistent effect definitions, scheduled backups and restore points.
- Physical USB DMX, Art-Net and sACN output.

KAVORA is a development console until every required hardware-beta check above is completed.
