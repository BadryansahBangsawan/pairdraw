---
title: Canvas Navigation
description: Panning, zooming, ruler guides, snapping, and distance measurements in Pairdraw.
---

# Canvas Navigation

The canvas is your infinite workspace. You can pan and zoom freely to navigate your design.

## Panning

Move the visible area of the canvas without affecting any objects.

- <kbd>Space</kbd> + drag — hold Space and drag anywhere on the canvas
- **Middle mouse drag** — press and drag the middle mouse button
- **Two-finger trackpad** — swipe with two fingers on a trackpad
- <kbd>Shift</kbd> + mouse wheel — pan horizontally

## Hand Tool

Press <kbd>H</kbd> to activate the hand tool for continuous panning. Any drag on the canvas pans the viewport without needing to hold Space. Switch to another tool (e.g., **V** for Move) to deactivate.

## Zooming

Zoom in and out centered on your cursor position.

- <kbd>Ctrl</kbd> + scroll (or <kbd>⌘</kbd> + scroll on Mac) — scroll up to zoom in, scroll down to zoom out
- **Pinch gesture** — pinch on a trackpad to zoom in/out
- **Keyboard shortcuts** — see table below
- **Zoom control** — the zoom level at the bottom right has zoom in and out buttons and a menu

For a mouse, turn on **Scroll wheel zooms without ⌘/Ctrl** in **Settings → Canvas → Zoom** to zoom with the wheel alone; <kbd>Shift</kbd> + wheel still pans sideways. **Reverse direction** swaps which way the wheel zooms.

## Zoom Tool

Hold <kbd>Z</kbd> and click to zoom in on the pointer, or <kbd>Option</kbd>/<kbd>Alt</kbd> + click to zoom out; drag to zoom to the area you frame. Releasing <kbd>Z</kbd> brings back the tool you had. A quick tap of <kbd>Z</kbd> keeps the zoom tool on.

## Keyboard Shortcuts

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Pan | <kbd>Space</kbd> + drag | <kbd>Space</kbd> + drag |
| Hand tool | <kbd>H</kbd> | <kbd>H</kbd> |
| Zoom tool | <kbd>Z</kbd> | <kbd>Z</kbd> |
| Zoom in | <kbd>⌘</kbd><kbd>=</kbd> or <kbd>⇧</kbd><kbd>=</kbd> | <kbd>Ctrl</kbd> + <kbd>=</kbd> or <kbd>Shift</kbd> + <kbd>=</kbd> |
| Zoom out | <kbd>⌘</kbd><kbd>-</kbd> or <kbd>-</kbd> | <kbd>Ctrl</kbd> + <kbd>-</kbd> or <kbd>-</kbd> |
| Zoom to 100% | <kbd>⇧</kbd><kbd>0</kbd> or <kbd>⌘</kbd><kbd>0</kbd> | <kbd>Shift</kbd> + <kbd>0</kbd> or <kbd>Ctrl</kbd> + <kbd>0</kbd> |
| Zoom to fit | <kbd>⇧</kbd><kbd>1</kbd> or <kbd>⌘</kbd><kbd>1</kbd> | <kbd>Shift</kbd> + <kbd>1</kbd> or <kbd>Ctrl</kbd> + <kbd>1</kbd> |
| Zoom to selection | <kbd>⇧</kbd><kbd>2</kbd> or <kbd>⌘</kbd><kbd>2</kbd> | <kbd>Shift</kbd> + <kbd>2</kbd> or <kbd>Ctrl</kbd> + <kbd>2</kbd> |
| Zoom to next / previous frame | <kbd>N</kbd> / <kbd>⇧</kbd><kbd>N</kbd> | <kbd>N</kbd> / <kbd>Shift</kbd> + <kbd>N</kbd> |
| Next / previous page | <kbd>Page Down</kbd> / <kbd>Page Up</kbd> | <kbd>Page Down</kbd> / <kbd>Page Up</kbd> |
| Pixel grid | <kbd>⇧</kbd><kbd>'</kbd> | <kbd>Shift</kbd> + <kbd>'</kbd> |
| Snap to pixel grid | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>'</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>'</kbd> |
| Rulers | <kbd>⇧</kbd><kbd>R</kbd> | <kbd>Shift</kbd> + <kbd>R</kbd> |

