# What the native app has beside the web app (canvas, shell surfaces, keyboard, drop, window events)

Path shorthands: `ui/` = `rust/desktop/ui/`, `sh/` = `rust/desktop/src/shell/`, `ds/` = `rust/desktop/src/`, `ci.rs` =
`rust/shared/core-editor/src/canvas_input.rs`, `cv/` = `packages/vue/src/canvas/`. "[inferred]" marks what was concluded, not
seen. "-" size = present. A present row often groups several controls.

115 rows (2026-12-23): 111 present, 2 partial, 1 missing (the update check, which waits for the owner), 1 removed by the owner (ADR-066). The inventory of 2026-12-22 found 42 present, 10 partial and 63 missing.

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
| Resize / rotate cursors over handles | packages/vue/src/shared/input/select.ts:87 | src/shell/canvas_input/cursor.rs:88; test: tests/canvas_input.rs:642 cursors | - | - |
| Canvas text typing, IME, Cmd+B/I/U | cv/text-edit/input.ts | ci.rs:2546; sh/canvas.rs:537 | - | - |
| Double-click: enter container / re-edit text | cv/text-edit/input.ts:171 | src/shell/canvas_input/mod.rs:363; test: tests/canvas_input.rs:290 double_click_enters_and_edits | - | - |
| Double-click generated text frame / image crop | cv/text-edit/input.ts:88, 162 | src/shell/canvas_input/mod.rs:363; test: tests/canvas_input.rs:309 double_click_opens_generated_text; :1427 image_crop | - | - |
| Mouse in edited text: caret, drag-select, word, all | cv/text-edit/input.ts:41 | src/shell/canvas_input/text.rs:131, :165, :198; test: tests/canvas_input.rs:324 text_by_mouse | - | - |
| Text list shortcuts Cmd+Shift+7/8, Tab indent | cv/text-edit/keyboard.ts:47, 84 | src/shell/canvas_input/keys.rs:38; test: tests/canvas_input.rs:363 list_keys | - | - |
| Frame / section / component title labels: click, drag, rename | cv/labels/edit.ts:22; cv/text-edit/input.ts:115 | src/shell/canvas_input/labels.rs:203; test: tests/canvas_input.rs:537 titles; :1130 | - | - |
| Gradient handles | packages/vue/src/shared/input/select.ts:100 | src/shell/canvas_input/edits.rs:36; test: tests/canvas_input.rs:1351 gradient_handles | - | - |
| Image crop handles | select.ts:104 (same dir) | src/shell/canvas_input/edits.rs:109; test: tests/canvas_input.rs:1427 image_crop | - | - |
| Corner radius and shape handles | select.ts:106 | src/shell/canvas_input/mod.rs:39 (gesture); shared/canvas-input/src/handle_drags.rs; test: tests/canvas_input.rs:772, :812 | - | - |
| Auto layout padding / gap handles, hover, value popover | select.ts:107; src/components/EditorCanvas.vue:382 | src/shell/canvas_input/popovers.rs:121; test: tests/canvas_input.rs:711 padding_and_its_value | - | - |
| Line end handles | select.ts:110 | shared/canvas-input/src/handle_drags.rs:393; test: tests/canvas_input.rs:851 a_line_end_is_dragged | - | - |
| Connector and sticky handles (boards; board creation is off in TS) | select.ts:108 | src/shell/canvas_input/edits.rs:126; test: tests/canvas_input.rs:870, :1550 connectors | - | - |
| Reparent / auto layout drop while moving, keep-parent with Space | move/drag.ts:14, 93; cv/useCanvasInput.ts:435 | shared/canvas-input/src/moving.rs:339; src/shell/canvas_input/keys.rs:89; test: tests/canvas_input.rs:393 moving_changes_the_parent | - | - |
| Alt-drag duplicate | packages/vue/src/shared/input/move/drag.ts | shared/canvas-input/src/gesture.rs:440; test: tests/canvas_input.rs:427 alt_duplicates | - | - |
| Constraints of children during resize | packages/vue/src/shared/input/select.ts | src/shell/canvas_input/mod.rs:39 (gesture); test: tests/canvas_input.rs:909 children_keep_their_constraints | - | - |
| Vector edit mode and its keys | src/app/shell/keyboard/node-edit.ts:46; cv/vector-input/double-click.ts:19 | src/shell/canvas_input/path.rs:54; test: tests/canvas_input.rs:978 path_editing | - | - |
| Alt-hover distance measurement | cv/useCanvasInput.ts:121 | src/shell/canvas.rs:447; test: tests/canvas_input.rs:672 alt_measures | - | - |
| Ruler guides create / move / delete | cv/useCanvasInput.ts:260 | src/shell/canvas_input/mod.rs:335; test: tests/canvas_input.rs:686 guides | - | - |
| Cmd/Ctrl-click a text link to follow it | cv/links/use.ts:20 | src/shell/canvas.rs:460; test: tests/canvas_input.rs:1097 links_are_followed_with_command | - | - |
| Auto-layout / drop-target overlays | cv/useCanvasInput.ts | src/shell/canvas_input/overlays.rs:72; test: tests/canvas_input.rs:441 auto_layout_shows_where_it_drops | - | - |
| Escape cancels a drag | cv/useCanvasInput.ts | ci.rs:2279 | - | - |

