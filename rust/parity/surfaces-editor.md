# Lane INV-A: native vs Vue inventory (canvas, shell surfaces, keyboard, drop, window events)

Read-only, by code reading; nothing was built or run. Path shorthands: `ui/` = `rust/desktop/ui/`, `sh/` = `rust/desktop/src/shell/`, `ds/` = `rust/desktop/src/`, `ci.rs` = `rust/shared/core-editor/src/canvas_input.rs`, `cv/` = `packages/vue/src/canvas/`. "[inferred]" marks what was concluded, not seen. "-" size = present.

**Rows: 42 present, 10 partial, 63 missing** (115 total). A present row often groups several controls.

## The 15 most noticeable gaps

1. Double-click on the canvas does nothing: no entering a frame or group, no re-editing text, no label rename, no vector edit, no crop.
2. Text being edited takes no mouse: a click on it ends the edit; no caret placement, drag-select, word or all select.
3. Files cannot be dragged from the OS onto the window or canvas (documents, images, SVG, fonts, token files).
4. Moving a layer on the canvas never reparents it into or out of a frame and never reorders inside auto layout.
5. No on-canvas handles except resize and rotate: corner radius and shape, auto layout padding and gap, gradient, image crop, line ends.
6. No vector edit mode (points, segments, cut, join, bend).
7. Alt-drag duplicate, Alt distance measurement and ruler guides (create, drag, delete) are absent.
8. Keys that do nothing: Enter, Tab / Shift+Tab sibling, select parent, digits for opacity; select children / parent / sibling commands are not runnable at all.
9. No tooltips anywhere (searched the shell, panels, zoom and comment UI files), so icon buttons have no name or shortcut hint.
10. Prototype preview reacts to clicks only: no hover, press, drag, delay, key triggers, no scroll, no animation; it is a modal card, not the canvas stage.
11. Home: Drafts and Design systems tabs are disabled; no multi-select, no right-click menu, no "Save as" on a file.
12. Comments: pins cannot be dragged, no region drawing, choosing a thread does not go to it, no "only mine / this page" filters, single-line input.
13. Zoom settings (speed, wheel zoom, invert) are saved and shown but never applied.
14. Pasting a screenshot or image from the OS clipboard does nothing.
15. No missing-font banner and no Replace fonts dialog.

