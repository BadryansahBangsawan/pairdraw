---
title: Auto Layout
description: Flex and grid layout in Pairdraw — direction, gap, padding, alignment, child sizing, and CSS Grid tracks.
play: auto-layout
---

# Auto Layout

Auto layout positions children automatically within a frame. It supports two modes: **flex** (horizontal/vertical flow) and **grid** (rows and columns with track sizing).

<PlayCanvas />

## Enabling Auto Layout

- Select a frame and press <kbd>⇧</kbd><kbd>A</kbd> (<kbd>Shift</kbd> + <kbd>A</kbd>) to toggle auto layout on or off
- Select loose nodes (without a parent frame) and press <kbd>⇧</kbd><kbd>A</kbd> to wrap them in a new auto-layout frame

When wrapping a selection, nodes are sorted by visual position: left-to-right for horizontal layout, top-to-bottom for vertical.

## Layout Direction

Choose how children are arranged with **Flow** in the Layout section, and turn wrapping on with **Wrap layout** in **Layout details**:

- **Horizontal** — children flow left to right
- **Vertical** — children flow top to bottom
- **Wrap** — children wrap to the next row/column when they run out of space

## Spacing

### Gap

The space between adjacent children. Set a single value that applies between all children.

### Padding

The space between the frame edge and its children. Set a uniform value for all sides, or expand to set each side independently (top, right, bottom, left).

## Alignment

### Justify (main axis)

Controls how children are distributed along the layout direction. Set it with the **Alignment** grid in **Layout details**:

- **Start** — children pack to the beginning
- **Center** — children are centered
- **End** — children pack to the end
- **Space between** — children spread with equal space between them; choose **Auto** from the gap field's menu
- **Space around** — each child gets an equal share of the free space, half on each side, on top of the gap; choose it from the gap field's menu

### Align (cross axis)

The same grid controls how children are positioned perpendicular to the layout direction:

- **Start** — children align to the start
- **Center** — children are centered
- **End** — children align to the end

To stretch a child across the cross axis, set its size on that axis to **Fill**.

## Child Sizing

Each child in an auto-layout frame can have its own sizing mode:

- **Fixed** — uses the child's explicit width/height
- **Fill** — stretches to fill available space in the parent
- **Hug** — shrinks to fit the child's content

## Include Strokes in Layout

By default an auto layout frame lays its content out as if no layer had a stroke, as Figma does. Turn on **Include strokes in layout** in **Layout details** to make room for strokes: the frame's own stroke pushes its content inward, and the outside strokes of its children take up space between them.

A fixed auto-layout frame is never smaller than the room its padding takes, plus the inside strokes it counts when **Include strokes in layout** is on. Setting it smaller grows it to that room, as Figma does. A frame saved smaller than its padding before this change keeps its saved size when the file opens, and grows to its padding on the next edit.

## Drag Reordering

Within an auto-layout frame, drag a child to reorder it among its siblings. A visual insertion indicator shows where the child will be dropped. Dragging a node from elsewhere into an auto-layout frame inserts it the same way; in a wrapping frame, it goes into the line under the cursor. Drawing inside an auto-layout frame adds the new node to the end of its flow.

Hold <kbd>⌃</kbd> (<kbd>Ctrl</kbd> on Windows and Linux) while dragging to ignore auto layout: the node is dropped where you release it as an absolute-positioned child.

## Properties Panel

When an auto-layout frame is selected, the Layout section in the properties panel shows the flow and a picture of the padding and gap. **Layout details** holds size limits, alignment, gap, padding, wrapping, and grid tracks; turn it on in the panel's **⋯** menu if it is not shown.

## On-canvas Handles

Select a single flex frame and the canvas shows its padding and gap handles, as Figma does. Hover a padding area or the space between two children to tint it; double-click a tinted value to edit it.

- Drag a padding area to change that side. Hold <kbd>⇧</kbd> (<kbd>Shift</kbd>) to move the value in steps of 10. Hold <kbd>⌥</kbd> (<kbd>Alt</kbd>) to change the opposite side on the same axis, or <kbd>⌥</kbd><kbd>⇧</kbd> (<kbd>Alt</kbd> + <kbd>Shift</kbd>) to change all four.
- Drag the gap between children to change **Item spacing**. With **Wrap** on, the space between wrapped lines edits **Counter axis spacing**.
- Hold <kbd>⇧</kbd> while dragging a gap to move it in the same steps.
- Handles hide when a value is zero, when the gap is **Space between**, and on generated frames. An instance can edit its own padding and spacing, recorded as an instance override. A drag previews on the canvas and commits as one undo step.

## Keyboard Shortcuts

| Action             | Mac                      | Windows / Linux                 |
| ------------------ | ------------------------ | ------------------------------- |
| Toggle auto layout | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

## CSS Grid

Grid layout arranges children in rows and columns with explicit track sizing.

### Enabling Grid

Select a frame and choose **Grid layout** in the Layout section's **Flow** control to switch from flex to grid.

### Track Sizing

Define column and row tracks with three sizing modes:

- **Fill (fr)** — fractional unit, divides available space proportionally
- **Fixed (px)** — fixed pixel size
- **Auto** — sizes to fit content

Example: three columns of `1fr 200px 1fr` creates a layout with a fixed center column and flexible sides.

Set a grid frame to **Hug** to size it to its tracks and gaps. On a hugged axis a fractional (`fr`) track takes its content's size instead of sharing space, and the frame's minimum and maximum still apply.

### Grid Gaps

Set separate horizontal (column) and vertical (row) gaps between cells.

### Child Positioning

Children are placed into grid cells automatically in row order. You can override placement with column/row start and span values in the child's layout properties.

### JSX and Tailwind Export

Grid layouts export to JSX with Tailwind classes: `grid grid-cols-3`, `gap-x-4 gap-y-2`, `col-start-2 row-span-2`.

## Tips

- Auto layout recomputes immediately after creation, so the selection bounds update right away.
- Nest auto-layout frames for complex responsive layouts (e.g., a vertical frame containing horizontal rows).
- Use "Fill" sizing to make a child take up remaining space, like a flex-grow: 1 in CSS.
- Use grid for dashboard layouts, galleries, and forms — anything with a two-dimensional structure.
- See [Drawing Shapes](./drawing-shapes) for creating the frames that auto layout applies to.
- See [Components](./components) for using auto layout within reusable components.