## Canvas: keyboard shortcuts

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Tool letter keys | src/app/shell/keyboard/registry.ts | ds/shell.rs:1616; rust/shared/ui-commands/src/registry.rs:165 | - | - |
| Edit, group, order, align, distribute, boolean, component, zoom, page, file, tab keys | src/app/shell/keyboard/registry.ts:497 | ds/shell.rs:720; sh/commands.rs:150 | - | - |
| Copy/cut/paste (layers), copy/paste properties, paste to replace | src/app/shell/keyboard/clipboard.ts | ds/shell.rs:1616 | - | - |
| Nudge with arrows, preference distances | src/app/shell/keyboard/nudging.ts | sh/canvas.rs:847 | - | - |
| Palette, shortcut sheet, toggle UI, preview | src/app/shell/keyboard/registry.ts | ds/shell.rs:1616 | - | - |
| Enter (edit / enter selection) | registry.ts:533; actions.ts:44 | src/shell.rs:1832; src/shell/canvas_input/keys.rs:149; test: tests/canvas_input.rs:575 selection_keys | - | - |
| Tab / Shift+Tab sibling | registry.ts:540 | src/shell/canvas_input/keys.rs:149; test: tests/canvas_input.rs:575 | - | - |
| Select parent / children / siblings commands | registry.ts:497 | src/shell.rs:553; test: tests/canvas_input.rs:575 | - | - |
| Digit keys set opacity | registry.ts:542; actions.ts:168 | src/shell/canvas_input/keys.rs:149; test: tests/canvas_input.rs:575 | - | - |
| Shortcut sheet content | src/components/shortcuts/ShortcutSheetHost.vue:111 | src/shell/keys.rs:323; test: tests/keys.rs:1096 every_key_of_the_sheet_works (macOS only) | - | - |

## Drag and drop, clipboard, window events

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Drag component from Assets to canvas | cv/drop/use.ts:46 | sh/u9.rs:2291 | - | - |
| Drop image / SVG files on canvas, drop overlay | cv/drop/use.ts:46; src/components/EditorCanvas.vue:499 | PARTIAL (src/file_drag.rs:57, :127; src/shell/canvas_input/drops.rs:297) | `pointer()` returns None off macOS: on Windows/Linux a dropped image lands in the middle of the canvas, not under the pointer. Real Finder drag not tried. TS: src/components/EditorCanvas.vue:499 (not reopened) | M |
| Drop documents, fonts, token files on window | src/app/shell/document-drop.ts:84 | src/shell/canvas_input/drops.rs; src/document.rs `register_fonts`; test: tests/canvas_input.rs `other_files_dropped_on_the_window`; tests/left.rs | - | - |
| Paste image files from the clipboard | src/app/shell/keyboard/clipboard.ts:84 | src/clipboard.rs:127; src/shell/u6.rs:554; test: tests/canvas_input.rs:1217 images_are_pasted | - | - |
| Place image via picker | src/components/toolbar/EditorToolbar.vue | ds/shell.rs:1507; sh/u6.rs:735 | - | - |
| Window title follows document | src/app/window/title.ts | sh/home.rs:45 | - | - |
| Close / quit asks about unsaved work | src/components/document/UnsavedChangesDialog.vue | ds/shell.rs:2585; ui/app.slint:1621 | - | - |
| File changed on disk dialog | src/components/document/DiskChangeDialog.vue:49 | ui/app.slint (DiskChangeDialog) | - | - |
| Open a file passed on launch | desktop/src/launch/args.rs | ds/main.rs:300 | - | - |
| File association "open with", focusing the tab that already has a file | src/app/window/documents.ts; desktop/src/launch/documents.rs | PARTIAL (src/open_files.rs:40; src/main.rs:2498; src/shell/home.rs:316) | macOS handler and tab focus exist. No CFBundleDocumentTypes or packaging file found in rust/, and no second-instance path on Windows/Linux (grep): double-clicking a .fig does not offer the app. TS: desktop/src/launch/documents.rs (not opened) | M |
| Focus loss releases held keys | src/app/shell/keyboard/space-tool.ts | ds/main.rs:2430 | - | - |

