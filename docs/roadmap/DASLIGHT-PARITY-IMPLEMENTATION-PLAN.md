# KAVORA — Daslight 5 Parity Implementation Plan

> This plan translates the Daslight 5 functional reference into an incremental roadmap for the existing KAVORA codebase. It is not a greenfield rewrite.

## 1. Existing KAVORA baseline

The target repository is `lucamoldovan/church-dmx`, project identity **KAVORA**.

The inspected branch is `feature/kavora-lightkey-daslight-workbench`.

The existing project is a local-first React + TypeScript frontend and Rust + Axum + Tokio backend with SQLite persistence, REST and WebSocket events. It already has:
- Fixture patching and overlap validation per universe.
- Fixture editor and starter profiles.
- Multiple universes and a DMX simulator/monitor.
- Fixture groups and persistent spatial fixture positions.
- Programmer/attribute layers.
- Scenes and tracked cue sequences.
- Fades and playback.
- Presets and semantic attribute matching.
- Deterministic waveform effects.
- Browser-local executor pages.
- Show JSON import/export and additive SQLite migrations.

**Current hardware boundary:** README reports simulator-only output. Do not claim real USB DMX, Art-Net or sACN output until a specific driver/protocol is implemented and tested. Keep the existing backend and project model; extend it incrementally.

## 2. Product direction

KAVORA should adopt the depth of Daslight's workflow while retaining its own identity and existing console architecture.

Primary workspaces:
1. **Setup/Patch** — fixture library, patching, groups, selections and 2D stage layout.
2. **Live/Control** — programmer, intelligent fixture attributes, scene banks, effects, live overrides and mixer.
3. **Touch** — volunteer/operator interface builder and responsive remote control.

Existing Live, Simple Desk, Patch, Fixture Grid, Programmer, Sequences, Presets, Scenes, Effects and DMX Output features should be evolved and consolidated where appropriate, not discarded or rewritten just to match Daslight terminology.

## 3. UI specification

### 3.1 Global shell

Persistent compact top-level chrome:
- KAVORA/project name and dirty/saved state.
- File/project menu.
- Workspace navigation: Setup, Live/Control, Touch.
- GO/playback and stop controls where context permits.
- BPM/tap tempo and beat division when available.
- Input activity indicators.
- Lock state.
- Output mode, device connection and universe status.
- CPU/backend health where available.

Bottom or status region:
- Active output device/mode.
- Universe count and output state.
- Simulator/hardware distinction.
- Warnings and fault messages.

Never show a green/connected state unless the backend confirms it.

### 3.2 Setup/Patch screen

Suggested layout:
- Left dock: searchable fixture library and profile/personality details.
- Center: patch grid or stage/fixture view.
- Right inspector: selected fixture, personality, universe, address, channel list and limitations.
- Bottom/status: universe selector, occupied/free channel range and validation errors.

Required interactions:
- Drag fixture from library to patch.
- Patch by dialog with universe/address/count.
- List and grid patch views.
- Search profiles and inspect channel metadata.
- Add/edit/delete groups and named selections.
- Multi-select, copy/paste/duplicate/delete.
- Repatch and move fixtures with collision checks.
- Spatial position editor with zoom/fit, rectangle/lasso selection, alignment/distribution and index ordering.
- Matrix/strip generator only after pixel personalities are represented correctly in the backend.

Inspector tabs:
- Personality/patch.
- Channels/attributes.
- Groups/selections.
- Position/index.
- Limits.

### 3.3 Live/Control screen

Suggested three-column console layout:
- **Left:** fixture groups, selections, fixture grid and selected fixture list.
- **Center:** programmer/features and scene banks/executors.
- **Right:** contextual inspector for scene properties, contents, advanced playback and effect settings.

The operator must be able to resize/collapse docks. Keep controls dense and keyboard/mouse friendly.

Feature controls should be profile-driven:
- Dimmer/intensity.
- Color.
- Position.
- Beam/shutter/strobe.
- Gobo.
- Focus/zoom.
- Other profile attributes.
- Raw channel faders.

Do not display unavailable attributes. Retain the existing semantic attribute system and programmer layers.

### 3.4 Scene bank interaction

- Banks are named, reorderable and collapsible.
- Scene buttons have separate select/edit and trigger areas.
- Right-click menu: rename, duplicate, delete, change color, move/copy to bank, edit, blind edit and create timeline/show.
- Drag/drop scene reordering.
- One active scene per bank as a default behavior, with explicit policy for multiple playback instances if KAVORA later supports them.
- Different banks may contribute simultaneously through the shared output resolver.

### 3.5 Scene inspector

Tabs:
- **Properties:** level/dimmer, speed, phase, size, duration, fade-in/out, playback direction, bounce, sync mode.
- **Contents:** fixture/attribute contributions and effect assignments.
- **Advanced:** priority, loop count, always-loop, release-at-end and jump target.