## Canvas: pointer, handles, text

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Draw shapes, frame, section, slice, line, star, text | cv/useCanvasInput.ts | ci.rs:909 | - | - |
| Move with snap guides, Shift axis lock | packages/vue/src/shared/input/move/drag.ts | ci.rs:11 | - | - |
| Resize (Shift, Alt) and rotate | packages/vue/src/shared/input/select.ts:87 | ci.rs:1497 | - | - |
| Marquee, deep select | cv/useCanvasInput.ts | ci.rs:19 | - | - |
| Pan (hand, middle button, Space), wheel, pinch | cv/useCanvasInput.ts:201 | ds/lib.rs:955; ui/app.slint:5085 | - | - |
| Pen and pencil drawing | cv/useCanvasInput.ts | ci.rs:909; sh/canvas.rs:537 | - | - |
| Sticky, eyedropper, comment tool | cv/useCanvasInput.ts | ci.rs:1117; sh/panels.rs; sh/u4.rs:2172 | - | - |
| Hover highlight, tool cursors | cv/useCanvasInput.ts:112 | ci.rs:1625; ui/app.slint:5076 | - | - |
| Resize / rotate cursors over handles | packages/vue/src/shared/input/select.ts:87 | PARTIAL: cursor chosen by tool only (sh/canvas.rs:263) | pointer stays an arrow over handles | S |
| Canvas text typing, IME, Cmd+B/I/U | cv/text-edit/input.ts | ci.rs:2546; sh/canvas.rs:537 | - | - |
| Double-click: enter container / re-edit text | cv/text-edit/input.ts:171 | MISSING (only draw and sticky start editing, ci.rs:1117, 1373). Existing text editable only through the Design panel "Content" field (ui/panels.slint:2465) | double-click does nothing | M |
| Double-click generated text frame / image crop | cv/text-edit/input.ts:88, 162 | MISSING | nothing happens | M |
| Mouse in edited text: caret, drag-select, word, all | cv/text-edit/input.ts:41 | MISSING (press commits the text, ci.rs:1425) | edit ends on click | M |
| Text list shortcuts Cmd+Shift+7/8, Tab indent | cv/text-edit/keyboard.ts:47, 84 | MISSING | keys do nothing while typing | S |
| Frame / section / component title labels: click, drag, rename | cv/labels/edit.ts:22; cv/text-edit/input.ts:115 | MISSING (ci.rs:25; no label overlay) | titles cannot be used to select or rename [drawing of titles not checked] | M |
| Gradient handles | packages/vue/src/shared/input/select.ts:100 | MISSING (ci.rs:25) | gradient cannot be aimed on canvas | M |
| Image crop handles | select.ts:104 (same dir) | MISSING (ci.rs:25) | no crop | M |
| Corner radius and shape handles | select.ts:106 | MISSING (ci.rs:25) | no dots inside shapes | M |
| Auto layout padding / gap handles, hover, value popover | select.ts:107; src/components/EditorCanvas.vue:382 | MISSING (ci.rs:26) | cannot drag or type spacing on canvas | L |
| Line end handles | select.ts:110 | MISSING (ci.rs:26; lines also skip resize, ci.rs:1521) | a drawn line cannot be re-aimed | S |
| Connector and sticky handles (boards; board creation is off in TS) | select.ts:108 | MISSING (ci.rs:1508) | only in opened board files | S |
| Reparent / auto layout drop while moving, keep-parent with Space | move/drag.ts:14, 93; cv/useCanvasInput.ts:435 | MISSING (ci.rs:26) | layer dragged over a frame stays outside it | L |
| Alt-drag duplicate | packages/vue/src/shared/input/move/drag.ts | MISSING (ci.rs:26, 1745) | Alt-drag just moves | S |
| Constraints of children during resize | packages/vue/src/shared/input/select.ts | MISSING (ci.rs:27) | children do not follow their constraints | M |
| Vector edit mode and its keys | src/app/shell/keyboard/node-edit.ts:46; cv/vector-input/double-click.ts:19 | MISSING | points cannot be edited | L |
| Alt-hover distance measurement | cv/useCanvasInput.ts:121 | MISSING (ds/lib.rs:607 is always Off) | Alt shows nothing | S |
| Ruler guides create / move / delete | cv/useCanvasInput.ts:260 | MISSING in input (add_guide exists in rust/shared/core-editor/src/e5/guides.rs:102, no caller in desktop) | dragging from a ruler does nothing | M |
| Cmd/Ctrl-click a text link to follow it | cv/links/use.ts:20 | MISSING (no follow_hyperlink caller) | link only editable, not followable | S |
| Auto-layout / drop-target overlays | cv/useCanvasInput.ts | MISSING (ds/lib.rs:556, no such overlay) | no insertion line while dragging | M |
| Escape cancels a drag | cv/useCanvasInput.ts | ci.rs:2279 | - | - |

## Canvas: keyboard shortcuts

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Tool letter keys | src/app/shell/keyboard/registry.ts | ds/shell.rs:1616; rust/shared/ui-commands/src/registry.rs:165 | - | - |
| Edit, group, order, align, distribute, boolean, component, zoom, page, file, tab keys | src/app/shell/keyboard/registry.ts:497 | ds/shell.rs:720; sh/commands.rs:150 | - | - |
| Copy/cut/paste (layers), copy/paste properties, paste to replace | src/app/shell/keyboard/clipboard.ts | ds/shell.rs:1616 | - | - |
| Nudge with arrows, preference distances | src/app/shell/keyboard/nudging.ts | sh/canvas.rs:847 | - | - |
| Palette, shortcut sheet, toggle UI, preview | src/app/shell/keyboard/registry.ts | ds/shell.rs:1616 | - | - |
| Enter (edit / enter selection) | registry.ts:533; actions.ts:44 | MISSING (ds/shell.rs:720, `_ => None`) | Enter does nothing outside the pen | M |
| Tab / Shift+Tab sibling | registry.ts:540 | MISSING (ds/shell.rs:720) | nothing | S |
| Select parent / children / siblings commands | registry.ts:497 | MISSING (not in ds/shell.rs:342 or sh/commands.rs:150) | menu entries disabled | S |
| Digit keys set opacity | registry.ts:542; actions.ts:168 | MISSING (ds/shell.rs:720) | nothing | S |
| Shortcut sheet content | src/components/shortcuts/ShortcutSheetHost.vue:111 | PARTIAL: dialog present (ui/sh.slint:372); it can advertise keys that do nothing [inferred] | listed keys fail | S |