## Toolbar and zoom

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Tools, flyouts, layers toggle, shortcuts button | src/components/toolbar/EditorToolbar.vue | ui/app.slint:4416; sh/canvas.rs:14 | - | - |
| Right-click "Customize toolbar" | src/components/toolbar/ToolbarContextMenu.vue:31 | ui/toolbar.slint:139; src/shell/toolbar.rs:408; test: tests/u18a.rs:814 | - | - |
| Tooltips on buttons | 98 `<Tip>`/`title` uses in src/components | ui/tooltip.slint:8, :69; test: tests/u12.rs:213 tooltips_open_hop_and_close | - | - |
| Zoom menu: percentage, in/out/fit/presets, pixel grid, snap, rulers, comments | src/components/editor/ZoomDropdown.vue | ui/sh.slint:160 | - | - |
| Show-UI pill when UI hidden | src/components/editor/WorkspacePill.vue | ui/ui5.slint | - | - |

## Layers and pages

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Chevron, select (range, additive), rename, drag reorder, lock/eye | src/components/LayerTree/LayerTree.vue; LayerTreeActions.vue:26 | ui/panels.slint:1245 | - | - |
| Selection opens its ancestors | packages/vue/src/primitives/LayerTree/LayerTreeRoot.vue:123 | sh/panels.rs:838 | - | - |
| Scroll the tree to the canvas selection | src/components/LayerTree/LayerTree.vue:235 | ui/panels.slint:1409; src/shell/layer_tree.rs:81; test: tests/u18a.rs:515 | - | - |
| Right-click menu on a layer | src/components/LayerTree/LayerTree.vue:277 | ui/panels.slint:1253; src/shell/panels.rs:3700; test: tests/context_menu.rs:589 (panel area below rows); a right click on a layer row: none found | - | - |
| Sticky top-level row | src/components/LayerTree/LayerTree.vue:232 | ui/panels.slint:1497; test: tests/u18a.rs:529 | - | - |
| Arrow-key tree navigation | src/components/LayerTree/LayerTree.vue (LayerTreeRoot) | ui/panels.slint:1440; src/shell/layer_tree.rs:128; test: tests/u18a.rs:545 arrow_keys_walk_the_tree | - | - |
| Pages: add, select, rename, menu rename/delete, drag reorder | src/components/PagesPanel.vue | ui/panels.slint:1066; sh/panels.rs:1026 | - | - |
| Page dividers drawn as lines | src/components/PagesPanel.vue:168 | ui/panels.slint:1110; test: tests/u18a.rs:580 | - | - |
| Resize sidebars and pages/layers split | src/components/LayersPanel.vue:99; editor/EditorWorkspace.vue:145 | ui/splitter.slint; src/shell/side_layout.rs:214; test: tests/u12.rs:578 the_sidebar_and_the_pages_split_resize | - | - |

## Tabs and top bar

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Tabs, close, middle-click, dirty dot, +, Home brand | src/components/TabBar.vue | ui/app.slint:169, 290 | - | - |
| Browser, Preview, Settings buttons; drag and double-click zoom window | src/components/shell/ShellTopBar.vue | ui/app.slint:290 | - | - |
| Double-click active tab renames the document | src/components/TabBar.vue:27 | ui/tabs.slint:90; src/shell/home.rs:119; test: tests/u18a.rs:384 | - | - |
| Loading indicator on a tab | src/components/TabBar.vue:138 | ui/tabs.slint:102; src/shell/home.rs:96; test: tests/u18a.rs:426 | - | - |
| Overflow scroll buttons for many tabs | src/components/TabBar.vue:47 | ui/tabs.slint:355; test: tests/u18a.rs:405 | - | - |