Do not implement controls as inert decoration. Every displayed setting must have persisted state and a tested runtime effect.

### 3.6 Touch builder

- Page navigation.
- Grid-based editor.
- Control palette.
- Edit/operate mode.
- Drag/drop, resize, align, duplicate and delete.
- Prevent overlapping controls.
- Control property inspector and assignment editor.

Control types to target:
1. Label.
2. Image.
3. Button (Push/Toggle).
4. Fader.
5. Dial.
6. Incremental wheel.
7. Color wheel.
8. XY grid.

The remote surface should use the same control definitions and assignments, with responsive layouts and authenticated WebSocket communication.

## 4. Engine requirements and invariants

### 4.1 Single output resolution pipeline

All inputs must converge on one deterministic engine:

```text
Scenes / Cue playback / Effects / Programmer / Touch / External mappings
                              |
                              v
                 Attribute contribution layers
                              |
                              v
               Priority + merge/conflict resolution
                              |
                              v
             Fixture constraints and output transforms
                              |
                              v
                  512-slot universe frame buffers
                              |
                              v
                   Simulator / hardware drivers
```

The UI must never write directly to a hardware device.

### 4.2 Channel/attribute contribution semantics

Preserve the distinction between:
- No contribution / inactive.
- Explicit value of zero.
- Active value greater than zero.

Resolve contributions deterministically using documented layer ownership, priority and HTP/LTP or Replace/Add/Multiply behavior as appropriate to the attribute. Do not blindly apply HTP to every attribute; pan/tilt and control channels require different policies.

Keep semantic attributes separate from physical channel offsets. Fixture profile edits must remap persisted values by semantic channel identity where possible.

### 4.3 Live and blind operation

Extend the existing programmer/layer model rather than introducing a second unrelated output system.

- Edit: commits changes to the selected scene/program data.
- Blind: stores edits without sending those edits to active output.
- Live: temporary override layer, separate from stored scene values.
- Snapshot: store all active values or only changed live values into a scene.
- Release/reset: remove the temporary layer safely.

Tests must prove that Blind edits cannot leak to output and Live edits cannot mutate persisted scene data.

### 4.4 Timing and determinism

- Output engine independent of React rendering.
- Use backend monotonic timing for effects and playback.
- Avoid blocking I/O in the output loop.
- Stable frame scheduling and explicit stale-frame detection.
- UI receives state/events via existing REST/WebSocket architecture.
- Persist show edits transactionally.
- Preserve additive/versioned SQLite migrations.

## 5. Feature parity roadmap

### P0 — reliability and current console foundations

1. Audit existing fixture/profile, patch, programmer, scene, sequence, effects and output code.
2. Document current behavior and identify gaps before modifying architecture.
3. Complete fixture personality metadata: multiple modes, semantic attributes, channel ranges, 16-bit coarse/fine pairing, wheel/preset metadata and movement limits.
4. Harden universe patch validation and fixture edit remapping.
5. Define/test channel OFF vs explicit zero and scene contribution semantics.
6. Centralize and test priority/merge resolution across programmer, playback, effects and live overrides.
7. Add explicit simulator/hardware output states, arming and fault presentation.
8. Add automated API, restart recovery, WebSocket reconnect and multi-hour simulator soak tests.

**Exit criteria:** patching, fixture control, scenes, effects and playback behave deterministically in simulator mode and survive restart/import/export.

### P1 — Setup and fixture control fidelity

1. Fixture library search/profile detail.
2. Patch grid and list views.
3. Groups and named selections.
4. Fixture spatial view and index ordering.
5. Profile-driven Features tabs.
6. Raw channel faders with enabled/off state.
7. Beam On/Off and Centre actions from profile metadata.
8. Dimmer and Pan/Tilt limits.
9. Linear Fan from start/centre.

**Exit criteria:** a user can patch a mixed fixture rig, organize it, select subsets and program all supported attributes without raw-channel guesswork.

### P2 — scene banks and effect system

1. Bank creation/reorder/collapse.
2. Separate scene select and trigger interactions.
3. Static scene completeness.
4. Steps with per-step fade/hold.
5. Colour FX palette/effect engine.
6. Chaser FX.
7. Move FX with editable paths/points and absolute/relative modes.
8. Value FX.
9. Curve FX waveform modulation.
10. Mappings and Colour Mappings.
11. Effect racks and assignment validation.
12. Scene properties/advanced playback and priority UI.

**Exit criteria:** effect output is deterministic, profile-aware, fixture-index-aware and integrated into the same output resolver.

### P3 — live operation and synchronization

1. Edit/Blind/Live modes.
2. Temporary live override layer.
3. Reset selected/all overrides.
4. Snapshot operations.
5. Live Mixer per group and All Fixtures.
6. Tap tempo and BPM.
7. Audio pulse input/threshold.
8. MIDI Clock and Ableton Link only when implemented/tested.
9. Beat divisions and scene driving modes.

