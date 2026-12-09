# KAVORA operator console architecture

This document records the current operator-facing console structure and distinguishes working controls from planned desk features.

## Operator shell

- A persistent navigation rail switches between Live, Simple Desk, Patch, Fixture Grid, Programmer, Presets, Sequences, Scenes, Effects, and DMX Output workspaces.
- The system bar exposes engine connectivity, transport type, Grand Master, Blackout, and refresh.
- The bottom playback bank contains 32 assignable on-screen executors (101–132) across four pages of eight. Sequence assignments support GO/BACK/PAUSE/RESUME/STOP, independent 0–100% faders resolved before HTP/LTP arbitration, and momentary FLASH. Executor cue lamps/readouts refresh while assigned sequences are active, including transport changes made from the sequence sheet. FLASH is released on pointer cancellation, lost pointer capture, keyboard release, window blur, hidden tab, page change, or unmount. A sequence can occupy only one executor slot at a time.
- Executor assignments, page selection, and fader positions are saved in the current browser profile. Saved sequence fader positions are reapplied to the backend when assigned. A scene assignment recalls the scene using the configured fade time; a sequence assignment supports Go, Back, Pause/Resume, Stop, level, and momentary Flash.
- The command line remains available in each workspace.

## Working areas

| Workspace | Current operation |
| --- | --- |
| Live | Fixture selection grid, programmer, fixture groups, scenes, sequences and live effects |
| Simple Desk | Fixture faders or 32-channel DMX pages, universe selection, zero-all, blackout |
| Patch | Add/edit/delete fixtures, import/export patch, universe monitor |
| Fixture Grid | Ordered fixture selection, layout setup, Z layers, zoom |
| Programmer | Multi-fixture attribute editing using supported patched attributes |
| Presets | Persistent Dimmer, Position, Color, Beam, Focus and All attribute pools (excluding shutter/strobe and fixture-control channels); store, update, apply to selected fixtures and delete |
| Sequences | Create sequences, record sparse tracked cues, edit cue names/fade/delay timings, delete cues while stopped, and sequence transport. Cue delay is applied before the cue's fade begins. |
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
- The playback dock has 32 browser-local executor slots across four pages. Sequence slots support GO/BACK/PAUSE/RESUME/STOP, independent 0–100% faders and momentary FLASH (pointer and keyboard hold, with release on cancellation, lost capture, blur, hidden tab, page change and unmount). Scene slots recall scenes but do not yet have independent faders. Temp/Release, crossfade, server-side layouts and independent instances of the same sequence are not implemented.
- Cue tracking is sparse at the channel level and each cue supports one cue-wide delay and fade. Multi-part cues with independent part timing, per-attribute timing, follow/ wait triggers, and tracking modes are not implemented yet.
- Programmer attributes have numeric encoder-style entry, increment/decrement nudges and a continuous slider. Active/inactive value state, Off, Blind, Preview, programmer parts and full encoder banks remain future work.
- Preset pools store absolute attribute values and apply compatible semantic attributes to selected fixtures. Shutter/strobe and fixture-control channels are deliberately excluded. Values are averaged across the captured source fixtures when applied as a palette; recipe/reference presets, preset references inside cues, per-fixture transforms and preset playback faders remain future work.
- Executor assignments, page selection and fader positions remain browser-local, not shared as part of the show. Fader positions are restored from browser preferences when the playback dock mounts or a sequence is assigned; server-side fader state is in-memory. The UI prevents assigning the same sequence twice. Temp, Release, crossfade and server-side executor layouts are not implemented.
- The fixture profile editor currently supports manually defined channel maps; it is not yet a comprehensive manufacturer fixture library.

## Audit notes

- Playback handlers and the show-import lock/ownership path were reviewed and corrected; backend CI caught and verified the compile/ownership fixes.
- Cue delay timing is stored in an additive SQLite schema migration (version 6). Existing cues migrate with a zero-second delay, and legacy show JSON omitting the field deserializes as zero.
- Fixture deletion removes its references from groups, scenes, cue data, and preset sources in one database transaction. Fixture profile edits remap stored scene/cue channel arrays by semantic attribute and prune preset attributes the edited personality no longer supports. Patch mutations are serialized against sequence transport and rejected while a sequence is active.
- The executor dock polls only the visible executor page once per second so the sequence sheet and visible executor readouts stay synchronized without polling every hidden slot.
- Do not interpret simulator frame counts as proof of physical DMX transmission. The simulator remains the only configured output transport.

## Verification

Frontend build and backend tests are run by the repository GitHub Actions workflow. A successful frontend build verifies TypeScript and bundling; backend tests verify the Rust service. Neither is proof of real-world DMX output until hardware transports and hardware-in-the-loop tests are added.
