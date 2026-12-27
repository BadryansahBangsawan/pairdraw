---
title: Layers & Pages
description: Layers, pages, the properties panel, code, and recovery in Pairdraw.
---

# Layers & Pages

The panel on the left holds the document's pages, layers, and assets; the panel on the right holds the properties of what you select. Both float over the canvas and fold away; see [Side Panels](./canvas-navigation#side-panels).

## Layers Panel

The layers panel on the left displays the document hierarchy as a tree. Its search field finds layers and [components](./components) by name.

### Tree View

Nodes are shown in a collapsible tree. Click the chevron next to a frame, group, or component to expand or collapse its children.

### Drag Reorder

Drag layers to reorder them. Nodes higher in the list render on top.

### Visibility Toggle

Click the eye icon next to any layer to hide or show it on the canvas. Hidden nodes remain in the tree.

### Rename

Double-click a layer name to rename it inline. Press <kbd>Enter</kbd> or click away to commit, <kbd>Escape</kbd> to cancel.

### Selection Sync

Clicking a layer in the panel selects the corresponding node on the canvas, and vice versa.

### Find Layers

Press <kbd>⌘</kbd><kbd>F</kbd> (<kbd>Ctrl</kbd> + <kbd>F</kbd>), or choose **Edit → Find Layers…** to search the shown page's layers by name. Picking a result selects that layer and brings it into view.

## Pages

The pages stand above the layers.

- **Switch page** — click a page to make it active. The canvas switches to that page and restores its viewport position.
- **Add page** — click the add button to create a new page
- **Delete page** — remove the current page
- **Rename page** — double-click the page name for inline editing. Pressing <kbd>Enter</kbd> or <kbd>Escape</kbd>, or clicking away, commits the rename.

Each page has its own canvas and viewport state.

## Documents and Recovery

A new design is kept as a draft on this computer while you work on it: each change is written shortly after you make it, so closing its tab asks nothing. **Drafts** on [Home](./home) lists them; open one to continue it, or pick **Delete draft** from its menu to remove it for good. Saving a draft to a file takes it out of Drafts.

A document that has a file saves its changes automatically; turn that off with **Save changes automatically** in **Settings → Files and recovery** or with **File → Autosave**.

**Keep a recovery copy of unsaved work**, on the same page, controls drafts and recovery copies. With it on, unsaved documents can be brought back even after their tabs close or the app stops: Pairdraw offers them the next time it starts, and you choose which to reopen and which to discard.

A file you opened also keeps a backup of changes it has not been saved with yet. The next time that file opens, **Recovered changes** offers **Save** to write them into the file, **Save As…** to save them as a new file, or **Don’t Save** to keep the file as it is and drop the backup. When another program changes a file you have open, Pairdraw asks whether to keep your version or load the one on disk.

Turning recovery off stops these copies and removes the ones of open documents. Recovery lives on this computer only; it does not replace saving a file or a backup.

## Properties Panel

The properties panel follows the selection. Its sections are:

- **Appearance** — opacity, corner radius (with independent corner toggle), visibility
- **Fill** — solid color, gradients (linear, radial, angular, diamond, mesh), image fills, variable bindings
- **Stroke** — color, width, cap, join, dash pattern
- **Effects** — drop shadow, inner shadow, layer blur, background blur, foreground blur
- **Typography** — font family, size, weight, B/I/U/S formatting buttons (visible for text nodes)
- **Layout** — [auto layout](./auto-layout) controls (visible for auto-layout frames)
- **Export** — scale, format, and export button (see [Exporting](./exporting))

With nothing selected, it shows the page: its background, the document's variables and components, the **Design rules** agents follow, and the [**Design check**](./checking-designs).

The bar at the selection holds what you change most, such as fill, text, and spacing, and for several layers their alignment and **Tidy up**.

## Code

Choose **Code** in the dock to read the selection as code: CSS, Tailwind, design JSX, or HTML, or a Vue or React component styled with CSS or Tailwind. **Values in use** lists its colors and fonts, and **Copy for an agent** copies what an agent needs to build it. The code is for reading and copying; change the design on the canvas.

## Keyboard Shortcuts

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Layers panel | <kbd>⌥</kbd><kbd>1</kbd> | <kbd>Alt</kbd> + <kbd>1</kbd> |
| Properties panel | <kbd>⌥</kbd><kbd>2</kbd> | <kbd>Alt</kbd> + <kbd>2</kbd> |
| Find layers | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd> + <kbd>F</kbd> |

## Tips

- Use the layers panel to find overlapping nodes that are hard to click on the canvas.
- The [context menu](./context-menu) provides additional actions for selected nodes.
- See [Selection & Manipulation](./selection-and-manipulation) for z-order shortcuts (]/[) and visibility/lock toggles.
