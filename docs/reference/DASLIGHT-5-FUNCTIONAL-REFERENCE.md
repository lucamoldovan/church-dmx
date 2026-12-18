# Daslight 5 Functional Reference

> **Purpose:** Functional and interaction reference for KAVORA development, based on the 77-page Daslight 5 User Manual reviewed for this project.
>
> **Important:** This document describes observable product behavior and design requirements. It is not a claim about Daslight's proprietary source code, internal architecture, exact pixel measurements, undocumented algorithms, or hardware protocols. Where behavior is hardware-dependent, KAVORA must detect and report actual capability rather than imply universal support.
>
> **Product identity:** KAVORA remains its own product. Daslight 5 is a functional and workflow reference, not a branding or asset source.

## 1. Product model and workspaces

Daslight is a professional DMX lighting control environment organized around three major workspaces:

- **Setup:** fixture profiles, patching, universes, groups, selections, stage positions and fixture limitations.
- **Control:** fixture attributes, raw DMX channels, scene banks, scene programming, effects, live operation and playback.
- **Touch:** a user-configurable operator surface intended for simplified operation on desktop, tablet and phone.

These workspaces operate on one shared project and one shared lighting state. A value changed from a Touch control, external mapping or Control panel must reach the same underlying fixture/channel model.

Persistent application chrome should provide project/file actions, workspace navigation, global GO/playback access, BPM and beat controls, pulse threshold, input activity indicators, lock state and device/output status. The exact chrome can be adapted to KAVORA's existing shell.

## 2. Setup workspace

### 2.1 Fixture library and profiles

The fixture library supports searching by manufacturer/model, selecting fixture personalities/modes, importing profiles, and inspecting fixture information. The manual identifies SSL2 profiles and a library of more than 15,000 fixtures.

A useful profile model includes:
- Manufacturer, model and personality/mode.
- Channel count and channel definitions.
- Channel names, functions and DMX ranges.
- Coarse/fine 16-bit channel relationships where applicable.
- Pan/tilt definitions and movement ranges.
- Dimmer, shutter, color, gobo, beam, focus, zoom, iris and other attributes.
- Presets and semantic feature metadata.
- Beam/pixel layout information for multi-beam fixtures.

**KAVORA requirement:** profile-driven controls; do not hardcode a fixed set of controls for every fixture. Keep semantic attributes separate from raw DMX offsets so profile edits can remap stored values safely.

### 2.2 Patching and universes

Fixtures can be added by dragging from the library onto a patch grid or by using a patch configuration panel. Relevant fields include universe, starting address, quantity, fixture index and patch action.

A universe contains 512 DMX slots. Patching must:
- Validate addresses and channel ranges.
- Detect overlaps within the same universe.
- Support multiple universes and fixture personalities.
- Show occupied/free address ranges.
- Allow fixtures to be moved, duplicated, deleted and repatched.
- Keep fixture identity and semantic data stable when addresses change.

Provide both:
- **Grid view:** visual fixture blocks occupying DMX address ranges.
- **List view:** fixture name, profile/personality, universe, address and expandable channel details.

Context operations should include copy, paste, duplicate, delete, add to group and repatch.

### 2.3 Matrix and strip fixtures

Provide generators for pixel-based fixtures:
- Matrix: select LED mode, width, height, arrangement and supported color format (for example RGB/RGBW/WWCW).
- Strip: select LED mode and number of pixels.

Generated pixels/beams must be real addressable elements in the patch and output model, not decorative graphics.

### 2.4 Groups and selections

Groups organize fixtures by type or physical location (for example moving heads, front wash, stage PARs, LED bars and house lights). A group can contain different fixture types.

Support create, rename, delete, add/remove fixture, move fixture between groups and select group.

Selections are named subsets/orderings within a group. Support create, rename, delete, hide/show, select all, and preserve a fixture index ordering used by effects.

### 2.5 2D fixture/stage view

Represent fixtures spatially using appropriate shapes; multi-beam fixtures can show linked beam/pixel shapes. The view can communicate dimmer, color, shutter/strobe, iris and gobo state where useful.