## Drag and drop, clipboard, window events

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Drag component from Assets to canvas | cv/drop/use.ts:46 | sh/u9.rs:2291 | - | - |
| Drop image / SVG files on canvas, drop overlay | cv/drop/use.ts:46; src/components/EditorCanvas.vue:499 | MISSING (no DroppedFile/HoveredFile in ds/main.rs:2420) | dropped file ignored | M |
| Drop documents, fonts, token files on window | src/app/shell/document-drop.ts:84 | MISSING (same) | dropped file ignored | M |
| Paste image files from the clipboard | src/app/shell/keyboard/clipboard.ts:84 | MISSING (ds/clipboard.rs:99 reads HTML and text only) | pasted screenshot does nothing | S |
| Place image via picker | src/components/toolbar/EditorToolbar.vue | ds/shell.rs:1507; sh/u6.rs:735 | - | - |
| Window title follows document | src/app/window/title.ts | sh/home.rs:45 | - | - |
| Close / quit asks about unsaved work | src/components/document/UnsavedChangesDialog.vue | ds/shell.rs:2585; ui/app.slint:1621 | - | - |
| File changed on disk dialog | src/components/document/DiskChangeDialog.vue:49 | ui/app.slint (DiskChangeDialog) | - | - |
| Open a file passed on launch | desktop/src/launch/args.rs | ds/main.rs:300 | - | - |
| File association "open with", focusing the tab that already has a file | src/app/window/documents.ts; desktop/src/launch/documents.rs | MISSING [inferred: no document types or open-file event found in rust/desktop] | double-clicking a .fig in Finder does not reach the app | M |
| Focus loss releases held keys | src/app/shell/keyboard/space-tool.ts | ds/main.rs:2430 | - | - |

## Toolbar and zoom

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Tools, flyouts, layers toggle, shortcuts button | src/components/toolbar/EditorToolbar.vue | ui/app.slint:4416; sh/canvas.rs:14 | - | - |
| Right-click "Customize toolbar" | src/components/toolbar/ToolbarContextMenu.vue:31 | MISSING | no menu | S |
| Tooltips on buttons | 98 `<Tip>`/`title` uses in src/components | MISSING (no tooltip component in ui/) | hover shows nothing | M |
| Zoom menu: percentage, in/out/fit/presets, pixel grid, snap, rulers, comments | src/components/editor/ZoomDropdown.vue | ui/sh.slint:160 | - | - |
| Show-UI pill when UI hidden | src/components/editor/WorkspacePill.vue | ui/ui5.slint | - | - |

## Layers and pages

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Chevron, select (range, additive), rename, drag reorder, lock/eye | src/components/LayerTree/LayerTree.vue; LayerTreeActions.vue:26 | ui/panels.slint:1245 | - | - |
| Selection opens its ancestors | packages/vue/src/primitives/LayerTree/LayerTreeRoot.vue:123 | sh/panels.rs:838 | - | - |
| Scroll the tree to the canvas selection | src/components/LayerTree/LayerTree.vue:235 | MISSING (no viewport scrolling in ui/panels.slint) | selected layer stays off screen | S |
| Right-click menu on a layer | src/components/LayerTree/LayerTree.vue:277 | MISSING (ui/panels.slint:1245 has none; content is the canvas menu, assigned elsewhere) | no menu | S |
| Sticky top-level row | src/components/LayerTree/LayerTree.vue:232 | MISSING | header scrolls away | S |
| Arrow-key tree navigation | src/components/LayerTree/LayerTree.vue (LayerTreeRoot) | MISSING (only Escape in rename, ui/panels.slint:1341) | arrows nudge instead [inferred] | S |
| Pages: add, select, rename, menu rename/delete, drag reorder | src/components/PagesPanel.vue | ui/panels.slint:1066; sh/panels.rs:1026 | - | - |
| Page dividers drawn as lines | src/components/PagesPanel.vue:168 | MISSING (sh/panels.rs:862 sends every page as a row) | divider shows as a normal page | S |
| Resize sidebars and pages/layers split | src/components/LayersPanel.vue:99; editor/EditorWorkspace.vue:145 | MISSING (fixed, ui/panels.slint:5228) | edges cannot be dragged | M |

## Tabs and top bar

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Tabs, close, middle-click, dirty dot, +, Home brand | src/components/TabBar.vue | ui/app.slint:169, 290 | - | - |
| Browser, Preview, Settings buttons; drag and double-click zoom window | src/components/shell/ShellTopBar.vue | ui/app.slint:290 | - | - |
| Double-click active tab renames the document | src/components/TabBar.vue:27 | MISSING (no document rename in ds/) | name cannot be changed in the app | S |
| Loading indicator on a tab | src/components/TabBar.vue:138 | MISSING | no sign of opening | S |
| Overflow scroll buttons for many tabs | src/components/TabBar.vue:47 | MISSING | tabs shrink or clip [inferred] | S |

