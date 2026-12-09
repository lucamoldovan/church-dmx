# KAVORA engineering audit — 9 December 2026

Branch audited: `feature/grandma-inspired-console`  
Audit baseline: `f07e2244080212515c06e4636ac7cd155052dc30`  
Follow-up implementation in this audit: per-sequence executor fader resolution and API/UI controls.

## Executive summary

KAVORA has a credible local-first prototype architecture: React/TypeScript operator surfaces, a Rust/Axum engine, SQLite persistence, an attribute-layer resolver, sparse cue tracking, a 30 Hz simulator frame loop, and a complete-frame output boundary. The current branch is not production-ready and must not be described as a commercial-console replacement or as capable of controlling physical fixtures.

The strongest architectural choice is the attribute ownership model. It gives the console a path toward independent programmers, playbacks, presets and effects without making UI components responsible for DMX arbitration. The most important next step is to finish the playback ownership model and persist the operator's show state before adding large amounts of new UI.

## Verified baseline

- GitHub Actions run 48411321220 completed successfully on the audit baseline.
- Backend job: `cargo test --manifest-path backend/Cargo.toml` passed.
- Frontend job: `npm install` and `npm run build` passed.
- The backend's default bind address is loopback-only (`127.0.0.1:8787`).
- The only output implementation is `SimulatorOutput`; the output trait accepts complete 512-slot universe frames.
- The engine frame loop runs at approximately 30 Hz and resolves fixture attributes before producing simulator frames.
- The current patch, scenes, groups, sequences, cues and typed preset pools use SQLite. Fixture grid positions have a separate additive migration.
- Executor assignments, page selection and sequence fader positions are saved in browser localStorage, not in the show database.

## Findings by severity

### Critical — do not use as a physical lighting output yet

1. **No physical DMX transport exists.** There is no USB, Art-Net or sACN driver, interface discovery, output arming, transmission health state, or hardware-in-the-loop test. The simulator must remain visibly identified as a simulator.
2. **No production output safety lifecycle exists.** The app has a master and blackout control, but no explicit arm/disarm workflow, transport-loss policy, stale-frame watchdog, or tested shutdown behavior.

### High — playback and show reliability

3. **Playback ownership is not yet fully executor-scoped.** Sequence owners are keyed by sequence ID, while the executor assignment is stored per browser. Assigning the same sequence to two executor slots does not create two independent playback instances. Scene recall still uses one shared owner (`playback:scene`), so multiple independent scene playbacks are not supported.
4. **Executor configuration is not show-persistent.** Eight assignments are saved only in one browser profile. There are four browser-local pages (32 slots) and momentary sequence FLASH, but no server-side executor IDs/layouts, Temp/Release, crossfade, or Sunday layout publish workflow.
5. **Playback fader state is not persistent across server restart.** The sequence level introduced in this pass is held in the in-memory layer store. The fader defaults to full after a server restart.
6. **Cue timing is incomplete.** Cue-level fade exists, but per-attribute timing, delay, follow/wait, cue parts, loops, tracking disable, and restart recovery are not complete.
7. **Show import spans separate persistence operations.** The main show replacement is transactional, but grid-position replacement is performed afterward. A failure during grid save could leave imported show data and grid layout out of sync. This needs one transaction boundary or a staged import/rollback.
8. **No automated API integration or restart-recovery tests are present in CI.** Current checks are compile/build and Rust unit tests; they do not prove the full REST/WebSocket/persistence workflow.

### Medium — programmer, patch and effects