## Home

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Recent list, grid/list, sort, search with Escape, thumbnails, open, New design, open file, errors, empty states, settings, Figma import | src/components/home/HomeWorkspace.vue | ui/app.slint:1160; sh/home.rs:99 | - | - |
| Search focused when Home opens | src/components/home/search/use-home-search-focus.ts | src/shell/home_lists.rs:154; test: tests/u18a.rs:237 | - | - |
| Drafts tab (list, refresh, open, delete, save as) | src/components/home/drafts/DraftsSection.vue:64 | ui/home.slint:628; src/shell/home_lists.rs:307; test: tests/u18a.rs:317, :346 | - | - |
| Design systems tab | src/components/home/design-systems/DesignSystemsSection.vue | src/shell/home_lists.rs:206, :445; test: tests/u18a.rs:365 | - | - |
| Multi-select, selection bar, open / remove many, Cmd+A | src/components/home/recent/RecentFilesSection.vue:43 | src/shell/home_lists.rs:400, :475, :502; test: tests/u18a.rs:250 | - | - |
| Entry menu: select, save as, remove | src/components/home/recent/RecentFilesSection.vue:59 | src/shell/home_lists.rs:522, :549; test: tests/u18a.rs:278, :294 | - | - |
| Right-click on a file | src/components/home/document/DocumentEntry.vue:117 | ui/home.slint:331; test: tests/u18a.rs:278 | - | - |

## Comments

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Panel: list, search, sort, show resolved, empty states | src/components/comments/CommentsPanel.vue | ui/u4.slint:1786 | - | - |
| Pins, new comment, thread card, reply, delete reply/thread, resolve, copy | src/components/comments/CommentsLayer.vue | ui/u4.slint:2010, 2485 | - | - |
| "Only mine" and "only this page" filters | src/components/comments/CommentsPanel.vue:131 | src/shell/comments.rs:1341; test: tests/u18b.rs:262 | - | - |
| Row menu / right-click in the panel | src/components/comments/CommentsPanel.vue:168 | src/shell/comments.rs:1286; test: tests/u18b.rs:350 | - | - |
| Go to the comment (switch page, pan) | src/app/comments/use.ts:200 | src/shell/comments.rs:851; test: tests/u18b.rs:350 | - | - |
| Drag a pin | src/components/comments/CommentsLayer.vue:95 | src/shell/comments.rs:1016; test: tests/u18b.rs:425 | - | - |
| Draw a region comment | src/components/comments/CommentsLayer.vue:79 | src/shell/comments.rs:896; test: tests/u18b.rs:501 a_drawn_ring_is_a_region | - | - |
| Multiline and Markdown format keys in composer | src/components/comments/CommentComposer.vue:20, 72 | src/shell/comments.rs:435; test: tests/u18b.rs:550 | - | - |

## Prototype preview

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Open, click hotspots, back, restart, close, overlays count | src/app/editor/prototype/use.ts | ui/u4.slint:3120; sh/u4.rs:2675 | - | - |
| Hover, press, drag, mouse enter/leave triggers | src/app/editor/prototype/pointer.ts:113, 190 | src/shell/prototype/play.rs:1121-1132, :1693; test: tests/prototype.rs:638, :684, :721 | - | - |
| After-delay triggers | src/app/editor/prototype/stage.ts:271 | src/shell/prototype/play.rs:967; preview.rs:186; test: tests/prototype.rs:764 | - | - |
| Key triggers | src/app/editor/prototype | src/shell/prototype/preview.rs:77, :90; no test | - | - |
| Dissolve / smart animate transitions | src/app/editor/prototype/stage.ts:39 | src/shell/prototype/play.rs:426, :479; test: tests/prototype.rs:792, :842 | - | - |
| Scrolling frames | src/app/editor/prototype/scroll.ts | src/shell/prototype/play.rs:1286; preview.rs:250; test: tests/prototype.rs:926 | - | - |
| Plays on the canvas stage | src/components/EditorCanvas.vue | src/shell/prototype/preview.rs:59; ui/preview.slint; test: tests/prototype.rs:494 | - | - |