Selection tools:
- Rectangle selection.
- Lasso selection.
- Drag-over/line selection.
- Select all and invert selection.
- Select every 2nd, 3rd or 4th indexed fixture.
- Shift selected fixture indexes up/down.

Positioning tools:
- Drag/drop positioning, pan, zoom and fit-to-view.
- Rectangle, line and circle spreading.
- Custom matrix positioning with rows, columns and index direction.
- Horizontal/vertical alignment and distribution.
- Rotation, resizing and custom index direction.

Multi-selection should support modifier-key selection. Spatial positions and logical effect index order must remain distinct concepts.

### 2.6 Fixture properties and limitations

Per-channel/profile properties include fading enable/disable, dimmer designation, minimum/maximum values, Pan inversion, Tilt inversion and Pan/Tilt swap.

Movement limitations can be edited visually using a boundary/area with draggable corners, moved as a whole, or entered numerically. Preview the beam and allow center/pan/tilt preview controls.

**Correctness requirement:** limitations must clamp/transform final output values in the output pipeline; they must not be visual-only.

## 3. Control workspace

The Control workspace combines programming and live show operation. A practical layout has:
- Fixture/group/selection view and attribute controls.
- Scene banks and scene buttons.
- A contextual inspector for Properties, Contents and Advanced settings.
- A compact global transport/toolbar.

Panels should be resizable/collapsible and support dense professional workflows rather than oversized dashboard cards.

### 3.1 Intelligent fixture Features

Expose only attributes supported by the selected fixtures. Typical feature tabs:
- Dimmer.
- Color.
- Position.
- Gobo.
- Beam.
- Focus.
- Other.
- Raw Faders.

Controls include buttons/presets, continuous sliders, numeric value editing, XY Pan/Tilt control, color picker with hue/saturation, and favorite colors. Provide profile-driven Beam On, Beam Off and Centre Beam actions. These actions must set the relevant profile-defined channels safely.

### 3.2 Raw DMX faders

Display each profile channel with channel number/name, current 0–255 value, fader, enabled state and presets. Support drag, numeric editing and context actions.

**Critical semantic distinction:**
- Channel OFF means the scene does not contribute/override that channel.
- Channel ON with value 0 means the scene explicitly outputs zero for that channel.

Never collapse these two states into one value. This distinction is essential for scene merging.

### 3.3 Linear Fan

Linear Fan distributes values across selected fixtures according to fixture index. Support fan-from-start and fan-from-centre, with relevant value/range controls. Use the saved selection index order, not arbitrary screen position.

### 3.4 Scene banks

Scenes are organized in banks. Normally one scene is active per bank, while different banks can run simultaneously and merge their channel contributions.

Bank operations:
- Create, rename, delete.
- Add/remove/reorder scenes.
- Reorder and collapse/expand banks.
- Move scenes between banks.
- Previous/next scene and transport controls where relevant.

Scene buttons have separate trigger and edit/select affordances. Context operations include rename, delete, duplicate, create Super Scene, enter Edit/Blind Edit, change button color and create a Touch button.

Drag-and-drop should reorder scenes and move them between banks.

## 4. Scene types and effects

The manual describes ten scene types. Treat each as a distinct data/editor/playback model, not a cosmetic variation of one generic scene.

1. **Static:** fixed per-fixture/channel values.
2. **Steps:** ordered static looks, each with fade and hold time; add/remove/reorder/copy/paste steps, multi-select, edit timing and loop.
3. **Colour FX:** dynamic color palette/effects, up to ten palette colors in the described editor, effect variants such as rainbow/sparkle/Knight Rider and effect-specific parameters.
4. **Chaser FX:** sequential effects across fixtures using selection/index order and assigned Features.
5. **Move FX:** Pan/Tilt movement shapes including circle, curve and polygon; editable points, add/remove/drag points, move/resize/rotate shape, absolute/relative modes.
6. **Value FX:** value-based modulation (black-to-white/0–100) using assigned Features.
7. **Curve FX:** waveform modulation with waveform, rate, size, phase and absolute/relative behavior.
8. **Mappings:** spatially map visual content/effects to fixture positions; resizable/repositionable area, effect parameters, image/video/text/scrolling text and Feature assignment.
9. **Colour Mappings:** spatial mapping specifically for fixture color/pixels.
10. **Super Scene:** multitrack timeline containing scenes and audio.