## Home

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Recent list, grid/list, sort, search with Escape, thumbnails, open, New design, open file, errors, empty states, settings, Figma import | src/components/home/HomeWorkspace.vue | ui/app.slint:1160; sh/home.rs:99 | - | - |
| Search focused when Home opens | src/components/home/search/use-home-search-focus.ts | MISSING (focus-home-search, ui/app.slint:4923, is never called) | must click the box | S |
| Drafts tab (list, refresh, open, delete, save as) | src/components/home/drafts/DraftsSection.vue:64 | MISSING (disabled tab, ui/app.slint:1297) | greyed tab | M |
| Design systems tab | src/components/home/design-systems/DesignSystemsSection.vue | MISSING (same) | greyed tab | M |
| Multi-select, selection bar, open / remove many, Cmd+A | src/components/home/recent/RecentFilesSection.vue:43 | MISSING | Cmd-click just opens | M |
| Entry menu: select, save as, remove | src/components/home/recent/RecentFilesSection.vue:59 | PARTIAL: only Remove from Recents (sh/home.rs:277) | one item | S |
| Right-click on a file | src/components/home/document/DocumentEntry.vue:117 | MISSING (ui/app.slint:994) | no menu | S |

## Comments

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Panel: list, search, sort, show resolved, empty states | src/components/comments/CommentsPanel.vue | ui/u4.slint:1786 | - | - |
| Pins, new comment, thread card, reply, delete reply/thread, resolve, copy | src/components/comments/CommentsLayer.vue | ui/u4.slint:2010, 2485 | - | - |
| "Only mine" and "only this page" filters | src/components/comments/CommentsPanel.vue:131 | MISSING | two filters gone | S |
| Row menu / right-click in the panel | src/components/comments/CommentsPanel.vue:168 | MISSING | no menu on rows | S |
| Go to the comment (switch page, pan) | src/app/comments/use.ts:200 | MISSING (sh/u4.rs:3547 only sets the active thread) | click in list does not show it | M |
| Drag a pin | src/components/comments/CommentsLayer.vue:95 | MISSING | pins fixed | M |
| Draw a region comment | src/components/comments/CommentsLayer.vue:79 | MISSING | only points | M |
| Multiline and Markdown format keys in composer | src/components/comments/CommentComposer.vue:20, 72 | MISSING (single-line inputs, ui/u4.slint:2010) | Shift+Enter gives no new line | M |

## Prototype preview

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Open, click hotspots, back, restart, close, overlays count | src/app/editor/prototype/use.ts | ui/u4.slint:3120; sh/u4.rs:2675 | - | - |
| Hover, press, drag, mouse enter/leave triggers | src/app/editor/prototype/pointer.ts:113, 190 | MISSING (sh/u4.rs:2675 sends OnClick only) | those interactions dead | M |
| After-delay triggers | src/app/editor/prototype/stage.ts:271 | MISSING (preview_now_ms only ever 0, sh/u4.rs:2624) | screen never advances | S |
| Key triggers | src/app/editor/prototype | PARTIAL: only Restart, Back, Escape (sh/u4.rs:2776) | custom keys dead | S |
| Dissolve / smart animate transitions | src/app/editor/prototype/stage.ts:39 | MISSING [inferred: clock never advances] | hard cuts | M |
| Scrolling frames | src/app/editor/prototype/scroll.ts | MISSING (no scroll handler in the overlay) | long screens cannot scroll | M |
| Plays on the canvas stage | src/components/EditorCanvas.vue | PARTIAL: modal card (ui/u4.slint:3120) | looks different | M |