**Exit criteria:** operator can modify a running show safely without corrupting stored scenes.

### P4 — Super Scenes

1. Timeline data model and editor.
2. Scene tracks and blocks.
3. Block move/resize/snap/loop/truncate/fades.
4. Track lock/hide and no-overlap validation.
5. Audio import/playback and waveform.
6. Audio fade/loop/truncate.
7. Automation points for dimmer/phasing/volume.
8. Timeline transport, marker and loop end.
9. Integration with shared output engine.

**Exit criteria:** a multitrack show can be created, saved, reloaded and played in sync without blocking normal output.

### P5 — external mappings

1. Keyboard mapping.
2. MIDI input/output and mapping inspector.
3. MIDI feedback where supported.
4. MIDI Watcher.
5. OSC UDP input/output.
6. Art-Net input mapping only if supported by chosen networking implementation.
7. Dry-contact mapping only for compatible hardware.
8. Mapping overlay and reusable assignments.

**Exit criteria:** external controls trigger the same internal actions as UI controls and expose reliable connection/error states.

### P6 — Touch and remote

1. Touch pages and grid.
2. Eight control types.
3. Mapping and assignment editor.
4. Responsive phone/tablet operator UI.
5. Authenticated LAN discovery/pairing.
6. WebSocket control, reconnect and permission boundaries.

**Exit criteria:** a volunteer can operate an intentionally simplified show surface without access to patch/programming controls.

### P7 — hardware and advanced tools

1. Identify exact USB interface model and implement its protocol-specific driver.
2. Add Art-Net and sACN output with explicit network-interface/universe configuration.
3. Output arming, safe shutdown, stale-frame handling and device-loss recovery.
4. DMX levels monitor.
5. Hardware Manager for supported devices.
6. Standalone programming only for compatible interfaces.
7. 3D visualizer as a separate optional subsystem.

**Exit criteria:** each hardware capability is tested on the named hardware and is never represented as supported based only on a generic device label.

## 6. Acceptance test catalogue

| Area | Test | Expected behavior |
|---|---|---|
| Patch | Patch fixture at address 1 | Correct contiguous channel range is reserved |
| Patch | Patch next fixture at first free address | No overlap |
| Patch | Overlap same universe | Reject with clear conflict |
| Patch | Same address in different universes | Valid independent allocation |
| Profiles | Change fixture personality | Attribute values remap by semantic identity |
| Selection | Change selection index | Effect ordering changes predictably |
| Channels | Inactive channel vs value 0 | Inactive does not override; explicit zero does |
| Merge | Different scenes control different attributes | Contributions merge |
| Priority | Conflicting equal-priority scenes | Most recently triggered wins if using the reference policy |
| Priority | Higher-priority scene conflicts | Higher priority wins |
| Blind | Edit while another scene is live | Output remains unchanged |
| Live | Adjust temporary override | Output changes; stored scene remains unchanged |
| Snapshot | Save live values | Only selected snapshot mode is committed |
| Effects | Run effect with fixed seed/clock | Repeatable output for deterministic test |
| Timeline | Move/resize block | Position/duration persists after reload |
| Timeline | Lock track | Editing is prevented |
| Touch | Trigger mapped button | Same internal action as corresponding desktop control |
| Remote | Disconnect/reconnect | State resynchronizes and permissions remain enforced |
| Hardware | Device lost | Clear fault, safe configured behavior, no false connected state |
| Recovery | Restart during unsaved/partial operation | Recovery behavior is explicit and data remains consistent |

## 7. Engineering workflow

Before each phase:
1. Inspect existing implementation and tests.
2. Write a short gap analysis against this document.
3. Identify data migrations and API changes.
4. Implement one vertical slice end-to-end.
5. Add unit and integration tests.
6. Run frontend typecheck/build and backend test suite.
7. Update this plan with completed/deferred items and known limitations.

Do not create a parallel engine or duplicate project model to achieve a visual resemblance. Extend the existing Rust backend, TypeScript frontend, SQLite schema and WebSocket event architecture.

## 8. Explicit non-goals and cautions

- Do not rename KAVORA to Daslight or copy proprietary branding/assets.
- Do not claim .dvc compatibility without a verified parser.
- Do not claim a hardware protocol is supported until tested on the exact model.
- Do not expose unauthenticated control APIs to the LAN.
- Do not implement the 3D visualizer before core output and show programming are reliable.
- Do not sacrifice existing patching, groups, universes, semantic attributes or playback to imitate a different screen layout.
- Do not mark a feature complete merely because its UI control exists.

## 9. Related documentation

- [Daslight 5 Functional Reference](../reference/DASLIGHT-5-FUNCTIONAL-REFERENCE.md)
- [Repository README](../../README.md)
