# KAVORA engineering audit — 9 December 2026

Branch: `feature/grandma-inspired-console`  
Verified checkpoint: `7a2930ffa2451d685993d21cdb8ac5bfc10a2b70`  
CI run: [48418874353](https://github.com/lucamoldovan/church-dmx/actions/runs/48418874353)

## Executive summary

KAVORA now has a stronger operator-console foundation: a dark, dense console shell; dedicated workspaces; fixture selection and attribute programming; a persistent preset pool; tracked cue sequences; a four-page executor bank; sequence playback faders; momentary FLASH; and a deterministic effects parameter surface.

The latest verified checkpoint passed both CI jobs: **55 Rust tests passed** and the frontend production build passed. That is a useful engineering checkpoint, not proof of correct output on real fixtures. KAVORA remains a simulator-only development console and must not be used as a physical lighting output system.

The implementation direction is to borrow operational concepts from grandMA3, Daslight 5 and QLC+—not to copy their assets or branding. KAVORA uses its own name, styling and component design.

## Verified implementation

### Engine and persistence

- React + TypeScript frontend and Rust/Axum/Tokio backend.
- SQLite persistence with additive schema migrations through version 6.
- Fixture patching with universe/address validation and overlap rejection.
- Fixture groups and persistent Selection Grid positions.
- Fixture deletion transactionally cleans group membership, scenes, cue data, preset source values and grid coordinates. It also removes deleted targets from active effects and refreshes effect fixture counts.
- Fixture personality edits remap saved scene/cue channel values by semantic attribute and prune preset attributes that the revised personality no longer supports.
- Scene snapshots, cue sequences, sparse cue tracking and GO/BACK/PAUSE/RESUME/STOP.
- Attribute-layer resolution with owner-aware contributions, HTP/LTP behavior and Replace/Add/Multiply blending.
- Programmer, playback and effect contributions resolve independently; clearing the programmer reveals the underlying playback.
- A 30 Hz simulator frame loop emits complete 512-slot universe frames.
- Show export/import includes patch, groups, scenes, sequences, cues, grid positions and optional preset data.
- SQLite show replacement now writes the Selection Grid positions in the same transaction as the patch and show data; a failed grid insert rolls the show import back.
- Older v1 show files without a preset field remain importable; their absence does not delete the separately stored preset pool.
- Sequence workspace supports sparse tracked cue recording, cue-name/fade/delay editing and cue deletion while stopped; recording and edits are blocked while the sequence transport is active. Cue delay is applied before the cue fade begins, and existing databases/show files default the new field to zero.

### Operator interface

- Dedicated workspaces for Live, Simple Desk, Patch, Fixture Grid, Programmer, Sequences, Presets, Scenes, Effects and DMX Output.
- Compact dark console visual language: graphite surfaces, fine separators, square controls, amber focus, green running state and red blackout/warnings.
- 32 browser-local executor slots across four pages, with scene/sequence assignment.
- Sequence executor controls: GO, BACK, PAUSE/RESUME, STOP, independent level and momentary FLASH. Executor status polling is limited to the visible page, and FLASH is released on pointer cancellation/lost capture, keyboard release, window blur, hidden tab, page change and unmount.
- Executor assignments, page selection and fader positions persist in browser localStorage. Fader positions are reapplied to the backend when the playback dock mounts or a sequence is assigned.
- Programmer attribute controls include numeric entry, increment/decrement and a range fader.
- Effects workspace exposes waveform, target group, attribute, speed, size, center, phase offset, fixture spread and square duty controls.
- Preset Pool supports Dimmer, Position, Color, Beam, Focus and All families; shutter/strobe and fixture-control channels are excluded. Presets are stored in SQLite and applied by semantic attribute matching rather than raw DMX channel offsets.

### Playback fader safety

- Sequence levels are applied to each owner's contribution before HTP/LTP arbitration. A fader therefore does not attenuate another playback's contribution.
- The level scales dimmer/intensity channels, or RGB emitter channels only when a fixture has no dedicated intensity channel.
- Pan, tilt, shutter, control and other non-intensity channels are not scaled by executor level.
- Momentary FLASH uses a separate owner layer. The frontend serializes press/release requests and releases active FLASH when changing pages or unmounting the dock.
- FLASH targets only fixtures actually referenced by cue data, rather than every patched fixture.

## Findings by severity

### Critical — hardware/output readiness

1. **No physical DMX transport exists.** There is no USB, Art-Net or sACN driver, interface discovery, network routing, output arming or hardware-in-the-loop test. The output transport is still `SimulatorOutput`.
2. **No production output safety lifecycle exists.** There is no tested arm/disarm workflow, transport-loss policy, stale-frame watchdog, device-loss recovery or hardware shutdown behavior.
3. **Do not assume blackout is a hardware safety interlock.** It currently affects simulator frame composition; hardware transport and fail-safe behavior have not been implemented or verified.

### High — playback and show reliability

4. **Playback is not fully executor-instance scoped.** A sequence is owned by sequence ID, not by a stable executor instance ID. The UI prevents assigning the same sequence twice to avoid shared transport/fader state, but independent instances of the same sequence are not supported. Scene recalls still use a shared owner.
5. **Executor layouts are browser-local, not show-persistent.** The 32-slot bank and four pages are stored in localStorage. They are not stored in SQLite or included in show files, so they do not follow a show to another operator machine.
6. **Playback fader values are not persisted by the server.** Browser preferences restore them when the playback dock mounts or a sequence is assigned; a new browser profile or cleared local storage returns to full level.
7. **FLASH is implemented, but Temp/Release and crossfade are not.** FLASH is a momentary intensity override. It does not yet provide the full set of professional executor modes.
8. **Cue timing is incomplete.** Cue-level fade and delay are implemented with backward-compatible persistence; per-attribute timing, follow/wait, cue parts, loops, tracking disable and restart recovery remain missing.
9. **Show import is now atomic for SQLite show and grid data.** The patch, scenes, groups, sequences, cues, presets (when supplied) and grid positions are replaced in one SQLite transaction. Automated regression coverage verifies the imported grid and checks rollback behavior. Backup/restore points and filesystem-level backup rotation are still missing.
10. **Automated API integration and restart-recovery tests are missing.** CI currently runs frontend build and Rust unit tests; it does not exercise full REST/WebSocket workflows, browser reconnection, multi-hour playback or server restart recovery.

### Medium — programmer, presets, fixture profiles and effects

11. **Programmer controls are encoder-style numeric controls, not physical encoders.** Active/inactive value state, Off, Blind, Preview, programmer parts, attribute clear and store/update workflows remain incomplete.
12. **Preset pools are absolute-value palettes, not full recipes.** The current implementation stores values by source fixture and semantic attribute, averages source fixture values when applying a group palette, and applies compatible attributes to selected targets. Per-fixture transforms, reference/recipe semantics, preset references in cues, timing and preset faders are not implemented.
13. **Fixture profiles remain starter/manual channel maps.** A reusable profile library with manufacturer/model/modes, channel-function ranges, 16-bit coarse/fine pairing, wheel ranges, capabilities, versioning and import/export is missing.
14. **Effects are not yet a full phaser system.** The engine supports deterministic sine, triangle, saw, square, step and seeded-random waveforms, with basic center/phase/spread/duty controls and safe-attribute filtering. Multi-step phaser editing, curves, direction, width, wings, blocks, shuffle, tap tempo/BPM sync, effect stacks and reusable templates remain missing.
15. **The stylesheet needs consolidation.** Several later workspace/component rules are appended as override sections. Consolidate them into clear component/workspace sections and add screenshot regression checks at the intended operator display resolutions.
16. **WebSocket messages are event labels, not versioned state deltas.** The frontend generally refreshes the complete snapshot after events. This is acceptable at current scale but should evolve toward typed/versioned updates and explicit reconnect resynchronization.
17. **The backend entry point remains too monolithic.** `main.rs` owns most API handlers and engine coordination. Continue extracting playback, preset, fixture-profile and API modules without changing the engine's ownership guarantees.

## Engineering risks and audit notes

- The preset family validator and patch-reference validator must remain aligned with the channel vocabulary. Adding a new attribute requires updating the model, UI labels, preset-family rules, effect safety rules and tests together.
- Attribute layers are keyed by fixture ID and semantic attribute. Fixtures with repeated channels of the same attribute or complex multi-cell personalities need a richer channel-function model.
- The current preset apply behavior is a palette abstraction. It deliberately does not preserve independent per-fixture offsets when applying to a different target group.
- The current executor bank is a browser-local operator surface. Do not describe it as a show-file executor layout until server-side persistence is implemented.
- The backend binds to loopback by default. LAN exposure requires an explicit deployment decision and appropriate access controls.

## Required next implementation order

1. **Executor instances and show persistence:** stable executor IDs, server-side layouts/pages, independent playback instances, saved faders and show-file integration.
2. **Complete executor modes:** Flash/Temp/Release semantics, fader behavior for scenes and presets, crossfade and safe release on every transport transition.
3. **Programmer model:** active/inactive layers, Off, Blind, Preview, clear selected attribute, programmer parts and capability-aware attribute controls.
4. **Sequence sheet:** current inline editing covers cue names and fade times plus safe deletion while stopped. Next add editable cue numbering, per-attribute timing, follow/wait, cue parts, tracking controls and restart recovery.
5. **Preset recipes:** selective/global presets, references/recipes, per-fixture transforms, update/merge/overwrite and cue references.
6. **Fixture profiles:** manufacturer/model/modes, channel functions, 16-bit attributes, wheel ranges, profile import/export and patch tools.
7. **Phaser/effects:** multi-step editing, width/direction/wings/blocks/shuffle, tap tempo/BPM, stacked effects and reusable templates.
8. **Show lifecycle:** automated backups, restore points, recovery UX and crash/restart recovery tests.
9. **Visual quality:** consolidate CSS, resizable operator panes, clear fixture/attribute source indicators, keyboard navigation, focus states and screenshot regression coverage.
10. **Hardware transports:** identify the exact USB adapter model first; implement and test its documented protocol. Add Art-Net/sACN with explicit interface/universe configuration, output arming and fault handling.

## Production acceptance gate

Do not call KAVORA production-ready until show state survives restart, show import is atomic across patch and grid data, playback instances are independent, programmer/preset/cue/effect priority behavior is covered by tests, the simulator passes a multi-hour soak test, and each physical transport has been tested against the actual adapter and fixtures.
