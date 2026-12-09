# KAVORA Selection Grid, Programmer, Scenes and Cue Workflow

This document translates the documented grandMA3 operating concepts into an original KAVORA implementation plan. It is a behavior specification, not a claim that the current application already implements these features. Do not copy MA artwork, icons, wording, or proprietary assets.

## 1. Product rule: the grid is data, not decoration

The Selection Grid is an independent logical 3D arrangement of fixtures. It is not the patch order, DMX address order, fixture-list order, or necessarily the physical 3D stage position.

Every fixture needs persistent logical coordinates:

- `grid_x`, `grid_y`, `grid_z`: signed integer coordinates; negative coordinates are valid.
- A fixture may share a coordinate with another fixture only when the user explicitly permits stacking / same-cell placement. Default behavior should prevent accidental collisions.
- Grid coordinates survive sorting, patch edits, reloads, group recall, and show export/import.
- A group stores both fixture membership and the ordered grid arrangement at the time it is stored. Recalling a group restores its selection order and its stored grid context; it must not overwrite the current fixture patch coordinates unless the user explicitly chooses a grid-restore action.
- A future 3D stage view may provide a one-way “derive grid from stage view” command. The two models remain separate.

### Grid view behavior

The primary grid view is a dense coordinate plane with:
- X increasing left-to-right, Y increasing top-to-bottom, and a Z-layer selector.
- Visible coordinate rulers, origin marker at (0,0,0), optional gridlines, centerlines, selection bounds, and a movable grid cursor.
- A compact fixture tile showing fixture ID/name, selection state, and a small output/programmer status indicator.
- Selection order is visible separately from fixture ID. The first fixture in the active selection is visually strongest; other selected fixtures remain visibly selected.
- The grid is pan/zoom capable. Mouse wheel zooms around the pointer; middle/right drag pans; touch pinch/pan is supported.
- Fit-to-content returns to all patched fixtures and the origin. Auto-scroll keeps the active fixture/cursor visible.
- X/Y planar view is the first deliverable. Z is still persisted and filterable; a true rotatable 3D grid can follow without changing the data model.

### Grid modes

**Operate mode**
- Clicking a tile selects it.
- Ctrl/Cmd-click toggles membership while preserving the existing order of other selected fixtures.
- Shift-click selects a rectangular coordinate range when the start and end cells are defined.
- Dragging a selection marquee selects fixtures within the rectangle.
- Clicking empty space moves the grid cursor but does not silently move fixtures.
- Clicking a fixture selects it; double-click may focus it in the fixture sheet.

**Setup mode**
- An explicit Setup toggle is required. The UI must make this mode unmistakable.
- Dragging a fixture tile changes its logical grid coordinates; it must never change selection membership or DMX patch address.
- Multi-selected fixtures can be moved together while preserving relative offsets.
- Numeric X/Y/Z coordinate entry is available for precision.
- Collision behavior is explicit: reject, swap, or allow stack; default is reject.
- Undo/redo must cover coordinate edits.
- Negative coordinates are valid.

**Grid cursor**
- Cursor is independent of fixture selection.
- Cursor modes: None, Append X, Newline.
- Append X advances to the next available X cell after a selection; Newline moves to X=0 on the next Y row.
- Arrow keys move the cursor; command entry can set `GRID x / y / z`.
- Rectangular cursor ranges can be specified by drag or command syntax.
- “Preserve offsets” determines whether stored group/preset/sequence selection context keeps coordinate gaps or normalizes the selected range to origin.

### Selection operations

The selection model is ordered, not merely a set:
- Select by fixture ID, name, type, universe, group, and grid range.
- Add, remove, toggle, replace, clear.
- Next/previous selection stepping.
- Odd/even, invert, first/last, range, and select all in current filtered scope.
- Group recall restores the saved ordered membership.
- Selection 1 and Selection 2 are independent working selections; copying selection and copying values are distinct actions.
- Fixture sheet, grid, programmer and command line all read/write the same selection state.

## 2. MAtricks-inspired selection transform

MAtricks is not a visual effect by itself. It transforms how an ordered fixture selection is divided and how ranges are distributed over that selection.

Implement one shared transform engine, not separate UI-only calculations.

Per axis (X/Y/Z), support:
- Axis step / active sub-selection index.
- Block: number of consecutive fixtures treated as one unit.
- Group: interleaving count (e.g. 10 fixtures into 2 groups: 1,3,5,7,9 and 2,4,6,8,10).
- Wings: mirrored distribution from center.
- Width: active range width.
- Align range: calculate interpolation across the full selection or independently within each row/column.
- Invert: reverse the direction of a range on that axis.