### 4.1 Effect assignment and racks

Effects may require selecting fixtures and assigning them to the effect. Chaser FX, Value FX, Curve FX and Mappings also require assigning the relevant Features and configuring their ranges.

A scene may contain an effect rack with multiple compatible effects, each with its own fixture/feature assignment and parameters. Static and Steps are not stacked using this rack mechanism. Relative Move/Curve behavior has compatibility constraints with other effects in the same rack; validate mode compatibility rather than silently mixing incompatible modes.

Effects must use fixture index order consistently.

## 5. Scene inspector and playback

The scene inspector has Properties, Contents and Advanced sections.

### 5.1 Properties

Relevant controls include dimmer, speed, phase, size, playback position, reverse, pause, forward, bounce, driving/synchronization mode, starting mode, duration, fade-in, fade-out and fade speed.

Live control dials can be configured to target a specific Feature, not just overall intensity.

### 5.2 Synchronization

Documented driving modes:
- Off: normal duration-based playback.
- BeatGO: manually triggered beat divisions.
- BPM: synchronize to project tempo.
- Pulse: advance when audio peaks cross a threshold.

Beat controls include previous/next division, BeatGO, half division and double division. Pulse requires an audio input and threshold.

BPM sources described by the manual:
- Tap Tempo.
- Audio Sync.
- MIDI Clock Sync.
- Ableton Link Sync.

### 5.3 Advanced playback

Support scene priority, Always Loop, Play N Times, loop count, jump to next/previous/custom scene and Release at End.

Channel merge behavior described by the manual:
- Different channels from active scenes can merge.
- When multiple scenes contribute to the same channel, higher priority wins.
- At equal priority, the most recently triggered scene wins.

Make this deterministic and testable in the shared output engine.

## 6. Super Scenes / timeline

A Super Scene is a multitrack show timeline that can combine scene blocks and audio blocks.

Timeline model:
- Horizontal time axis and vertically stacked tracks.
- An empty track is always available; adding content to it creates another empty track.
- Scene tracks accept scene blocks; audio tracks accept audio blocks.
- Scene blocks cannot overlap on the same track.
- Different scenes from different banks can occupy the same track.
- A Super Scene cannot be nested inside another Super Scene.

Operations:
- Drag scenes from banks into tracks.
- Insert via context menu.
- Move blocks, change duration, loop, truncate, fade in/out.
- Zoom and scroll timeline.
- Snap to grid; the manual describes a 0.04-second placement grid.
- Allow/disallow overlap where applicable.
- Lock and hide tracks.

Audio:
- Import by drag/drop or Insert Audio.
- Position, loop, truncate and fade audio.
- Display waveform when expanded.
- Provide volume automation.

Automation:
- Scene tracks: dimmer and phasing automation.
- Audio tracks: volume automation.
- Double-click to add a point; drag to move; double-click a point to delete; drag automation line to move points together.

Playback:
- Play/resume, start from beginning, spacebar playback, Shift+Space to restart.
- Visible playback marker and adjustable end marker.
- Loop at end marker.

Static scene values can also be edited in Super Scene Edit mode and triggered alongside timeline content.

**KAVORA guidance:** build a real timeline engine using shared scene definitions and the same output/priority pipeline. Do not implement Super Scenes as disconnected animations.

## 7. Live operation and editing modes

Three distinct modes:

- **Edit:** permanently changes scene data; normal edits may affect output.
- **Blind Edit:** permanently changes scene data without outputting that scene's values while editing, allowing programming while another show is running.
- **Live:** temporary overrides applied over the running show without permanently modifying the scene.

Live edits should be visibly distinguished (the manual describes a yellow indicator). They remain separate from stored scene values and are resolved through the priority/override pipeline.

Reset operations include Reset All Beams and Reset Selected Beams. Switching from Live to Edit/Blind Edit resets live edits according to the described workflow.

