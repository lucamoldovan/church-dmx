# Live Busking and Programmer Workflow

This document defines the first implementation contract for the Show Builder's live console. It is intentionally focused on the operational model rather than copying another console's screen layout.

## Reference workflows studied

- grandMA3 organizes programming around fixtures, groups, feature presets, cues/sequences, executors, masters and phasers. Presets can be referenced by cues and called directly for busking.
- ChamSys MagicQ documents a particularly useful busking model: programmer values can override active playbacks; preset faders can remain independent of programmer clear; playback and programmer operation can coexist; effects can be added live; and programmer values can be cleared to reveal the playback underneath.
- Daslight 5 combines live mixer controls with scene playback, stacked effect engines, speed/phase/size controls, scene priorities and blind editing.
- QLC+ separates function creation from a configurable Virtual Console, with operator widgets arranged into pages.

These are workflow references, not instructions to clone another product's UI.

## Show Builder workspaces

### Live / Busk

The default Show Builder live desk should have a persistent console layout:
- Fixture/group selection pool.
- Feature/preset pools: intensity, color, position, beam and other profile-defined features.
- Programmer state with clear feedback for which attributes are currently overridden.
- Executor/playback grid with configurable pages, labels, colors and button behavior.
- Playback faders and controls: GO, PAUSE, BACK, STOP/RELEASE, flash/tap where supported.
- Effect pool and live effect controls for speed, size, phase and direction.
- Grand master, blackout, BPM/tap tempo and output state always visible.
- Optional command/keypad entry can be added later; it must not block a direct-manipulation workflow.

Busking must be possible without changing into a separate run mode. A user can keep sequences running while applying presets, starting effect playbacks and temporarily overriding selected attributes.

### Programmer

Selection is separate from values. The operator selects fixtures/groups, changes one or more feature attributes, and sees exactly which attributes are owned by the programmer. CLEAR releases programmer ownership; it must not erase the underlying playback state.

Attribute-level clear/remove is required so a color override can be removed while a position override remains. A fixture-level clear is also useful. Clear/release timing should be supported after the deterministic fade engine exists.

### Presets and preset faders

Presets are typed, profile-aware collections of feature values. A cue should be able to reference a preset so updating the preset can update dependent looks according to explicit reference semantics. The live busking surface can expose selected presets as direct buttons or faders.

Preset faders are independent live sources. Clearing the programmer must not accidentally clear a preset fader. Their output ownership and release behavior must be visible.

### Executors and playback

Executors are user-configurable controls that own playback instances. Support:
- Toggle/latch playback.
- Flash while held (requires press/release input semantics).
- Temp / momentary intensity where supported.
- Fader-controlled playback.
- GO/BACK/PAUSE/STOP for cue sequences.
- Release time and playback priority.
- Clear active / release all only with deliberate confirmation.

A playback has stable identity independent of its screen position or label. Moving a playback tile must not change its identity.

### Cue sequences and scene recording

A scene is a useful saved look, but the main show model should evolve toward cues inside sequences. Each cue needs an explicit record of changed attributes, timing, tracking/reference behavior and transitions. Sequence playback should support deterministic GO/BACK, cue index, fade, delay, follow/wait and loop policy. Avoid claiming tracking support until the engine and tests implement it.

### Effects and effect creator

Provide both:
1. Quick Effects: safe templates for breathe, sine wave, triangle, chase, alternating, color cycle and slow movement.
2. Effect Designer: target group/fixtures, attribute, generator/steps, speed, size/amplitude, center/offset, phase/spread, direction, width, BPM/beat division and blend/priority.

Effects are time-based engine layers, not CSS/UI animations. Use monotonic elapsed time and deterministic tests with an injected clock. Generic effects must exclude shutter/strobe, reset and fixture-control channels unless the user deliberately enables a specifically designed, safety-reviewed effect.

## Layering contract

The engine must compose contributions per fixture attribute, not overwrite a fixture's entire channel array.