## Dialogs, palette, toasts, loading

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Unsaved, disk change, recovery list, clipboard import, comment delete, component to frame, find layers, rename selection, link editor, image AI prompt, photo picker | src/components/*/ | ui/app.slint:1621, 2519, 5491; sh/u9p2.rs:162; sh/ui5.rs:437, 476, 600; ui/u8.slint:65, 98 | - | - |
| Command palette: commands, pages, image AI | src/components/commands/CommandPalette.vue | ui/app.slint:448; ds/shell.rs:894, 1747 | - | - |
| Toasts: tones, dedup, timeout | src/components/shell/AppToaster.vue | ds/shell.rs:2057; ui/app.slint:681 | - | - |
| Toast action button and progress | src/components/shell/AppToaster.vue:22 | MISSING (ToastData has no action or progress) | no "undo/open" button on toasts | S |
| Backup offer when a file with unsaved changes is reopened (save / save as / discard) | src/components/recovery/RecoveredChangesDialog.vue:59 | MISSING (startup list only, ui/app.slint:2519) | no prompt on reopening | M |
| Missing-font banner (replace, select affected, retry) | src/components/font-status/FontStatusBanner.vue:36 | MISSING | silent fallback fonts | M |
| Replace fonts dialog | src/components/fonts/ReplaceFontsDialog.vue | MISSING | no way to swap fonts in bulk | M |
| Wide-gamut unavailable banner | src/components/canvas/ColorSpaceBanner.vue:25 | MISSING | no notice | S |
| Loading screen / preparation overlay, canvas "Try again" | src/components/EditorCanvas.vue:73 | MISSING | large files open with no progress [freeze inferred] | M |
| Update prompt / Check for updates | src/components/updater/UpdatePrompt.vue:81 | MISSING (sh/commands.rs:249) | no updates | L |
| About | src/app/shell/menu/schema.ts:89 | PARTIAL: toast with version (sh/commands.rs:972) | no About window | S |

## Settings

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| General: language, theme, preset accent, animations, recovery, recent limit | src/components/settings/general/GeneralSettingsPanel.vue | sh/settings.rs:16, 280 | - | - |
| Custom accent colour | src/components/settings/general/AccentColorPicker.vue:84 | MISSING (presets only) | no custom swatch | S |
| Editor: snapping, nudge | src/components/settings/editor/EditorSettingsPanel.vue | sh/settings.rs:327; sh/canvas.rs:847, 866 | - | - |
| Editor: zoom speed, wheel zoom, invert | src/components/settings/editor/NavigationSettingsSection.vue:23 | PARTIAL: rows saved, never read (sh/settings.rs:380; ds/lib.rs:955 passes no options) | toggles change nothing | S |
| Editor: "show pixel grid" row | src/components/settings/editor/SnappingSettingsSection.vue:38 | PARTIAL: only in the zoom menu | row absent in Settings | S |
| Editor: toolbar layout | src/components/settings/editor/EditorSettingsPanel.vue:36 | MISSING | toolbar cannot be customised | L |
| Fonts, storage, image services, MCP, diagnostics pages | src/components/settings/SettingsDialog.vue | ui/sh.slint:614, 1042; sh/settings.rs:16 | - | - |
| Notifications page | src/components/settings/notifications/NotificationSettingsSection.vue | PARTIAL: switches for agent events that cannot happen (AI dropped, ADR-002); no permission hint [inferred] | dead settings | S |
| Rendering section (tiled, Ultralight) | src/components/settings/editor/EditorSettingsPanel.vue:38 | MISSING; both look not applicable to native (ADR-006 tiled renderer) [inferred] | none expected | S |

## Browser popover

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Address, back, forward, reload, open, close, zoom, device | src/components/browser/BrowserToolbar.vue | ui/u7.slint:313 | - | - |
| Import page / element, three screenshot kinds | src/components/browser/BrowserToolbar.vue | ui/u7.slint:500 | - | - |

## Cross-cutting

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| UI strings translated | packages/vue/src/i18n/messages | PARTIAL: many hardcoded English literals in ui/*.slint (u4 54, panels 97, app 33, sh 33, u9 49 by grep of `text: "[A-Z]`) | changing language leaves English text | L |

## Left out on purpose

- Dropped: AI chat, ACP, agent and canvas prompt, Home prompt composer, "recreate screenshot", models/tools/skills/prompts/usage settings, companion pairing (ADR-002); cloud, save-to cloud targets, rooms, voice, multiplayer cursors, web/PWA (ADR-003); plugins and their palette group (ADR-004, ADR-006); PPTX/draw.io, tiled renderer, mobile HUD, Goodies, demo, S3/outbox (ADR-006); Slides/Present, shader editor, script layers, statuses/variations, Mermaid, Storybook, prototype video (ADR-007).
- Assigned elsewhere: canvas context menu, icon picker and icon section, split view, several windows, guided tour.
- Not in TS builds: New board and the board tools (`BOARD_INCLUDED` is false, src/constants.ts:20).

## Could not decide from the code

- Whether packaging (later phase) is meant to add file associations and an updater.
- Whether frame and section titles are still drawn by the scene renderer (only their interaction is certainly absent).
- Whether IME, text shaping of the hidden field and focus order behave correctly at runtime.
- Visual parity (spacing, colours) was not compared; nothing was run.
- "PARTIAL/MISSING" rows rest on two searches plus reading; no behaviour was tested in a running app.

DONE