Snapshots:
1. Save adjusted live values into the current scene.
2. Snapshot all active values into a new scene.
3. Snapshot only adjusted live values into a new scene.

Project settings include Live Edit priority, keeping live edit data and resetting live edits when a new scene is triggered.

## 8. External mappings and synchronization

Mappings let external hardware/software operate internal controls. The manual describes colored overlays:
- MIDI: purple.
- DMX input: light blue.
- Dry contact: orange.
- OSC: dark blue.
- Keyboard: red.
- Touch: green.

General workflow: enable mapping mode, select a software function, trigger/choose an external control, save the mapping, then configure it in the mapping inspector.

### 8.1 MIDI

Support MIDI input/output device selection, software button/fader/dial mapping, channels, note assignments, CC assignments and output feedback where supported.

Button mapping options include target, input device/channel/note, Push/Toggle/Flash/fixed on/off behavior, output device/channel/velocity and control state.

Fader/dial mappings include target, device/channel/controller, absolute/incremental/relative mode, min/max, invert, increment size and loop.

### 8.2 DMX input

When supported by the selected interface, enable DMX input and map incoming DMX channels to scenes, faders and other controls.

### 8.3 Dry contact

For compatible hardware, map physical contact ports to scene triggers and mixer/fader functions. Detect hardware capability before presenting active ports.

### 8.4 OSC

OSC uses UDP/IP. Settings include input/output enablement, incoming/outgoing ports, output mode (broadcast, localhost or explicit IP) and destination IP. Allow mapping OSC messages to software controls.

### 8.5 Keyboard

Allow keyboard shortcuts to be mapped to supported software functions and edited later.

### 8.6 BPM and audio pulse

Expose current BPM, manual entry, Tap Tempo, audio input selection, MIDI Clock source, Ableton Link connection, beat divisions and pulse threshold.

### 8.7 Live Mixer

Provide a mixer for each fixture group and an All Fixtures mixer. The manual illustrates dimmer, hue, saturation, flash/effect and additional movement/effect controls. Mixer controls should be mappable.

## 9. Touch interface and remote operation

Touch is a customizable operator surface, not merely a smaller Control workspace.

Editor:
- Editable grid, control library, page navigation, edit mode, zoom and detached window.
- Drag controls onto grid.
- Prevent overlapping controls.
- Resize where supported.

Eight documented control types:
1. Label.
2. Image.
3. Button.
4. Fader.
5. Dial.
6. Incremental Wheel.
7. Colour Wheel.
8. XY Grid.

Controls support relevant operations such as add/delete/cut/copy/paste/rename, display color, resize, background image and icon selection.

Buttons have Push (active while held) and Toggle (alternate on/off) modes.

Mapping:
- Automatic mapping via modifier-click on a supported function.
- Manual mapping by selecting a function and activating a Touch control.
- Mapping list/configuration, ranges, duplication and multiple Touch controls per function.

Remote:
- Discover instances on local network.
- Display IP and refresh instances.
- Connect and retrieve Touch pages.
- Responsive layout for phone/tablet.
- Operate buttons, faders, dials and page navigation.

**KAVORA guidance:** implement the Touch surface as a responsive web UI backed by authenticated WebSocket control. Keep the desktop app local-first and do not expose an unauthenticated control server to the LAN.

## 10. Additional tools and professional features

### 10.1 3D visualizer

The manual describes a separate Easy View 2 application. Features include importing patched fixtures, empty 3D projects, adding 3D models, positioning/rotating/scaling objects, alignment, undo/redo, grid/object snapping, render quality and grid spacing, always-on-top and DMX visualization.

Treat this as a separate advanced module. The manual does not specify the underlying renderer or internal protocol.

### 10.2 Hardware Manager

Detect connected interfaces, show devices, update firmware, view licenses and configure device/standalone settings and internal clock/calendar where supported.

### 10.3 DMX Levels Monitor

Real-time universe/channel monitor showing current output values. KAVORA can additionally provide channel search and fixture filtering as product improvements.

### 10.4 Standalone programming