Each contribution has:
- Fixture + attribute key.
- Source (programmer, playback, preset fader or effect).
- Explicit priority.
- Activation order / ownership token.
- Blend mode (initially Replace, Add and Multiply).
- Value and validated range.

Resolution rules:
- The highest-priority Replace contribution establishes the base value; equal-priority replacements use the attribute's HTP/LTP rule.
- Add/Multiply modifiers may alter that base only when their priority is at least the base owner's priority. This lets a deliberately higher-priority busking effect modify a running playback while preventing a lower-priority effect from disturbing a programmer override.
- If an attribute has modifiers but no Replace owner, only the highest-priority modifier tier establishes ownership.
- Intensity attributes default to HTP at equal priority.
- Color, position and discrete attributes default to LTP at equal priority.
- Fixture profiles may define explicit attribute behavior later.
- Replace layers resolve using HTP or LTP policy; additive/multiplicative modifiers are then applied in deterministic activation order.
- Grand master, output limits and blackout are final output-stage transforms, not ordinary programmer contributions.
- CLEAR removes programmer-owned contributions only. It must reveal the still-running playback or preset fader underneath.
- Releasing one effect removes only that effect's ownership; it must not clear unrelated programmer or playback values.

These defaults must be visible/documented and revisited when profile-level semantics are introduced. They are not a claim that all professional consoles use identical priority rules.

## Sunday Mode relationship

Sunday Mode is a separate operator layout over the same stable executors and playback engine. It exposes only the published controls selected in the Show Builder layout. It must not duplicate cues or create a separate set of live values.

## First implementation slices

1. Add and test the pure layer resolver, independent from API, persistence and hardware.
2. Build typed show-domain entities and versioned persistence for groups, presets, sequences, cues, effects, playbacks and layouts.
3. Replace fixture channel values as the live source of truth with in-memory programmer/playback layers. Persist only explicit show/programmer operations.
4. Implement fixture/group selection and attribute-level programmer ownership/clear.
5. Implement preset pools and independent preset-fader layers.
6. Implement executor/playback instances and cue sequences.
7. Implement deterministic effects and the effect creator.
8. Build the Show Builder live/busking UI; then expose selected executors through Sunday Mode.
9. Integrate and verify the exact DMX output transport.

Do not skip the engine/persistence slices to build a decorative busking screen first.


## Busking quality-of-life controls

The first production busking release should include these high-value controls after the core layer and playback semantics are stable:

- **Programmer snapshots:** a small bank of saved temporary programmer looks that can be recalled into the programmer or activated as a timed live look. This is ideal for worship moments that need a quick return to a known state.
- **Speed masters:** tap-tempo BPM controls that can drive selected chases/effects, with a rate multiplier and explicit phase-resync behavior. A playback should declare whether it follows a speed master or its own timing.
- **Busking fade master:** a configurable transition time applied when calling palettes or intensity looks, so a color or position change can be snapped or faded without consuming a cue playback.
- **Playback fader modes:** distinguish playback intensity, effect size, effect speed and rate control. The UI must label the active fader function; a generic fader should never silently change meaning.
- **Blind/preparation mode:** allow cue/effect/programmer edits to be previewed without changing the live output. The engine should maintain a separate preview state and only commit it after an explicit action.
- **Attribute-level release:** clear only selected fixture attributes or one effect instance, revealing the next eligible layer underneath.

These are deliberately staged. Programmer snapshots and speed masters are high-value busking features; blind editing and advanced fader modes should follow once the engine supports isolated preview and robust playback ownership.

## Reference material

- grandMA3 User Manual — presets and preset references: https://help.malighting.com/grandMA3/2.5/HTML/presets.html
- ChamSys MagicQ Manual — Live Programming (Busking): https://docs.chamsys.co.uk/magicq/1.9.9.x/manual/busking.html
- Daslight 5 — live mixer, FX engines, scene priorities, BPM and touch control: https://www.daslight.com/en/daslight5
- QLC+ v5 — Virtual Console pages, widgets, operation/edit modes and external controls: https://docs.qlcplus.org/v5/virtual-console