## Frames and Pages

<kbd>N</kbd> selects the next top-level frame on the page and zooms to it; <kbd>Shift</kbd> + <kbd>N</kbd> goes back. Frames inside sections count, hidden ones do not, and the order runs left to right, then top to bottom, wrapping at the ends. With a layer inside a frame selected, the step starts from that frame.

<kbd>Page Down</kbd> and <kbd>Page Up</kbd> open the next and previous page in the Pages list's order.

## Pixel Grid

Zoomed in far enough that each document pixel covers eight screen pixels (800% on a standard display, 400% on a Retina one), the canvas shows a line at every pixel. Turn it off or on with **View → Pixel grid**, <kbd>Shift</kbd> + <kbd>'</kbd>, or **Show the pixel grid when zoomed in** in **Settings → Canvas**.

## Side Panels

The left panel has the tabs **Layers**, **Assets**, **Variables**, and **Agents**. The properties panel is on the right. The tools sit in a dock at the bottom of the canvas, **Search or run** is at the bottom left, and the zoom is at the bottom right.

The panels can be folded away and dragged to another width. <kbd>⌥</kbd><kbd>1</kbd> (<kbd>Alt</kbd> + <kbd>1</kbd>) shows or hides the layers panel, <kbd>⌥</kbd><kbd>2</kbd> (<kbd>Alt</kbd> + <kbd>2</kbd>) the properties panel, and <kbd>⌘</kbd><kbd>\\</kbd> (<kbd>Ctrl</kbd> + <kbd>\\</kbd>) hides the whole interface. In a narrow window, the panels become buttons and open over the canvas.

## Ruler Guides

Rulers are hidden until you turn them on with **View → Rulers** or <kbd>Shift</kbd> + <kbd>R</kbd>. Then drag from the top ruler for a horizontal guide or the left ruler for a vertical guide. Drop onto the page for a canvas guide, or onto a frame for a guide in that frame's coordinates.

- Click a guide to select it; drag it to reposition it or transfer it between the page and a frame.
- Hold <kbd>Option</kbd> / <kbd>Alt</kbd> while dragging an existing guide to duplicate it.
- Drag a guide back onto a ruler to remove it, press <kbd>Delete</kbd> with it selected, or use its context menu's **Remove guide** action.

## Snapping

In **Settings → Canvas → Snapping**, turn **Snap to other layers**, **Snap points to other points in a path**, and **Snap to whole pixels** on or off independently. Turn on **Also allow half pixels** to let the pixel snap land on half pixels as well.

A moved layer also snaps to equal spacing between its neighbors.

Hold <kbd>Control</kbd> during a layer drag to pause snapping, including on macOS where this is Control, not Command.

## Distance Measurements

Select a layer, hold <kbd>Option</kbd> on macOS or <kbd>Alt</kbd> on Windows/Linux, and hover another layer to see temporary distance measurements. Releasing the modifier clears them; it does not add guides or change the document.

## Command Palette

Press <kbd>⌘</kbd><kbd>K</kbd> on macOS or <kbd>Ctrl</kbd> + <kbd>K</kbd> on Windows/Linux, or click **Search or run** at the bottom left, to search commands and layers. Select a result to run it.

The search also moves between pages. It lists the pages you visited recently, **Go to page…** opens a list of every page, and typing a page name finds it too.

With a layer selected, you can type a value in place, such as "round the corners, 20".

## Tips

- Zooming always targets the cursor position, so point at what you want to see closer.
- The hand tool is useful when you need to pan frequently — it stays active until you switch tools.
- See [Selection & Manipulation](./selection-and-manipulation) for how to work with objects on the canvas.
