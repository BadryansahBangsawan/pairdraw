---
title: Selection & Manipulation
description: Selecting, moving, resizing, rotating, duplicating, and organizing nodes in Pairdraw.
---

# Selection & Manipulation

Select objects to move, resize, rotate, duplicate, and organize them on the canvas.

## Selecting

- **Click** a node to select it (deselects everything else). A click inside a top-level frame selects that frame's direct child, such as a nested frame or a group, rather than the deepest layer; click a top-level frame by its title, anywhere when it is empty, or by its gaps and padding when it has auto layout
- **Double-click** to go one level deeper, or click again inside a selected frame, component, or instance
- <kbd>⌘</kbd> + click (<kbd>Ctrl</kbd> + click on Windows and Linux) selects the deepest layer under the cursor
- <kbd>Shift</kbd> + click to add or remove a node from the current selection
- **Double-click a frame's or component's name** above it on the canvas to rename it in place
- **Marquee drag** — drag on empty canvas to draw a selection rectangle; intersecting nodes are selected on release. Started inside a top-level frame without auto layout or a section, it selects that container's layers; from the page, a frame or section that holds layers is selected only when fully enclosed
- <kbd>⌘</kbd> + drag (<kbd>Ctrl</kbd> + drag on Windows and Linux) draws a marquee that selects the deepest nested layers it touches
- <kbd>⌘</kbd><kbd>A</kbd> — select all nodes on the current page
- <kbd>Enter</kbd> — select the children of the selected layers; on a vector it edits the path and on text it edits the text
- <kbd>Shift</kbd> + <kbd>Enter</kbd> or <kbd>\\</kbd> — select the parent of the selected layers
- <kbd>Tab</kbd> / <kbd>Shift</kbd> + <kbd>Tab</kbd> — select the next or previous sibling, going down or up the layers panel and wrapping at the ends
- **Click empty canvas** — deselect all

## Moving

- **Drag** a selected node to move it (all selected nodes move together)
- **Arrow keys** — nudge selected nodes by the small nudge, 1 px unless changed
- <kbd>Shift</kbd> + arrow keys — nudge by the big nudge, 10 px unless changed

Set both distances under **Settings → Canvas → Arrow keys**.

## Resizing

Selected nodes show 8 resize handles (4 corners + 4 edge midpoints). Drag any handle to resize.

- <kbd>Shift</kbd> + drag a corner handle to constrain proportions

## Scale Tool

Press <kbd>K</kbd>, or pick **Scale** from the Move tool's menu in the dock, to scale layers with everything in them: text sizes, strokes, effects, corner radii, and auto layout spacing grow and shrink with the layer.

While the Scale tool is on, the properties panel shows the selection's width and height, a scale factor, and an anchor grid. Typing a width or height scales the selection proportionally to it; the factor takes `2`, `2x`, or `200%`. The anchor grid picks the point that stays in place. Each scale is one undo step.

## Moving into and out of frames

A dragged node lands in the frame under the cursor when you release it, and leaves its frame when you drop it outside.

- <kbd>Shift</kbd> + drag — lock the move to one axis
- Hold <kbd>Space</kbd> while dragging — keep the nodes in their current parents
- <kbd>⌃</kbd> + drag (<kbd>Ctrl</kbd> + drag on Windows and Linux) — turn off snapping; dropped into an auto-layout frame, the node is positioned absolutely

## Rotating

Hover just outside a corner handle to see the rotation cursor. Drag to rotate.

- <kbd>Shift</kbd> + drag snaps rotation to 15° increments

## Duplicating

- <kbd>Alt</kbd> + drag (<kbd>⌥</kbd> + drag on Mac) — duplicate the selected node and move the copy
- <kbd>⌘</kbd><kbd>D</kbd> — duplicate in place; a lone top-level frame's copy, on the page or in a section, goes into the first free space to its right

Duplicates keep their names. Duplicating a main component this way creates an instance of it.

## Pasting

<kbd>⌘</kbd><kbd>V</kbd> keeps the copied position. Pasted into a selected frame, nodes keep their offset from the frame they were copied from, and are centered along any axis where they don't fit; nodes that would land out of view are centered in it. Use **Paste here** in the [context menu](./context-menu) to paste at the cursor.

## Deleting

Press <kbd>Backspace</kbd> or <kbd>Delete</kbd> to remove all selected nodes.

## Z-Order

Change the stacking order of nodes within their parent:

- **]** — bring to front (top of sibling list)
- **[** — send to back (bottom of sibling list)

## Visibility & Lock

- <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> — toggle visibility. Hidden nodes don't render but stay in the layers panel.
- <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> — toggle lock. Locked nodes can't be selected or moved on canvas.

## Move to Page

Move selected nodes to a different page via the [context menu](./context-menu). The nodes are reparented under the target page's canvas.

## Editing several layers

With several layers selected, the properties panel shows what they have in common and reads **Mixed** where they differ; an edit changes all of them in one undo step.

- When the layers form one row or column, **Spacing** shows the gap between them; typing a value spaces them evenly from the first layer.
- **Selection colors** lists the colors used in the selection. Changing one recolors it everywhere it is used in the selection.

With several layers selected, a bar at the selection has buttons to align them and **Tidy up**.

## Sections

A section takes in the sibling nodes it fully covers when you draw it, move it, or resize it over them.

## Keyboard Shortcuts

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Select all | <kbd>⌘</kbd><kbd>A</kbd> | <kbd>Ctrl</kbd> + <kbd>A</kbd> |
| Duplicate | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Duplicate + move | <kbd>⌥</kbd> + drag | <kbd>Alt</kbd> + drag |
| Scale tool | <kbd>K</kbd> | <kbd>K</kbd> |
| Move along one axis | <kbd>⇧</kbd> + drag | <kbd>Shift</kbd> + drag |
| Keep current parent | <kbd>Space</kbd> while dragging | <kbd>Space</kbd> while dragging |
| Move without snapping | <kbd>⌃</kbd> + drag | <kbd>Ctrl</kbd> + drag |
| Delete | <kbd>⌫</kbd> / Delete | <kbd>Backspace</kbd> / Delete |
| Nudge 1 px | <kbd>Arrow keys</kbd> | Arrow keys |
| Nudge 10 px | <kbd>⇧</kbd> + Arrow keys | <kbd>Shift</kbd> + <kbd>Arrow</kbd> keys |
| Bring to front | ] | ] |
| Send to back | [ | [ |
| Toggle visibility | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Toggle lock | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

## Tips

- Use the [Layers & Pages](./layers-and-pages) panel to see and reorder nodes when they overlap.
- See [Context Menu](./context-menu) for additional actions like grouping and component creation.