Layer distribution:
- Fade From/To
- Delay From/To
- Speed From/To
- Phase From/To

Shuffle and shift:
- Deterministic seeded shuffle per axis; same seed + same selected fixtures gives same result.
- Linked shuffle keeps parallel rows aligned; unlinked shuffles each row independently.
- Shift moves the active pattern by signed coordinate steps.
- Reset/deactivate restores the original selection order.

Persist MAtricks presets in a numbered pool. The UI must show when a transform is active, and must distinguish the primary selection from the currently active sub-selection.

## 3. Programmer model

The current channel controls call the backend's programmer layer, but the frontend still behaves like a single-fixture channel editor. The next console architecture must expose a true multi-fixture programmer.

Programmer state is temporary and separate from:
- Fixture patch definitions
- Stored groups
- Presets
- Scenes
- Cue/sequence playback
- Final DMX output

For each fixture + attribute, track:
- Value
- Active/inactive state
- Source / ownership
- Absolute or relative mode
- Optional fade/delay metadata
- Whether the value is stored, tracked, or currently only previewed

Required commands:
- Clear all programmer values
- Clear selected fixtures
- Clear selected attributes
- Off / deactivate selected values without deleting the value
- Blind mode: edit programmer without changing live output
- Preview mode: temporarily inspect a look without committing it to the live programmer
- Store from programmer
- Update an existing stored object from programmer

Programmer and playback must resolve through a documented priority/blending model. A “clear programmer” action must remove only programmer ownership; it must not clear playback layers or stored fixture defaults.

## 4. Creating a scene / look

KAVORA currently has a simple `recordScene(name)` operation. The UI must evolve into a deliberate Store workflow rather than silently snapshotting whatever values happen to be on output.

Recommended scene creation flow:
1. User selects fixtures using the grid, a group, or the fixture sheet.
2. User edits one or more attributes in the programmer. These edits are visible in the fixture sheet and grid status.
3. User chooses Store > Scene / Look.
4. A compact Store dialog shows the target pool slot/name and data source:
   - Programmer (default)
   - Current output (explicit advanced option)
5. Scope is explicit:
   - All programmer values
   - Only values for selected fixtures
   - Only currently active attributes
6. Store behavior is explicit:
   - Create new
   - Merge into existing
   - Overwrite existing
   - Cancel
7. Scene object stores sparse fixture-attribute values and metadata. It must not store unselected or untouched attributes as accidental zero values.
8. User can label, color-code, renumber, duplicate, update, and delete the scene pool object.
9. Recalling a scene creates a playback contribution with fade timing. It does not write the recalled values into the programmer or mutate fixture definitions.
10. A clear/release action removes that scene's playback contribution without clearing unrelated sequence or programmer layers.

A “scene” in KAVORA is a reusable look object. A “cue” is a timed state inside a sequence. Do not conflate the two in the data model or UI.

## 5. Creating cues and sequences

A sequence owns an ordered cue list. Cues contain sparse attribute data and transition behavior.

Recommended workflow:
1. Create or select a sequence from the Sequence Pool.
2. Select fixtures and build a look in the programmer.
3. Press Store Cue. The default destination is the selected sequence and the next available cue number.
4. If the destination cue is empty, create it. If it already exists, prompt for Merge, Overwrite, Cue Only, or Cancel; never silently destroy data.
5. The Sequence Sheet displays cue number, part, name, trigger, fade, delay, follow/hold, tracking, and active playback state.
6. Cue parts permit independent attribute timing (e.g. intensity fades in quickly while color changes slowly).
7. Sparse values track from previous cues unless explicitly changed. The UI must distinguish hard values from tracked values.
8. GO/BACK/PAUSE/RESUME/STOP control the sequence state.
9. Executors are assignable controls that send commands to sequences. A sequence remains the playback object; multiple executors assigned to it share its playback state.
10. Store settings (source, scope, merge/overwrite behavior, tracking behavior) are explicit and user-configurable.

The current implementation has sparse cue values and basic sequence playback, but lacks cue parts, a full store dialog, detailed tracking display, and executor assignment pages. Build these without breaking existing show files.

## 6. Console layout