9. **Programmer interaction is slider-centric.** Encoder-style attribute controls, active/inactive value state, Off, Blind, Preview, programmer parts, and an explicit programmer Store/Update workflow are missing.
10. **Preset pools are now implemented at a basic absolute-value level.** Dimmer, Position, Color, Beam, Focus and All families are validated and persisted; compatible selected fixtures receive semantic attribute values through the programmer layer. Recipe/reference semantics, per-fixture transforms, preset references in cues and preset playback remain missing.
11. **Fixture profiles are starter/manual channel maps.** A reusable profile library with modes, channel-function ranges, 16-bit attribute pairing, wheel ranges, capabilities, versioning and import/export is missing.
12. **Effects need a complete authoring and playback workflow.** The engine has supported waveform evaluation and safety filtering, but a full phaser editor, editable curves, phase spread/grouping controls, BPM/tap-tempo workflow, stackable effect racks, and reusable effect templates are incomplete.
13. **The UI still needs a consistency pass.** Several layout rules are appended as successive CSS override sections. Consolidate the stylesheet into workspace/component sections, add visual regression coverage, and test the console at the intended operator display resolutions.
14. **WebSocket messages are event labels, not versioned state deltas.** The frontend generally refreshes the complete snapshot after events. This is acceptable for the current scale but should evolve toward typed/versioned updates and explicit reconnect resynchronization.

## Implemented in this audit pass

- Added per-owner playback level state to the attribute layer store.
- Applied each sequence owner's level to its own replacement contribution **before** HTP/LTP arbitration. This avoids the common incorrect implementation where a post-merge fader attenuates unrelated playbacks on the same attribute.
- Added a validated `PUT /api/sequences/{id}/level` endpoint and frontend API client.
- Added a compact sequence executor fader to the playback dock.
- Preserved the sequence fader setting across Stop/Go in the current server process; deleting the sequence clears its fader setting.
- Added unit coverage for independent owner levels and level reset semantics.
- Added a persistent SQLite preset pool with family validation, CRUD endpoints, cross-fixture attribute matching, a dedicated Presets workspace, and optional backward-compatible show-file export/import.

This is the first slice of a proper executor model, not the finished executor system. It currently gives one fader per sequence owner, not one independent instance per executor slot; the UI prevents assigning the same sequence twice. Scene executors do not yet have faders. Sequence fader values are kept in browser preferences and reapplied to the in-memory backend on assignment/load. The fader scales dimmer/intensity, or RGB emitter channels only on fixtures without a dedicated intensity channel; it deliberately does not scale pan, tilt, shutter, or control attributes. Momentary FLASH has a separate owner layer and serialized press/release requests.

## Required next implementation order

1. **Complete playback instances:** stable executor IDs, independent instances even when the same sequence is assigned twice, per-instance levels, GO/BACK/PAUSE/RESUME/STOP, Flash/Temp/Release, executor pages, and server-side assignment persistence.
2. **Persist show/operator data:** versioned show schema for presets and executor layouts, transactional import/export, automatic backup/restore points, and restart-recovery tests.
3. **Extend typed preset pools:** recipe/reference values, group/fixture recipes, per-fixture transforms, preset references in cues, recall timing, and clear/update/merge semantics.
4. **Upgrade the programmer:** encoder banks, active/inactive state, clear/off, blind/preview, programmer parts and fixture attribute families.
5. **Finish cue/sequence editing:** cue timing, tracking controls, cue parts, sequence settings, and robust transport state.
6. **Finish effects/phasers:** deterministic clock tests, phase/width/direction/spread, beat sync/tap tempo, stacked effects, templates and safe attribute filtering.
7. **Refine fixture profiles and patching:** channel functions/ranges, fine channels, modes, reusable profiles, duplicate/auto-address, and stronger import validation.
8. **Consolidate the visual system:** consistent panel headers, tables/pools, encoder/fader styling, focus states, touch targets, responsive console layouts and screenshot regression checks.
9. **Only then integrate hardware transports:** first identify the exact USB adapter model; implement and verify its documented protocol. Add Art-Net/sACN with explicit network/interface configuration and output arming.

## Production acceptance gate

Do not call KAVORA production-ready until show state survives restart, import is atomic, playback instances are independent, programmer/preset/cue/effect priority behavior is covered by tests, the simulator has a multi-hour soak test, and each physical transport has been tested against the actual adapter and fixtures.
