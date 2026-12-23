# Interaction flows the native app must match

The UI is rewritten (MAP milestone 4), so `diff` cannot prove it. These flows do. Each flow runs on
the TS app at `003ed1ce49` and on the Rust app, and the resulting document (a canonical scene-graph
dump), the written files and the canvas pixels are compared. Format and driver:
`research/ui-parity.md` (one YAML file per flow under `parity/flows/`, steps in scene coordinates,
checkpoints `doc`, `canvas` and `file`; a Playwright interpreter records the TS side; the Rust side
runs in-process on Slint's testing backend). Node ids must use a fixed id session
(`packages/scene-graph/src/ids.ts:10-35`).

State on 2026-12-23: 51 flow files, all pass on both sides. F15 has no file: a kill cannot be recorded in the browser, so
`rust/desktop/tests/recovery.rs` proves it. F25 is `flows/menu` M01 to M13.

## Core flows

| # | Flow | Checks |
|---|---|---|
| F01 | New document, create a frame with the Frame tool (F), drag 200×120 | doc |
| F02 | Draw rectangle, ellipse, line, polygon, star, pen path, pencil stroke | doc, canvas |
| F03 | Select by click, shift-click, marquee; select all (⌘A); deselect (Esc) | doc (selection) |
| F04 | Move by drag and by arrow keys (1 px, ⇧ 10 px); snapping to siblings | doc |
| F05 | Resize by handles, with ⇧ (aspect) and ⌥ (from centre); rotate | doc |
| F06 | Text: create, type mixed scripts and emoji, select range, change font size and weight | doc, canvas |
| F07 | Undo and redo across F01–F06 (⌘Z, ⇧⌘Z) | doc |
| F08 | Group, ungroup, frame selection, auto layout on and off (⇧A), gap and padding edits | doc |
| F09 | Components: create component, instance, override, detach, variants | doc |
| F10 | Variables: create collection and variable, bind a fill, switch mode | doc |
| F11 | Prototype: add a reaction between two frames, preview | doc |
| F12 | Comments: add, reply, resolve | doc |
| F13 | Save to `.fig` and `.pen`, reopen, compare document | file, doc |
| F14 | Autosave in place after 3 s, on blur and on hide (`research/persistence.md`) | file |
| F15 | Crash recovery: kill during edit, relaunch, recover | doc |
| F16 | Quit with unsaved changes: prompt, save, discard, cancel | file |
| F17 | Outside change to the open file is detected and offered for reload | doc |
| F18 | Export selection and page as PNG, SVG, PDF, JSX, HTML | file |
| F19 | Import SVG, HTML/JSX paste, `.fig` clipboard paste | doc |
| F20 | Pages: add, rename, reorder, switch | doc |
| F21 | Layers panel: rename, reorder by drag, hide, lock | doc |
| F22 | Built-in browser: open URL, screenshot to canvas (ADR-006, ADR-018) | doc |
| F23 | Image AI, stock photo, vectorize with stubbed HTTP (ADR-006) | doc |
| F24 | Zoom and pan: ⌘+, ⌘-, ⇧1, ⇧2, space-drag, pinch | canvas |
| F25 | Every menu item in `src/app/shell/menu/schema.ts` that belongs to a kept feature | per item |

## Panel flows

Recorded for the controls the core flows never touched (`flows/ui`, `flows/libraries`). `flows/menu` M01 to M13 sweep the kept menu
items of F25.

| # | Flow | Checks |
|---|---|---|
| L01 | Assets panel: insert a local component as an instance from the list view, then undo. | doc |
| L02 | Libraries: publish a component, use it in another document, change and republish it, update the instance from Library updates, then undo. | doc |
| UI01 | Rename two layers at once: match and replacement with ascending numbers, then undo. | doc |
| UI02 | Text link: add to a text layer, change its address, remove it. | doc |
| UI03 | Insert a Material Symbols icon, swap it, fill it, edit its path, reset it, undo all. | doc, canvas |
| UI04 | Split the view right, edit in the second pane, close it. | doc |
| UI05 | Canvas context menu: duplicate one layer, bring it to front, group two, undo. | doc, canvas |
| UI06 | Canvas context menu: create a component, create an instance, detach it, undo. | doc, canvas |
| UI07 | Design panel number field: scrub the width, step it with the arrow keys, undo. | doc, canvas |
| UI08 | Fill picker gradient: change the type, add, move, recolour and remove a stop, undo. | doc, canvas |
| UI09 | Variables dialog: add a mode, rename the collection, delete the mode, alias a variable, undo. | doc, canvas, file |
| UI10 | Instance properties: toggle a boolean, edit a text property, swap the nested instance's icon, reset all changes, undo. | doc, canvas |
| UI11 | Component set: add a variant property, rename a value, undo. | doc, canvas |
| UI12 | Prototype: an interaction that sets a variable, then the same one as a conditional, undo. | doc, canvas, file |
| UI13 | Board nodes: a sticky note's colour, text size and author; a connector's line, weight, dashes and colour. | doc, canvas |

## Flow sources in the TS suite

Specs in `tests/e2e/` by folder, and whether they feed flows. The research estimate for the whole
suite: ~19% become render fixtures, ~38% flows, ~14% hand-written native tests, ~29% do not carry
over (`research/ui-parity.md`).

| Folder | Specs | Use |
|---|---:|---|
| canvas | 104 | flows and render fixtures |
| properties | 38 | flows |
| app | 27 | flows (shell, tabs, files) |
| settings | 23 | flows for kept sections only |
| native | 15 | hand-written native tests |
| editor | 13 | flows |
| components, design | 11 each | flows |
| clipboard, fonts, keyboard | 10 each | flows |
| code | 9 | flows for the static code view (ADR-008) |
| color-picker, layers, text | 8 each | flows |
| panels | 7 | flows |
| tools, variables, dom-css | 6 each | flows |
| toolbar | 5 | flows |
| comments | 4 | flows |
| export, pages, prototype, viewport, perf | 3 each | flows (perf: measured separately) |
| snap, stroke-picker, storage, context-menu, ui | 2 each | flows |
| design-check, scene, image-ai, vectorize | 1 each | flows |
| `autosave.spec.ts`, `recovery.spec.ts` | 2 | F14, F15 |
| chat 44, storybook 21, collab 8, cloud 2, slides 2, embed 1, goodies 1, brand 1 | 80 | not carried (dropped or later) |

## Keyboard shortcuts

Every shortcut marked implemented in `packages/docs/reference/keyboard-shortcuts.md` at
`003ed1ce49` gets a flow step. ⌘ is Ctrl on Windows and Linux.

### Tools

| Keys | Action |
|---|---|
| V | Move/Select |
| K | Scale |
| H | Hand |
| F or A | Frame |
| ⇧S | Section |
| S | Slice |
| R | Rectangle |
| O | Ellipse |
| L | Line |
| — | Polygon |
| — | Star |
| P | Pen |
| ⇧P | Pencil |
| T | Text |
| — | Sticky note (FigJam) |
| — | Connector (FigJam) |
| C | Comment |
| I | Eyedropper |

### File

| Keys | Action |
|---|---|
| ⌘N | New Design |
| ⌘T | New Tab |
| ⌘O | Open File |
| ⇧⌘K | Place Image |
| ⌘W | Close Tab |
| ⌃⇥ / ⌃⇧⇥ | Next / Previous Tab |
| ⌘S | Save |
| ⇧⌘S | Save As |
| ⌥⌘S | Save to Version History (Cloud documents) |
| ⇧⌘E | Export Selection as PNG |
| ⌘, | Settings |

### Edit

| Keys | Action |
|---|---|
| ⌘Z | Undo |
| ⇧⌘Z or ⌘Y | Redo |
| ⌘X | Cut |
| ⌘C | Copy |
| ⌘V | Paste |
| ⇧⌘R | Paste to Replace |
| ⌘D | Duplicate |
| ⌫ or Delete | Delete |
| ⌘A | Select All |
| ⇧⌘A | Select Inverse |
| ⇧⌘C | Copy as PNG |
| ⌥⌘C | Copy Properties |
| ⌥⌘V | Paste Properties |
| ⌘F | Find Layers (by name, on the shown page) |

### View

| Keys | Action |
|---|---|
| ⇧' | Pixel Grid |
| ⇧⌘' | Snap to Pixel Grid |
| ⇧R | Rulers |
| ⇧C | Show/Hide Comments |
| ⌥⌘\\ | Show/Hide Multiplayer Cursors (people's and AI agents') |
| ⌘\\ | Show/Hide UI |
| ⌥⌘↩ | Preview controls |
| ⌘↩ | Present slides |
| ⌘= | Zoom In |
| ⌘- | Zoom Out |
| + / - | Zoom In / Out |
| ⌘0 | Zoom to 100% |
| ⇧0 | Zoom to 100% (alt) |
| ⌘1 | Zoom to Fit |
| ⌘2 | Zoom to Selection |
| ⇧1 | Zoom to Fit (alt) |
| ⇧2 | Zoom to Selection (alt) |
| N | Zoom to Next Frame |
| ⇧N | Zoom to Previous Frame |
| Page Down | Next Page |
| Page Up | Previous Page |
| Z | Zoom Tool (hold to zoom, tap to keep it) |
| ⌘J | Toggle AI Chat |
| ⌘K | Command Palette |
| ? | Keyboard Shortcuts |

### Selection

| Keys | Action |
|---|---|
| ↩ | Select Children |
| ⇧↩ or \\ | Select Parent |
| ⇥ | Select Next Sibling |
| ⇧⇥ | Select Previous Sibling |
| 1–9, 0 | Set Opacity (10–90%, 100%; type two digits for other values) |
| Arrow keys | Nudge by the small nudge (<kbd>⇧</kbd> for the big one), 1 px and 10 px unless changed in Settings |

### Object

| Keys | Action |
|---|---|
| ⌥⌘G | Frame Selection |
| ⌘G | Group Selection |
| ⇧⌘G | Ungroup |
| ⇧A | Add Auto Layout |
| ⌥⌘K | Create Component; on a main component, Convert to Frame |
| — | Create Component Set (context menu; <kbd>⇧</kbd><kbd>⌘</kbd><kbd>K</kbd> is Place Image) |
| ⌥⌘M (also ⌃⌘M on macOS) | Use as Mask |
| ⌥⌘B | Detach Instance |
| ⌥⇧R | Replace Inside Instance |
| ⌘R | Rename Selection |
| ⌘] | Bring Forward |
| ] | Bring to Front |
| ⌘[ | Send Backward |
| [ | Send to Back |
| ⇧H | Flip Horizontal |
| ⇧V | Flip Vertical |
| ⇧⌘H | Toggle Visibility |
| ⇧⌘L | Toggle Lock |
| ⌥⇧U | Union Selection |
| ⌥⇧S | Subtract Selection |
| ⌥⇧I | Intersect Selection |
| ⌥⇧E | Exclude Selection |
| ⌥⇧F | Flatten |

### Arrange

| Keys | Action |
|---|---|
| ⌥A | Align Left |
| ⌥H | Align Horizontal Centers |
| ⌥D | Align Right |
| ⌥W | Align Top |
| ⌥V | Align Vertical Centers |
| ⌥S | Align Bottom |
| ⌃⌥H | Distribute Horizontal Spacing |
| ⌃⌥V | Distribute Vertical Spacing |
| ⌃⌥T | Tidy Up |
| ⌥⇧A | Remove Auto Layout (every selected frame) |

### Vector Edit Mode

| Keys | Action |
|---|---|
| X | Cut tool: click a segment or a point to cut the path there |
| ⌘J | Join the two selected end points (outside vector edit mode it shows or hides the AI chat) |
| ⌥+Drag | Duplicate the dragged points or segments |
| ⌘+Double-click a segment | Straighten the segment |
| ⌘+Drag a segment | Bend the segment (<kbd>⌘</kbd><kbd>⌥</kbd> keeps the neighbouring handles) |
| Drag the box around selected points | Scale them (<kbd>⇧</kbd> proportional, <kbd>⌥</kbd> from the centre), or rotate from outside a corner (<kbd>⇧</kbd> 15° steps) |
| Double-click a point | Switch the point between smooth and corner |
| Arrow keys | Nudge the selected points by the small nudge (<kbd>⇧</kbd> for the big one) |
| Escape | Put the cut tool down, or leave vector edit mode |

### Text

| Keys | Action |
|---|---|
| ⌘B | Bold |
| ⌘I | Italic |
| ⌘U | Underline |

### Canvas Interaction

| Keys | Action |
|---|---|
| Click | Select node |
| Shift+Click | Add/remove from selection |
| Alt+Drag | Duplicate and move |
| Shift+Drag (draw) | Constrain to square/circle |
| Shift+Drag (resize) | Maintain aspect ratio |
| Shift+Drag (rotate) | Snap to 15° |
| Middle mouse drag | Pan |
| Scroll | Pan |
| Ctrl+Scroll / Pinch | Zoom |
| Double-click text | Edit text inline |
| Drag onto frame | Reparent into frame |
| Escape | Deselect / Cancel |
