# KAVORA console design and implementation specification

## Product direction

KAVORA is a local-first lighting console. Its primary interaction model is inspired by the operational ideas of grandMA3: a persistent programmer, fixture selection, attribute editing, pools, sequence sheets, and executor-based playback. It is not a pixel-for-pixel recreation and must not use MA trademarks, assets, fonts, or copied interface artwork.

The visual language is deliberately restrained:
- Near-black workspace, graphite tool surfaces, thin separators, square corners.
- Dense information hierarchy and compact typography; avoid marketing-style hero panels, gradients, oversized whitespace, and repeated rounded cards.
- Use color as status and meaning, not decoration: amber for selection/focus, green for running/active output, red for blackout/warnings, blue for secondary focus and information.
- Prefer sheets, grids, pool slots, fader strips, encoder-style controls, and status bars over card collections.
- Desktop-first, resizable multi-pane work area; mobile is a remote/control fallback, not the primary programming surface.

## Console information architecture

### Persistent console frame
1. Top status line: show name, active user/session, engine connection, output transport, current page, clock and warnings.
2. Left navigation: Patch, Fixture, Groups, Presets, Sequences, Executors, Effects, DMX, Settings.
3. Main work area: user-arrangeable windows with a saved layout/view model. Initial default view is a fixture sheet above a sequence sheet, with pools and playback controls in adjacent panes.
4. Bottom command line and command history: typed commands, contextual autocomplete, clearable history, and keyboard focus.
5. Persistent master/blackout/output status area.

### Patch and fixture model
- Patch is a searchable table: fixture ID, name, profile, mode, universe, start address, footprint, status.
- Fixture profiles are reusable definitions with manufacturer/model/mode and channel functions, including 16-bit coarse/fine pairs and capability metadata.
- Fixture sheet supports Fixture, Channel and compact dimmer-oriented views, with configurable columns, sorting, filters and selection highlighting.
- DMX sheet displays 512 slots per universe, current output values, source/owner and a clear indication when the output is simulator-only.

### Selection and programmer
- Multi-select fixtures with selection order retained; groups store selection and order, not live values.
- Selection tools: next/previous, odd/even, invert, range, by type, and group recall.
- Programmer is a temporary value store distinct from fixture definitions and playback. It needs active/inactive states, per-attribute ownership, blind/preview operation, clear selected attribute, clear selection and clear all.
- Attribute controls are feature-grouped (Dimmer, Position, Color, Beam, Control), with numeric entry, faders, encoder-style increment/decrement and capability-aware controls.
- Fixture sheet marks selected fixtures and programmer values distinctly from playback values.

### Pools and presets
- Numbered pool slots for Groups, Presets, Sequences, Effects, Pages and Macros.
- Pool object selection must be distinct from triggering playback.
- Presets are attribute-aware and can be selective or global; first-class types include Dimmer, Position, Color, Beam and Focus.
- Presets should be reusable references where possible, not copied hard values. Support update, merge, overwrite and delete with explicit confirmation where destructive.

### Cues, sequences and executors
- A sequence owns an ordered cue list. The sequence sheet is a spreadsheet-like editor with cue number, name, trigger, fade, delay, part, follow/hold and tracking data.
- Support cue parts so intensity, color, position and beam can have independent timing.
- Tracking must be visible and editable; unchanged values should track rather than be duplicated into every cue.
- Executors are persistent controls assigned to sequences or presets. Provide GO, BACK, PAUSE, RESUME, STOP, flash/temp, fader and crossfade where supported.
- Executor pages and labels are saved with the show and remain available in live operation.

### Effects and phasers
- Effects are editable objects, not one-shot waveform buttons.
- A phaser consists of steps and per-attribute values, with waveform/shape, speed, size, phase, direction, grouping, wings and transition timing.
- Apply effects to ordered selections and groups. Support phase distribution, blocks, wings, shuffle and shift (MAtricks-inspired selection transforms).
- Effects must be independently controllable and layer predictably with playback and programmer values.

### External control and output
- Keep the transport adapter boundary separate from programming and playback.
- Implement and test USB, Art-Net and sACN drivers independently. Identify exact USB interface model before choosing a driver.
- Add MIDI, OSC, DMX input and keyboard mapping after the internal command/action model is stable.
- Output configuration must expose universe mapping, protocol, interface health, frame rate and explicit simulator/real-output status.
- Never imply physical DMX is active when the simulator is selected.

## Current implementation boundary

The current branch already has a Rust engine, SQLite persistence, fixture patching, basic fixture channel control, groups, scenes, tracked cue sequences, basic deterministic effects, a simulator frame loop, REST/WebSocket API, and show import/export. It does not yet have a full multi-selection programmer, reusable preset pools, a complete fixture profile library, cue parts, a real phaser editor, executor pages, command-line parser, or physical DMX transport.

The first visual redesign pass flattens the existing dashboard into a near-black, compact, sheet-oriented interface. This is a styling pass over the existing screens; it does not claim that the missing console behaviors above are implemented.

## Implementation order

1. **Console shell and visual system** — persistent status, dense dark theme, compact controls, sheet/pool visual language, no card-dashboard styling.
2. **Selection and programmer model** — ordered multi-selection, group recall, attribute-level programmer ownership, blind/preview, clear semantics, fixture-sheet markers.
3. **Command line and keyboard model** — parser with typed commands, command history, autocomplete, contextual feedback, and accessible keyboard shortcuts.
4. **Fixture profiles and patch sheet** — profile library, modes, 16-bit attributes, patch validation, import/export and fixture capability metadata.
5. **Preset pools** — attribute-aware reusable presets, update/merge/overwrite, preset references in cues.
6. **Sequence sheet and executors** — cue parts, tracking display/editing, per-attribute timing, executor assignments/pages and playback controls.
7. **Phaser and MAtricks-style tools** — multi-step effects, selection ordering, phase, wings, blocks, shuffle, speed and size.
8. **Output and external control** — hardware discovery, tested USB driver, Art-Net/sACN, MIDI/OSC/DMX-in mappings, diagnostics and safety interlocks.

Each stage must include backend tests, frontend build/type checks, and an end-to-end manual acceptance checklist. Do not add decorative controls that do not perform a real action.
