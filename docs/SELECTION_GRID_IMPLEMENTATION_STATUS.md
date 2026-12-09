# KAVORA Selection Grid Implementation Status

Updated: 2026-12-09

## Implemented in this branch

### Backend
- Additive SQLite table for persistent fixture X/Y/Z grid coordinates.
- Deterministic initial placement based on universe and DMX address.
- Grid API:
  - `GET /api/grid`
  - `PUT /api/grid`
- Signed coordinate support with bounded values from -32 through +32.
- Batch layout validation rejects unknown/duplicate fixtures and occupied cells.
- Partial layout updates are merged against the existing full layout before collision validation.
- Stale fixture positions are cleaned after patch changes.
- Show export includes `grid_positions`; show import validates and restores them.
- Older version-1 show files without grid positions remain accepted and receive a deterministic default layout.

### Frontend
- Selection Grid in Show Builder.
- Operate and Setup modes.
- Ordered click selection, Ctrl/Cmd add/remove, Shift rectangular selection.
- Select all, clear, invert, odd/even, previous/next controls.
- Drag a selected fixture or selected set in Setup mode.
- Numeric X/Y/Z move for the current selected set.
- Z-layer selector, zoom controls, Ctrl+wheel zoom and scrollable viewport.
- Initial MAtricks-style group and wings distributor with step-through sub-selections.
- Fixture sheet and grid selection share the same selection state.
- Saved fixture groups can be recalled into the grid selection; current selection can populate the group editor.
- Multi-fixture programmer sliders write matching attributes to the backend programmer layer.
- Scene recording can be scoped to selected fixtures; with no selection it records the full patch.

## Important limitations (not yet a full grandMA3 replacement)

- The grid is a 2D X/Y view with Z-layer switching, not a rotatable 3D viewport.
- Grid cursor is currently a coordinate marker, not a complete command-line cursor workflow.
- Pan uses the scrollable viewport; there is no dedicated drag-pan gesture yet.
- MAtricks currently implements basic grouping, wings ordering and step navigation. Full per-axis block/group/width, phase/delay/speed, shuffle, shift and alignment modes remain future work.
- Programmer UI currently exposes 8-bit attribute sliders. Active/inactive layer visualization, Off, Blind, Preview, encoder pages and multi-attribute command syntax are not yet complete.
- Scene store currently supports create and selected-fixture scope. Numbered pools, Merge/Overwrite, sparse per-attribute scene records, preset pools and full Store dialog remain future work.
- Cue parts, detailed tracking editor and executor assignment/pages remain future work.
- Output is still simulator-only. No physical USB DMX output is claimed.

## Next implementation priorities

1. Add fixture profile metadata and a compact fixture sheet that displays attribute values and programmer activity.
2. Build attribute-aware preset pools (Dimmer, Position, Color, Beam, Focus) and a proper Store dialog with create/merge/overwrite.
3. Expand MAtricks into independent X/Y/Z axis transforms and deterministic shuffle/shift/phase distribution.
4. Add cue parts, cue timing and tracking visualization/editor.
5. Add executor pages with assignable sequence playback controls.
6. Build a multi-step phaser editor using the same ordered selection and MAtricks transform engine.
7. Add and test physical output drivers only after the exact DMX interface is identified.

## Safety and compatibility

- Do not overwrite an existing show database as part of this feature.
- Back up the SQLite database before deployment.
- Keep old show-file version 1 imports working.
- Keep simulator output clearly labeled until a physical transport has been configured and tested.