## Dialogs, palette, toasts, loading

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Unsaved, disk change, recovery list, clipboard import, comment delete, component to frame, find layers, rename selection, link editor, image AI prompt, photo picker | src/components/*/ | ui/app.slint:1621, 2519, 5491; sh/u9p2.rs:162; sh/ui5.rs:437, 476, 600; ui/u8.slint:65, 98 | - | - |
| Command palette: commands, pages, image AI | src/components/commands/CommandPalette.vue | ui/app.slint:448; ds/shell.rs:894, 1747 | - | - |
| Toasts: tones, dedup, timeout | src/components/shell/AppToaster.vue | ds/shell.rs:2057; ui/app.slint:681 | - | - |
| Toast action button and progress | src/components/shell/AppToaster.vue:22 | ui/toasts.slint; src/shell/toasts.rs; src/shell/u8.rs `handle_media_error`; test: tests/paint.rs (image AI retry) | - | - |
| Backup offer when a file with unsaved changes is reopened (save / save as / discard) | src/components/recovery/RecoveredChangesDialog.vue:59 | src/shell/recovered.rs:32; src/shell/home.rs:340; test: tests/u18a.rs:652, :671 | - | - |
| Missing-font banner (replace, select affected, retry) | src/components/font-status/FontStatusBanner.vue:36 | ui/app.slint:3912; src/shell/fonts.rs:1221, :1239; test: tests/u17.rs:225 | - | - |
| Replace fonts dialog | src/components/fonts/ReplaceFontsDialog.vue | ui/app.slint:4161; ui/fonts.slint:478; test: tests/u17.rs:225 | - | - |
| Wide-gamut unavailable banner | src/components/canvas/ColorSpaceBanner.vue:25 | ui/app.slint:3892; src/shell/states.rs:93; test: tests/u18a.rs:761 | - | - |
| Loading screen / preparation overlay, canvas "Try again" | src/components/EditorCanvas.vue:73 | src/shell/states.rs:37; src/main.rs:2670; test: tests/u18a.rs:426, :744 | - | - |
| Update prompt / Check for updates | src/components/updater/UpdatePrompt.vue:81 | MISSING (src/shell/commands.rs:235 (listed unsupported); src/menu.rs:17) | No updater at all: the menu item cannot run, an installed app never learns of a new version. TS: src/components/updater/UpdatePrompt.vue:81 | L |
| About | src/app/shell/menu/schema.ts:89 | src/shell/states.rs:105; ui/states.slint:228; src/shell/commands.rs:1094; test: tests/u18a.rs:781 | - | - |

## Settings

The dialog follows `docs/specs/native-settings.fig`, not the web app (ADR-066). Shortcuts people can change are new and have no
web counterpart (`src/shell/keymap.rs`; test: tests/keymap.rs).

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| General: language, theme, preset accent, animations, recovery, recent limit | src/components/settings/general/GeneralSettingsPanel.vue | pages "Look and language" and "Files and recovery", src/shell/settings.rs; test: tests/settings_new.rs | - | - |
| Custom accent colour | src/components/settings/general/AccentColorPicker.vue:84 | src/shell/settings.rs; test: tests/u18b.rs | - | - |
| Editor: snapping, nudge | src/components/settings/editor/EditorSettingsPanel.vue | page "Canvas", src/shell/settings.rs; test: tests/settings_new.rs | - | - |
| Editor: zoom speed, wheel zoom, invert | src/components/settings/editor/NavigationSettingsSection.vue:23 | page "Canvas"; src/shell/canvas_input/wheel.rs:11, :20; test: tests/canvas_input.rs wheel_and_grid_settings | - | - |
| Editor: "show pixel grid" row | src/components/settings/editor/SnappingSettingsSection.vue:38 | page "Canvas"; src/shell/canvas_input/wheel.rs:43; test: tests/canvas_input.rs wheel_and_grid_settings | - | - |
| Editor: toolbar layout | src/components/settings/editor/EditorSettingsPanel.vue:36 | page "Canvas" > "Toolbar"; src/shell/toolbar.rs; test: tests/u18a.rs, tests/left.rs | - | - |
| Fonts, image services, MCP, diagnostics pages | src/components/settings/SettingsDialog.vue | pages "Fonts", "Images", "AI assistants", "Problem log"; src/shell/settings/{fonts,images,assistants,log}.rs; test: tests/settings_new.rs | - | - |
| Storage page and Notifications page | src/components/settings/SettingsDialog.vue | REMOVED (ADR-066) | Both pages did nothing: cloud storage and the agent are dropped (ADR-002, ADR-003) | - |
| Rendering section (tiled, Ultralight) | src/components/settings/editor/EditorSettingsPanel.vue:38 | DROPPED | ADR-006 (tiled renderer; Ultralight renders in tiles) | S |

## Browser popover

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| Address, back, forward, reload, open, close, zoom, device | src/components/browser/BrowserToolbar.vue | ui/u7.slint:313 | - | - |
| Import page / element, three screenshot kinds | src/components/browser/BrowserToolbar.vue | ui/u7.slint:500 | - | - |

## Cross-cutting

| what | TS file:line | Rust file:line or MISSING or PARTIAL | how a user notices | size |
|---|---|---|---|---|
| UI strings translated | packages/vue/src/i18n/messages | ui/language.slint; sh/language.rs; tests/language.rs | present: 220 places open in Indonesian and Japanese without English that has a translation. About 80 texts without a message in the web catalog stay in English | - |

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
