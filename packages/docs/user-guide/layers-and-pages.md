---
title: Layers & Pages
description: Managing layers, pages, and the properties panel in Pairdraw.
---

# Layers & Pages

The canvas fills the window, with floating parts over it. The left panel has the tabs **Layers**, **Assets**, **Variables**, and **Agents**, the properties panel is on the right, and the tools sit in a dock at the bottom. Both panels can be folded away and dragged to another width. See [Side Panels](./canvas-navigation#side-panels).

## Layers Panel

The **Layers** tab displays the document hierarchy as a tree.

### Tree View

Nodes are shown in a collapsible tree. Click the chevron next to a frame, group, or component to expand or collapse its children.

### Drag Reorder

Drag layers to reorder them. Nodes higher in the list render on top.

### Visibility Toggle

Click the eye icon on a layer to hide or show it on the canvas. Hidden nodes remain in the tree. The lock button beside it locks or unlocks the layer.

### Rename

Double-click a layer name to rename it inline. Press <kbd>Enter</kbd> or click away to commit, <kbd>Escape</kbd> to cancel.

### Selection Sync

Clicking a layer in the panel selects the corresponding node on the canvas, and vice versa. <kbd>Shift</kbd>-click selects a range.

### Find Layers

Press <kbd>⌘</kbd><kbd>F</kbd> (<kbd>Ctrl</kbd> + <kbd>F</kbd>), choose **Edit → Find Layers…**, or click the **Search layers** button to search the shown page's layers by name. Picking a result selects that layer and brings it into view.

## Pages Panel

The **Pages** list on the **Layers** tab shows all pages in the document. It can be folded, and you can drag its edge to resize it.

- **Switch page** — click a page to show it on the canvas
- **Add page** — click the **+** button
- **Delete page** — right-click a page and choose **Delete**; a document keeps at least one page
- **Rename page** — double-click the page name, or right-click it and choose **Rename**
- **Reorder pages** — drag a page up or down

A page named with dashes is drawn as a divider line.

## Documents and Recovery

See [Home](./home) for opening, creating, and managing files.

A new design is kept as a draft on this computer while it has no file, so closing its tab asks nothing. Home lists drafts; open one to continue it, or pick **Delete draft** to remove it.

In **Settings → Files and recovery**, **Keep a recovery copy of unsaved work** controls drafts and recovery copies. When Pairdraw offers **Recover unsaved work**, you can restore a document or discard its recovery copy.

A file you opened also keeps a backup of changes it has not been saved with yet. The next time that file opens, **Recovered changes** offers **Save** to write them into the file, **Save As…** to save them as a new file, or **Don’t Save** to keep the file as it is and drop the backup. Closing the dialog keeps the backup for the next time.

Recovery stays on this computer; it is not a replacement for saving a file or making a backup.

## Properties Panel

The properties panel on the right shows the properties of the selection. Double-click the name at its top to rename the layer. The dock at the bottom switches between **Design**, **Prototype**, and **Code**.

### Design Tab

Shows the properties of the selected node(s), organized in sections such as:

- **Size** and **Place** — dimensions, position, and rotation
- **Layout** — [auto layout](./auto-layout) controls
- **Font** — family, size, weight, and spacing (visible for text)
- **Fill** — solid color, gradients, mesh, image fills, variable bindings
- **Stroke** — color, width, cap, join, dashes
- **Effects** — drop shadow, inner shadow, layer blur, background blur, foreground blur
- **Appearance** — opacity and blend mode
- **Export** — see [Exporting](./exporting)

Sections that are not in use stay hidden until you add them from the panel's **…** menu.

When no nodes are selected, the panel shows page-level properties including the canvas background color.

For the design check, see [Checking Designs](./checking-designs).

### Code Tab

Displays the selection as code. Switch between **CSS**, **Tailwind**, **JSX**, and **HTML**; **Vue** and **React** are in the **…** menu.

## Keyboard Shortcuts

| Action | Mac | Windows / Linux |
|--------|-----|-----------------|
| Find layers | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd> + <kbd>F</kbd> |
| Layers panel | <kbd>⌥</kbd><kbd>1</kbd> | <kbd>Alt</kbd> + <kbd>1</kbd> |
| Properties panel | <kbd>⌥</kbd><kbd>2</kbd> | <kbd>Alt</kbd> + <kbd>2</kbd> |

## Tips

- Use the layers panel to find overlapping nodes that are hard to click on the canvas.
- The [context menu](./context-menu) provides additional actions for selected nodes.
- See [Selection & Manipulation](./selection-and-manipulation) for z-order shortcuts (]/[) and visibility/lock toggles.