Desktop-first multi-window console layout:
- Top status strip: show, engine, transport, universe, master, blackout, clock, alerts.
- Main programmable work area: Selection Grid + Fixture Sheet + Programmer/attribute controls.
- Data pools: Groups, Presets, Sequences, Effects, MAtricks, Pages.
- Sequence Sheet and Executors as independent windows/panes.
- Command line and command history anchored to the bottom.
- Windows are resizable, rearrangeable, and saved as workspace layouts.
- No marketing dashboard cards, gradients, or giant hero panels in programmer mode. Use dense sheets, rows, compact pool cells, faders, encoder-style controls and precise status color.

## 7. Data model and migration requirements

Do not overload fixture names, DMX addresses, or array positions as grid coordinates.

Suggested additive schema:
- `fixture_grid_positions(fixture_id PRIMARY KEY, x INTEGER, y INTEGER, z INTEGER)`, foreign-keyed to fixtures.
- `grid_layouts(id, name, is_default, created_at, updated_at)` if named alternative layouts are later required.
- `selection_groups` preserve ordered fixture IDs and optional coordinate snapshots.
- `programmer_values(fixture_id, attribute, value, active, mode, updated_order)`.
- `preset_objects(id, pool_type, slot, name, scope_json, values_json, appearance_json)`.
- `sequence_cue_parts` or equivalent normalized cue-part records.
- `executor_assignments(page, executor, target_type, target_id, fader_mode, button_actions, label, appearance)`.

All schema changes must be additive, versioned SQLite migrations. Existing databases must open without losing fixtures, scenes, groups, or sequences. Show import/export must round-trip new fields and remain backward-compatible with version 1 show files.

## 8. Implementation phases and acceptance tests

### Phase A — Selection Grid foundation
- Add persistent signed X/Y/Z positions with migration and backward-compatible import/export.
- Add Setup mode, tile drag, multi-select, rectangular marquee, coordinate entry, cursor, pan/zoom, fit, Z filter.
- Add selection state shared with fixture sheet and groups.
- Test: restart retains positions; negative coordinates work; patch sorting does not move tiles; drag in Setup changes only grid position; click in Operate changes selection only; deleting a fixture removes its grid position; show export/import preserves positions.

### Phase B — Ordered selection and MAtricks
- Implement stable ordered selection operations and deterministic transform engine.
- Add X/Y/Z axis, block, group, wings, width, align range, phase/delay/speed distribution, shuffle and shift.
- Test known vectors (10 fixtures / 2 groups => odd/even interleave; wings mirror; seeded shuffle repeats identically; reset restores order).

### Phase C — Programmer and store workflow
- Multi-fixture attribute editing, active/inactive markers, blind/preview, clear semantics, per-attribute ownership.
- Scene Store dialog with source/scope/merge/overwrite and sparse data.
- Test no accidental zeroing, no programmer/playback cross-clear, blind never reaches output, merge retains untouched values, overwrite replaces only target object.

### Phase D — Sequence Sheet and Executors
- Cue parts, tracking display/editing, trigger/fade/delay/follow, executor pages and assignments.
- Test cue ordering, sparse tracking, independent part timing, multiple executors controlling one sequence, safe stop/release.

### Phase E — Phaser / effects and physical output
- Multi-step phaser editor using the same selection/MAtricks transform engine.
- USB, Art-Net and sACN drivers behind the existing output adapter boundary.
- Never claim physical output is active when the simulator is selected. Identify the exact USB interface before selecting a driver.

## 9. Current codebase audit (branch feature/grandma-inspired-console)

Observed from source:
- Rust/Axum + SQLite backend, React/TypeScript frontend.
- Fixture records currently contain patch identity, universe, address and channels only. No grid coordinates exist.
- The backend currently has no Selection Grid or selection endpoint.
- Frontend selection is a single `selectedId`, not an ordered multi-selection.
- Channel edits write to the backend programmer layer, but UI only exposes one selected fixture at a time.
- Existing groups persist fixture IDs, but not explicit grid arrangement or selection order guarantees.
- Scenes are currently recorded by the backend scene endpoint from resolved fixture values; this is not yet a full programmer Store workflow.
- Cue records already use sparse per-fixture channel arrays with `null` meaning track previous value. This is a useful base for real tracking.
- Cue sequences have basic create/record/go/back/pause/resume/stop support, but no cue parts or executor assignment model.
- Effects currently expose basic deterministic waveforms; there is no dedicated multi-step phaser editor or full MAtricks transform.
- Output currently reports simulator mode; physical DMX is not implemented.

Do not tell the user to run the application as a “grandMA-like console” until Phase A and the core programmer workflow have passed their acceptance tests.