For compatible interfaces only:
- Select device.
- Add/remove scenes to standalone memory.
- Assign zones and fixture groups.
- Configure zone order or LTP (Last Takes Priority).
- Write, read, test and stop standalone playback.
- Trigger via hardware contact ports.
- Configure loops and jump-after-loop behavior.
- Calendar triggers: appointed time, repeating time slot and sunrise/sunset.
- Schedule daily, annual dates, date ranges and weekdays.

All standalone features must be capability-gated by the actual interface. Do not imply support on generic USB adapters.

### 10.5 MIDI Watcher

Debug incoming/outgoing MIDI messages with command type, channel, number, level and device.

### 10.6 Project management

The manual identifies Daslight's .dvc project format and operations including New, Open, Open Recent, Import Patch, Import Scenes, Check Missing Files, Save and Save As.

KAVORA should retain its own documented project format. Do not claim compatibility with proprietary .dvc files without a verified parser/importer.

### 10.7 Global indicators and lock

The manual describes six input-activity indicators, workspace lock with optional password and CPU load indicator. KAVORA should also show explicit device/output fault state.

## 11. Settings and device configuration

Organize settings into clear sections:
- Project and live-edit behavior.
- Devices and hardware.
- MIDI, audio and BPM.
- OSC.
- DMX routing and universe direction.
- Art-Net/network output.

The manual lists multiple proprietary interface families and Art-Net devices. KAVORA must not copy vendor compatibility claims. It should enumerate only drivers actually implemented and tested.

Art-Net configuration should include device name, IP, network mask, software universe mapping, Art-Net universe, broadcast and remove. Network interface selection should be explicit where multiple adapters exist.

## 12. UI/UX design language

The reference is a dense professional desktop console, not a generic card dashboard.

Recommended KAVORA design principles:
- Dark charcoal surfaces and compact panels.
- Small readable typography.
- Flat controls, subtle borders and separators.
- Tight spacing and high information density.
- Minimal rounded corners and decorative gradients.
- Resizable/collapsible panels and detached tool windows where useful.
- Context menus, tooltips, keyboard shortcuts, drag/drop and direct numeric editing.
- Zoomable fixture view and timeline.
- Color should communicate function/state, not decoration.

Suggested starting tokens (KAVORA design choices, not measured Daslight colors):
- Main canvas: #191919.
- Panels: #292929.
- Controls: #393939.
- Primary text: #E7E7E7.

Mapping overlay colors should be consistent: MIDI purple, DMX input light blue, dry contact orange, OSC dark blue, keyboard red, Touch green. Yellow can identify temporary live-edited values; green can indicate normal active/selected states.

Important interaction details:
1. Right-click opens context menus.
2. Double-click numeric values to edit directly.
3. Drag fixture/group objects to reposition.
4. Fixture selection changes available Features.
5. Selecting a scene and triggering it are separate actions.
6. Channel OFF differs from channel ON at zero.
7. Blind editing must not interrupt active output.
8. Touch controls cannot overlap.
9. Effects follow fixture index ordering.
10. Priority resolves conflicting channel contributions.

## 13. Fidelity boundaries and open questions

The manual is a functional reference, not a complete implementation specification. It does not establish:
- Exact pixel measurements, fonts, spacing or all screen layouts.
- Proprietary effect algorithms or all parameter formulas.
- The internal .dvc serialization format.
- Private hardware protocols or firmware behavior.
- Universal availability of standalone, DMX input, dry contact or Art-Net features.
- Exact output timing/latency guarantees for every interface.

Where exact fidelity matters, compare the behavior against a running Daslight installation and record reproducible test cases. Do not invent undocumented behavior.

## 14. Source coverage

Reviewed source: Daslight 5 User Manual, 77 pages. Main sections:
- pp. 4–16: quick start/workflows.
- pp. 17–19: introduction and new features.
- pp. 20–28: Setup.
- pp. 29–42: Control, fixture features, scenes and properties.
- pp. 43–46: Super Scenes.
- pp. 47–61: Live operation, mappings, synchronization and mixer.
- pp. 62–66: Touch and remote.
- pp. 67–76: visualizer, hardware, standalone, MIDI Watcher, project and devices.
