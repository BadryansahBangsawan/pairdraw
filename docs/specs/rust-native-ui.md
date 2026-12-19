# Rust native UI (milestone 4)

Rows 4.2 to 4.5 of `rust/MAP.md`, plus what milestone 3 left for the native app: the MCP host's
app-only commands (85 unported transcript cases), the `document` and `browser` MCP re-recordings,
libraries (`src/app/libraries`), the DOM/CSS browser runtime, and the platform-emoji raster
(ADR-049). The UI is rewritten, not ported unit by unit; it is proven by the flows in
`rust/parity/flows.md` (ADR-061), by render parity for canvas pixels (ADR-040, ADR-042), and by
`diff` for every piece of pure logic that is ported from TS (menus, shortcuts, tokens, snapping,
tool math).

## Pieces of the system

| Crate | Holds | Uses |
|---|---|---|
| `rust/desktop` | the native app: Slint 1.19.1 window, FemtoVG-wgpu chrome, the Skia canvas in a wgpu texture (spike `rust/spikes/slint-canvas`, ADR-017, ADR-041), the editor session, panels | `shared/core-editor`, `rust/renderer`, `core-font-host` |
| `rust/shared/ui-commands` | the menu schema (`src/app/shell/menu/schema.ts`), the shortcut registry (`src/app/shell/keyboard`), command ids and enablement rules, as data and pure functions | none (plain crate, ADR-026) |
| `rust/shared/ui-theme` | design tokens of the Vue UI (`src/theme`, `src/app.css`, accent, light and dark) as exact values, and the UI strings (labels, tooltips, notifications) | none |
| `rust/parity/flows/` | flow files (YAML), the TS Playwright interpreter, the TS recordings, the Rust interpreter (`rust/desktop` tests on `i-slint-backend-testing =1.19.1`) | `pairdraw` CLI canonical dump |

## Rules every slice follows

- The editor state lives in `shared/core-editor` (ADR-028: commands in, events out). The UI never
  owns document state; it sends commands and redraws from events.
- Pure logic the TS UI computes (snapping, handle math, tool geometry, menu enablement, shortcut
  resolution, number formatting) is ported and proven by `diff` against TS, not re-invented.
- Every control a flow touches exposes the same role and accessible label as the Vue control
  (ADR-061), so one flow file drives both apps.
- Chrome looks like the Vue app: the same token values from `ui-theme`; each screen is checked
  side by side with the TS app's screenshot at the same window size, light and dark (ADR-061).
- A slice is done when every flow it names passes on both sides, its `diff` units are N/N, its
  gates pass, and the earlier flows did not regress.

## Slices

| Slice | Scope | Proof | State |
|---|---|---|---|
| U0 | `rust/desktop` skeleton: window, Skia canvas texture drawing the open document through `rust/renderer`, pan and zoom viewport, resize and scale changes reallocate the texture, open a `.pen`/`.fig` from argv, headless test mode on the Slint testing backend | `check.sh` (window snapshot + texel readback through `hc exec`), canvas raster of 3 fixtures equals the CLI export | open |
| U0F | flow harness: YAML format, canonical document dump, TS Playwright interpreter, TS recordings of F01, F03, F07, F24; Rust interpreter on the testing backend | TS recordings deterministic (two runs identical) | open |
| U0I | inventory: every screen, panel, control (role, label), menu item, shortcut, setting, toast and dialog of the kept features, with source `path:line`; flows.md F25 rows generated from it | every citation checked by script | open |
| U1a | `ui-commands`: menu schema, shortcut registry, enablement | `diff` N/N on recorded TS calls | open |
| U1b | `ui-theme`: tokens and strings | `diff` N/N; values equal TS on every token | open |
| U1 | shell (row 4.2): app menu (native on macOS), tabs and the document registry, home screen, recent files, command palette, themes, settings (kept sections), toasts, notifications; MCP app-only commands `list_documents`, `activate_document`, `new_document`, `close_file`, `open_file`, `save_file` re-recorded on the Rust app | F20, F25 (shell items); MCP `document`, `list_documents`, `history` transcripts | open |
| U2 | canvas interaction (row 4.3): tools (frame, shapes, pen, pencil, text, hand, scale), select, marquee, move, nudge, resize, rotate, snapping, guides, zoom and pan, text editing with IME | F01-F07, F24 | open |
| U3 | panels (row 4.3): layers, pages, design/properties (fills, strokes, effects, layout, text, export), color picker, font picker | F08, F20, F21 | open |
| U4 | components, variants, variables, prototype and preview, comments, design memory | F09-F12 | open |
| U5 | desktop services (row 4.4): open/save/save-as with atomic writes, autosave, recovery as files, quit prompt, outside change, system fonts, keychain, MCP installer | F13-F17 | open |
| U6 | import, export and clipboard UI: export dialog (PNG, SVG, PDF, JSX, HTML), SVG/HTML/JSX import, `.fig` clipboard paste; code panel static view (ADR-008) | F18, F19 | open |
| U7 | built-in browser (wry child webview, ADR-018), screenshot to canvas, DOM/CSS browser runtime, `browser` MCP re-recording | F22; MCP `browser` transcript | open |
| U8 | image AI, stock photos, vectorize (row 4.5): HTTP clients behind a stub seam, their UI | F23 | open |
| U9 | libraries (`src/app/libraries`), platform emoji (ADR-049), F25 sweep of every kept menu item, native acceptance set (the 15 `tests/e2e/native` specs) | F25; MCP replay 1027/1029 (the 2 lossy) | open |

Order: U0, U0F, U0I, U1a, U1b run first and in parallel; U1 needs U0, U1a, U1b; U2 and U5 need U1;
U3 needs U2; U4 and U6 need U3; U7, U8 need U1; U9 last. Milestone 4 closes when every slice is
done, every crate changed since milestone 3 passes `rust-anything gate`, and joint verify shows no
regression; then "After the milestones" in MAP.

## Not in milestone 4

D3D12 and Vulkan (row 4.1) need Windows and Linux machines; they are parked until those runners
exist. Features dropped or postponed by ADR-002 to ADR-008 stay out (AI chat, cloud, collab,
plugins, slides, statuses UI, shader editor, mobile HUD, Goodies).
