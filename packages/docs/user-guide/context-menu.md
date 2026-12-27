---
title: Context Menu
description: Right-click context menu actions in Pairdraw — clipboard, order, grouping, components, and more.
---

# Context Menu

Right-click on the canvas or on a layer in the Layers list to open the context menu. If you right-click on a node, it is selected first. Actions that need a selection are disabled when nothing is selected.

## Copy/Paste as

The **Copy/Paste as** submenu offers other clipboard formats and ways to paste:

| Action | Shortcut (Mac) | Shortcut (Win/Linux) |
|--------|----------------|----------------------|
| Copy as text | — | — |
| Copy as SVG | — | — |
| Copy as PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Copy as JSX | — | — |
| Copy as HTML | — | — |
| Copy node ID | — | — |
| Copy XPath | — | — |
| Copy properties | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Paste properties | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>V</kbd> |
| Paste to replace | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>R</kbd> |
| Paste as code | — | — |
| Paste as text | — | — |

- **Copy as PNG** — renders at 2× and places the image on the system clipboard

## Clipboard Actions

| Action | Shortcut (Mac) | Shortcut (Win/Linux) |
|--------|----------------|----------------------|
| Copy | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Cut | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Paste here | — | — |
| Duplicate | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Delete | ⌫ | <kbd>Backspace</kbd> / Delete |

**Paste here** pastes at the pointer, centered on it.

## Copy and Paste Properties

Both are in the **Copy/Paste as** submenu.

- **Copy properties** puts the selected layer on the system clipboard.
- **Paste properties** applies the look of the copied layer to every selected layer.

## Note for agent

**Note for agent** (<kbd>C</kbd>) starts a note on the selection. See [Comments](./comments).

## Order

The **Order** submenu moves the selected nodes within their parent.

| Action | Shortcut (Mac) | Shortcut (Win/Linux) |
|--------|----------------|----------------------|
| Bring forward | <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Ctrl</kbd> + <kbd>]</kbd> |
| Bring to front | ] | ] |
| Send backward | <kbd>⌘</kbd><kbd>[</kbd> | <kbd>Ctrl</kbd> + <kbd>[</kbd> |
| Send to back | [ | [ |

## Grouping

| Action | Shortcut (Mac) | Shortcut (Win/Linux) |
|--------|----------------|----------------------|
| Group selection | <kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Frame selection | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>G</kbd> |
| Ungroup | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Add auto layout | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

- **Ungroup** appears when a single group is selected
- **Add auto layout** wraps the selection in a new [auto layout](./auto-layout) frame

## Component Actions

Component actions are displayed in purple to match the component color theme.

| Action | Shortcut (Mac) | Shortcut (Win/Linux) | Available on |
|--------|----------------|----------------------|--------------|
| Create component | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd> | A selection other than a single component |
| Combine as variants | — | — | Selected components |
| Create instance | — | — | A single component |
| Go to main component | — | — | Instances |
| Push changes to main component | — | — | Instances with changes |
| Reset all changes | — | — | Instances with changes |
| Detach instance | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>B</kbd> | Instances |

See [Components](./components) for details on the component workflow.

## Visibility & Lock

| Action | Shortcut (Mac) | Shortcut (Win/Linux) |
|--------|----------------|----------------------|
| Hide / Show | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Lock / Unlock | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

The label toggles based on the node's current state (e.g., "Hide" for a visible node, "Show" for a hidden one).

## Move to Page

The **Move to page** submenu lists all pages except the current one. It appears when the document has more than one page. Select a page to move the selected nodes to it.

## More items

These appear when they fit the selection:

- **Crop image** — on a layer whose image can be cropped
- **Auto arrange** — Spread Apart, Spread and Compact, Pack into Rows, and flow, tree, radial, and network layouts
- **Add link**, **Edit link**, **Open link**, **Remove link** — on text
- **Convert to vector** — on an image fill
- **AI image** — **Remove background**, **Replace background**, **Generate image fill**
- **More actions** — **Use as mask**, **Flatten**, **Outline text**, **Outline stroke**, **Flip horizontal**, **Flip vertical**

Right-clicking a selected guide offers **Remove guide**.

## Tips

- Right-clicking empty canvas gives you access to **Paste here** — useful for placing content at a specific location.
- Component actions only appear when relevant (e.g., "Create instance" only for component nodes).
- The context menu shows the keys of its commands — it's a good way to discover shortcuts you don't know yet.
