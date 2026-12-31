# Handoff

Read `MAP.md` first. This file says where the last session stopped; the next session starts at
"Next steps" (RESUME HERE).

## State on 2026-12-27 (all work moves to the cloud session)

What is left before 1.0.0, in order, is in `docs/specs/native-remaining.md`; the owner's list for trying the app is in
`docs/specs/native-hand-check.md`. The interface took 21.5 GB to compile on the Mac; divided into nine crates (ADR-074) the
largest takes 1.8 GB there and 3.5 GB on Linux.

**The packaged app from outside.** `rust/parity/window` starts the installed app and drives it with real mouse and
keys: `measure.py` (time, memory, pictures a second), `web.mjs` (the same for the web app 0.22.5 in Chromium),
`stable.py` (killed while saving, damaged files, two hours of editing), `mac.py` (the Mac's own menu). A push that changes `plan.json` there
runs what it names on GitHub's machines (`native-window.yml`).

**Drawing the interface.** `desktop/femtovg` is femtovg 0.28.0 with one change (ADR-076): Direct3D 12 on the processor
gets a small shader for each kind of draw. `tests/drawing.rs` compares it with the shader of every other driver.

**The release.** `build.yml` builds the native packages through `native-packages.yml` and publishes them for a `v*`
tag. `native-release.yml` runs the same without publishing, with a key that it throws away. How a release is built and
named is in `tools/release/release-packages/src/native`.

**On GitHub.** `native-windows.yml` tests and packages Linux and Windows and cancels its older run when something is
pushed; `native-macos.yml` waits its turn. Both carry the app a person downloads as `pairdraw-native-<system>`.

**Comparisons.** `node rust/parity/replay/replay.mjs <crate>...` replays recordings without the recording tool, on any
system; the workflow `native-parity.yml` does it for all of them on a Mac.

**Updates.** `shared/app-update` finds, proves and installs a version; `desktop/src/shell/update.rs` holds the one update
of the process and its card, `desktop/src/update_menu.rs` the entry in the macOS application menu. A build looks for
updates only when `PAIRDRAW_UPDATE_ENDPOINT` and `PAIRDRAW_UPDATE_PUBLIC_KEY` were set while compiling.
`place.rs` finds out how the running copy was installed, takes the release's package of that kind and replaces it: the
bundle or the AppImage itself, a `.deb` or `.rpm` through the package manager (`pkexec` asks for the password), and on
Windows the setup or MSI, which runs once the app has ended. A copy that nothing installed only gets the page of the
release. `native-update.yml` replaces the released 0.22.4 by 0.22.5 with it.

**The last session's files.** `desktop/src/shell/session.rs` opens them one by one once the window has drawn; the list
is not written again before all of them had their turn. Files of the command line go first (`open_all_at_start`, which
also looks for kept work), and stay in front.

**Dialogs that ask about lost work** do not close by a click beside them (`closes-beside` in `parts/dialog.slint`).

**An agent's edit in a font not used before.** The document is laid out again once the font is there; `edit_scope::listen`
tells the call what changed meanwhile, so its answer has the last sizes.

**Nothing is held while the system runs its own loop.** A dialog of macOS, a menu that is open and a wait for a web view
all run the main run loop inside a call of the app, and its timers fire there. Whoever opens one lets go of every
`RefCell` of the shell first; `shell/dialogs.rs` marks the time a dialog is open, and the agents' calls go on meanwhile.
A wait of our own runs the loop only in the mode of the system's dialogs (`desktop/src/run_loop.rs`): in the default mode
winit ends the app.

**An agent's call never waits on the window's thread.** What a call lacks (a list from the web, a picture, a key, a
script's layers) it asks for with `later::need` (`shared/core-web-font/src/later.rs`). The call is taken back and runs again
from the start with the answer (`shell/calls.rs`), so nothing may be changed or ordered before the last `need`. A save is
the exception: it goes on where it was (`Writes` in `mcp.rs`), or the file would be written twice. The CLI and the
headless server have no `hold` and do the work where it is asked for.

**Files are written beside the window.** `shell/saving.rs` reads the document, a thread makes and writes the file, and what
is asked for meanwhile follows. A test that looks at a file after a save calls `finish_saves()` first.

**Other formats.** `desktop/src/imported.rs` opens draw.io and HTML files on a thread and never writes them (ADR-079).
"Open with" is offered for draw.io only and never as the default: `packaging/check-types.sh` looks at every package. On
Windows neither installer of the bundler can do that, so `packaging/windows/open-with.nsh` and `openWithFragment` write it.

**The window buttons of macOS** are put in their place from the `layout` of a small view in the window's content
(`desktop/src/window_buttons/appkit.rs`), since AppKit moves them back after it tells of the change.

**The owner's findings.** `rust/parity/window/findings_{mcp,ui,rest,deep}.py` try each of them in the packaged app and say
`RESULT <item> <system> happens | not here`; a job is green only if none happens.

## State on 2026-12-26 (the app redesigned, waiting for the owner's hand check)

Drawings and checklists: `docs/specs/pairdraw-redesign.md` (ADR-068). What the older sections say
about the engine, files, menus, Settings and shortcuts still holds; what they say about where a
panel stands does not.

- **New crates.** `desktop-ui` (the generated interface, ADR-069), `shared/app-presence` (which
  agents work, their pointers, following, questions), `shared/app-agent-steps` (their steps, undo of
  one step, playback).
- **The look.** `ui/theme.slint` holds every colour, size, radius and duration, light and dark;
  `ui/parts/all.slint` the shared controls; `ui/gallery.slint` shows them all. Rust reads `Theme`,
  it never writes a colour. `tests/look.rs` fails on a loose value; `tests/fixtures/loose.txt` lists
  the few that are data (the picker's gradients, the theme previews).
- **Rules a change must keep.**
  - The canvas is the whole window; panels, islands and the dock float over it. What lands in view
    or keeps its place uses `commands::landing_place` or `Shell::visible_insets`, never half of the
    window. The web app's frame, which the flows compare in, has no such insets.
  - A panel section shows when it is in use or asked for (`shell/props.rs`, `parts_in_use`). A new
    value in a section must be named there, also when it only follows a variable.
  - `Motion` in the theme already counts `Theme.motion`; do not multiply again.
  - Rows are handed to the window once and changed in place: where the markup is read at run time, a
    model handed over again builds its rows anew and a field loses the caret.
  - A press beside a dialog or popover must lie inside its key scope, or the first one is swallowed
    while a field has the caret (`parts/dialog.slint`, `parts/menu.slint`).
  - The line that takes the pointer of a number or text field contains the buttons that show on
    hover; otherwise they go as the pointer reaches them.
  - An agent's question, its labels and its answers are plain text and never go to a styled text
    widget; its pictures pass `app_presence::picture::check_svg`.
  - `app_presence::tools` names what every MCP tool does; its test fails on a tool that is missing.
  - Everything that moves for agents runs on the window's thread and asks for a timer only while
    something moves (`agents.next_tick`, `stage.wake`).
- **Recipes.**
  - Tests of a change in Rust or markup, no big compile: `SLINT_ENABLE_EXPERIMENTAL_FEATURES=
    custom-mouse-cursor sh rust/tools/cargo-dev.sh test --release --features live --manifest-path
    rust/desktop/Cargo.toml --test <name>`. `watch` and `variables` fail with `live` and pass without:
    the live reader turns on another file watcher, and its interpreter handles the caret in formulas
    differently.
  - A picture of changed markup: `sh rust/tools/ui-shot.sh` (usage in its first lines).
  - Gates, the bundle and anything that is timed: `build-slot.sh` with the plain release profile.
  - The crates of the `rust/mcp` workspace have the same fingerprint in every worktree. In a build
    folder that several worktrees used, run `cargo clean -p pairdraw-mcp-manifest -p
    pairdraw-mcp-server` first, or the server is tested with another tree's tool list.
  - A test program of the desktop app takes 620 MB, all of them 41 GB.
- **MCP.** The server offers 40 tools: the web app's 38, `ask_person` and `notes` (ADR-072). It tells the app when a
  client connects and leaves.
- **The website's viewer.** `rust/site-viewer` (ADR-070) reads page by page. It was tried in Chromium
  only.
- **Opening a large `.fig`.** The archive stays inflated in memory; a record is decoded when something reads it
  (`fig-session/src/records.rs`), a layer made from one shares its values (`fig-graph/src/interpret/props.rs`), and
  blobs stay bytes (`fig-import/src/blobs.rs`). Two parts run on several threads, in the order of the records: the
  first look at every record's bindings (`SideBySide`) and the conversion of records to layer properties
  (`Blobs::read_all`). `nuxtui.fig` (86 MB, 315,274 records) takes 3.3 GB at its peak. What is left is spread evenly over
  values as JSON; the numbers are in `docs/specs/native-linux-windows.md`.
- **Linux and Windows.** Both build, draw and are packaged; `docs/specs/native-linux-windows.md` holds the
  build steps, every result and what only a person can check. ADR-073 lists what may differ from the
  recordings there. Rules a change must keep:
  - A CPU surface is made with `ColorType::N32` and read with `render::rgba_pixels`; its raw bytes are BGRA
    off macOS.
  - Keys that code or a test writes the Mac's way go through `keymap::as_shown_here`; a test sends keys with
    `keys::send_event`.
  - An address opens with `u9::open_external_url`, on Windows never through `cmd`. A path's name comes from
    `app_documents::recent::file_name`.
  - `skia-safe` names one graphics interface per system, the same in every crate, so that they share one build.
  - The packages come from `.github/workflows/native-windows.yml`, which runs on `native/linux-windows` only.
- **Known limits.** No client says how many steps it plans, so an agent shows the steps done, and
  outlines of layers that do not exist yet are not drawn. Nothing was tried with a real agent; in a real
  window only the scripts of `parity/window` ran. With rulers on, the window buttons stay at their height while the tabs move 20 px
  down. A setting changed in one window folds the left panel of another that never folded its own.

### Fixes of the audit

An audit of milestones 0 to 3 found places where the port differed from the web app. Rules that come
with the fixes:

- **Scene graph.** `graph.images` is `scene_graph::scene::images::Images`: a checkpoint shares the
  images instead of copying them. A step of the MCP host's history is pushed with
  `SessionHistory::record`, which keeps the last 200.
- **Nested layers.** The CLI runs on a 1 GB stack and refuses a file nested too deep as the web app
  does. The desktop app and the MCP host open a `.pen` on their own stack; a very deep file was not
  tried there.
- **Real clock.** `PdfExportOptions::live` gives a PDF its real date and identifier in every shipped
  program and `None` where no random source is installed (`use_random_uuids`), so a replay keeps the
  recorded clock. Only `EditorSessionHost`, which the transcript tests run, pins the clock and the
  random numbers (`core_editor::e10::set_now`); the window's sessions have the real ones.
- **Path operations.** The outlines of the SVG and PDF export come from the renderer. `path-ops` has
  31 cases.
- **Takeover (ADR-077).** `shared/webview-storage` reads the old webview's files, `shared/takeover` holds the rules,
  `desktop/src/shell/takeover.rs` runs it and shows the cards. `takeover.json` beside the stores says what is done. Only
  the released app does it by itself; another build needs `PAIRDRAW_TAKEOVER_FROM=<webview profile>` or
  `PAIRDRAW_TAKEOVER_BETA=<beta's folder>`. The full-disk test needs root for its small disk and is run by hand:
  `cargo test -- --ignored` in `shared/takeover`.
- **MCP program.** Every package holds `pairdraw-mcp` (`pairdraw-native-mcp` in a beta). The app copies it to
  `<local data>/<identifier>/bin/pairdraw-mcp` at each start, and the entries of AI clients name that copy, so an update
  or a moved app does not break them. Uninstalling leaves the copy; it then answers that the app does not run.
- **JSON.** `desktop`, `app` and `mcp` build serde_json from `rust/serde-json` (ADR-078); a crate beside them that
  gets a workspace of its own and ships needs the same `[patch.crates-io]`.
- **`/rpc`.** `font-status`, `query` and `tokens` give their real answers (`core_rpc::execute`). The web app sends `{}`;
  `core_rpc::web_app_result` keeps that for the recorded comparison only.
- **Linux packages.** They carry `libxkbcommon-x11` for a system that has none, because the updater of 0.22.5 installs
  without fetching dependencies; `desktop/src/xkb.rs` starts the program again with it only there.
- **MCP server.** `origin_guard` stands in front of every route; `/rpc` checks the token before it
  reads the body. A call of a server that shares only the selection is limited in the host
  (`mcp/host/src/selection_scope.rs`); which argument names a merged tool's action is known in one
  place, `policy::is_selection_scope_call`. An old tool name in the disabled list switches off the
  action that replaced it (`policy::MERGED_TOOLS`). A read may take 20 s, an edit 120 s. The agent's
  selection and the person's are one.
- **After an edit.** Instances follow their component and connectors stay routed once an edit is over
  (`core-editor/src/follow.rs`, `Editor::follow_edits`), as the web app does in a microtask. In the desktop
  app every path that edits, saves, draws or undoes reaches `App::catch_up`; one that does not saves an
  old route. A connector's route is saved whole (ADR-071). `desktop/tests/save_parts.rs` with the fixture
  `parity/fixtures/save-parts.fig` compares what a save keeps with the web app.
- **draw.io.** A page that cannot be read fails the whole read (`e9::read_drawio_document`), and every
  file goes through `read_draw_io_bytes`, so an exported `.drawio.svg` or `.drawio.png` opens too.
- **Big `.pen` files.** `will_change_node` copies a layer only for an observer that takes the copy.
  20,000 layers load in 3.2 s instead of 231 s. `info` of the CLI takes 4.0 s, the web app 3.7 s of
  processor time on several cores: each layer passes through marker JSON twice.
- **Quitting.** The app ends with `desktop::end::end_process`, never with `std::process::exit` or a
  return from `main`: their C++ destructors crash a thread that still uses Skia
  (`desktop/tests/quit.rs`).
- **Recordings.** `sh rust/tools/recordings.sh check` fails when an input is missing from its recording
  or a function never succeeds in it; run it after `check-shared.sh` and before the gates.
  `tools/recordings-exceptions.txt` holds the exceptions with their reasons. One `cases.jsonl` stays under
  512 MB, the longest string node reads. `sg-features-inputs-rs` (426 cases) and `fig-graph-inputs-rs`
  (1588) hold the rest of their sister crates' inputs for that reason. Both match every case; their gates
  fail, because their port is the sister crate's file and because of one ill-formed or impossible held-out
  input each. `design-jsx-graph-rs` differs in 8 of 1628 cases, the key order of a colour that only the
  inputs hold.
- **Time zone.** The flows are recorded and run at +09:00, whatever the Mac's zone is.
- **Files the CLI writes.** `fsx::write_file_atomic` follows a link and keeps the file's mode.
- **What the Rust CLI lacks.** 27 of the 157 tools `tool list` names, on a file; the running app
  answers them. Also `export` to video and Storybook (ADR-007) and an HTML or JSX export of a
  boolean operation whose outline the file does not hold. `rust/app/tests/record.ts` records what
  the TypeScript CLI prints for the rest, and `tests/recorded.rs` compares it.
- **Known differences.** One text layer of the audit (`text-7.2`, at most 34 levels), the wording of
  a JSON error in a damaged `.pen`.
  The renderer's caches (`renderer/src/cache.rs`) have the web app's limits; only decoded images may take
  512 MB instead of 128, and those drawn in the last ten seconds always stay.

## State on 2026-12-24 (milestone 4 built, waiting for the owner)

- **Counts.** MCP transcripts 1027 match / 2 differ of 1029 (the lossy `export_image/rand_5` and
  `rand_10`, in the stdio test too), nothing unported. Editor drivers E1
  1016, E2 1649, E3 1611, E4 1020, E5 1980, E6 1440, E7 1506, E8 897, E9 5659, E10 1959, E11 1654;
  `core-vector-rs` 10,395, `canvas-input-rs` 699, `core-library-revision-rs` 724,
  `app-design-extras-rs` 545, `app-icons-rs` 430. Interaction flows 53 of 53 (`parity/flows`: core
  25, libraries 2, menu 13, ui 13). Web app surfaces: `parity/surfaces-panels.md` (164 of 164) and
  `parity/surfaces-editor.md` (111 of 115: 2 partial, 1 removed, the update check missing).
- **Closing gates.** Of the 102 proof crates whose source changed since milestone 3, 99 pass
  `rust-anything gate`. `app-collab-extras-rs`, `app-design-extras-rs` and
  `dom-css-vue-session-rs` differ only on held-out inputs that are ill-formed (known limits below).
- **New crates.** `shared/canvas-input` (gestures, snapping, handles, vector and text editing by
  mouse; the app's only canvas input), `shared/app-icons` (icon picker). In `rust/desktop`:
  `src/shell/canvas_input/`, `src/shell/{paint,variables,components, prototype}/`, one module and
  one `ui/*.slint` file per surface; the first line of each names the Vue file it ports.
- **Rules a change must keep.**
  - Key presses pass `shell::keys::before_key` before Slint sees them. A menu shortcut is off while
    a text field has the focus or something covers the canvas (`src/menu.rs`; `typing`,
    `history-held`, `keys-held` in `ui/app.slint`). The shortcut sheet is built by
    `Shell::shortcut_sections` and `tests/keys.rs` presses every row.
  - A key reaches the shortcuts as the character `keys::own_character` gives it, not as what the layout or Option
    types. `tests/keys/catalogue.rs` presses the default keys of every command; one without a key goes into its
    `WITHOUT_A_KEY`.
  - A new command gets its default key in `ui-commands/src/keymap.rs` and nowhere else; a menu entry
    this app leaves out goes into `menu::REMOVED`.
  - A flow step only one app can play goes under `web:` or `native:` (`parity/flows/SCHEMA.md`); the
    checkpoints stay outside.
  - Settings: the pages and their rows are data (`src/shell/settings.rs` and `settings/`), drawn by
    `ui/settings.slint`; its controls are in `ui/settings-parts.slint`.
  - A web font is asked for through `web_fonts` (ADR-067), never fetched on the window's thread.
  - A text field that commits when it loses the focus tells `Typing` (`ui/typing.slint`), so that
    `Shell::leave_document` can keep what was typed for the right document.
  - A new dialog puts its content in `DialogKeys` (`ui/dialog-keys.slint`), which keeps Tab inside
    it.
  - Measuring the text of a layer made after its page opened needs `render.prepare` first: a page
    loads its fonts when it opens.
  - No fixed English on the screen when the catalog has the message: `Lang.t("namespace", "key",
    "English")` in Slint (`Lang.count` and `Lang.fill` for plurals and slots), `text_or` in Rust.
    A text the catalog lacks goes into `ui-theme/src/native_messages.rs` in all nine languages.
    A text with a number uses `counted(..)` there. Keys are printed through `keymap::in_words`: the
    interface's fonts have no sign for Return, Tab, Page Up and the like.
    `tests/language.rs` checks the places in its `PLACES`; a new `--shot` state belongs there.
    `--shot` takes `--locale <code>` and `--texts`.
  - An opened `.fig` keeps its archive (`Document::tracker`): a page is read out of it when
    something needs its layers (`App::prepare_page`), and a save rewrites only the changed records.
    Code that reads or writes a page the person may not have shown yet calls `prepare_page` first;
    a format written from the whole graph calls `Document::load_all_pages`. Test:
    `tests/fig_pages.rs`, flows `core/F25` and `core/F26`; the flow runner compares every page.
  - The canvas keeps the scene of each visible pane (`kept.rs`) and redraws only the area of changed
    layers (`reach.rs`); a pan is a full draw. Whatever changes the scene without a node event must
    be in `kept::Look`, or call `CanvasRender::forget_scenes`. A new effect, or a layer that draws
    farther than its box, must be added to `reach::margin` or `own_box`. Test: `tests/kept.rs`.
  - `stale::content_changes` stays the same only for the fields in `changes_looks_only`; a field that
    a walk for fonts or variables reads must not be added there.
  - The files a `.pen` names are read through `core_editor::e9::ConfinedFiles`, the web app's folder rules; only the
    CLI has the rule of its TypeScript original. `.pen` text without a file reads none (`Document::open_pen`).
  - `App::revision` is the one count of changes: autosave, recovery, drafts and the unsaved mark go
    by it. A change outside the undo history calls `App::mark_changed`.
  - Code that brings another tab or document to the front calls `Shell::leave_document` first. A
    closing document is settled first (`Shell::settle`).
  - An agent and the person share the undo history; an agent steps back only its own steps, named
    `Agent: <tool>`. The stdio server keeps its own history.
  - Every `animate` multiplies its duration by `Theme.motion`.
  - A build with `PAIRDRAW_DATA_ID=<id>` keeps its data folder, keychain service and agent folder
    apart from the installed app; the HTTP port 7600 is still shared.
  - A program that opens documents calls `use_random_uuids` (ADR-063) and writes `.fig` through
    `fig_write_runtime` (ADR-065).
  - The design check runs on a thread over `scene_graph::scene::reading_copy::ReadingCopy`, copied 4
    ms at a time; tests and pictures that need its result call
    `shell::design_check::finish_design_check`.
  - Numbers in fields use a face of their own with tabular figures (`ui/fonts`), because Slint sets
    no font features.
  - Styled text in Slint has no line height, so comments with Markdown use a copy of Instrument Sans
    with line gap 234 (`ui/fonts/InstrumentSansComment-Variable.ttf`), 16 px at 11 px.
  - On macOS `exists` of the keychain backend reads attributes only, with the system's prompts off
    for the whole process; a mutex keeps the other calls out meanwhile.
  - `assets/demo.fig` is a copy of the generated `public/demo.fig`; copy it again when `bun
    tools/generate/demo/src/cli.ts --force` changes that file.
- **Recipes.**
  - Desktop tests: `cargo test --release --manifest-path rust/desktop/Cargo.toml` through
    `tools/build-slot.sh` with `rust/desktop` as the last word (two desktop builds and three others
    at once; `BUILD_FIRST=1` goes to the front). Pictures: `pairdraw-desktop --shot`. Flows: `sh
    rust/parity/flows/run-rust.sh`.
  - An app to double-click: `rust/desktop/packaging/macos/bundle.sh <built program> <folder>` makes
    "Pairdraw Native.app" (own identifier, ad-hoc signature, offered by Finder for `.fig`,
    `.jam` and `.pen`). It needs `bun run generate:icons --target desktop` once. Build the program with `PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native`, so it never
    opens the installed app's data. `bundle.sh` refuses a build without that id. Not a release: no Developer ID, no notarization.
  - A release: `.github/workflows/build.yml` puts the native app in the packages 0.22.5 had (`tools/release/release-packages/README.md`).
    The version comes from the root `package.json`; `bun run version:set` writes it here too.
  - `core-editor-*` and `canvas-input-rs` gates in a worktree need the `node_modules` links of the
    root and of each `packages/*`, `parity/node-tools.sh` and `TSX_TSCONFIG_PATH`. `canvas-input-rs`
    also takes `--import=$PWD/rust/parity/canvas-input/loader.mjs`; record it with `--count 0
    --inputs rust/parity/canvas-input/inputs.jsonl`. E10 records with `--allow-dropped 1`, gates
    with `--accept-dropped 1`.
  - `tools/recordings.sh unpack` unpacks every recording (5.5 GB).
  - Inputs that once failed a gate are kept in `parity/core-engine/e10/found-inputs.jsonl`.
  - The `core-editor-*` and `fig-clipboard-encode` gates need `--import` of `parity/raw/load.mjs`
    and `--conditions=bun`; every gate runs with both. After them come the unit's own loaders in
    `parity/<unit>/` (`app-browser`: `preload.mjs`, then `webview-loader.mjs`; `app-clipboard`,
    `app-libraries`: `loader.mjs`; `app-collab-extras`, `app-documents`: `vue-loader.mjs`;
    `app-design-extras`: `design-loader.mjs`; `desktop-media`: `mocks/hook.mjs`) and
    `parity/ids/load.mjs` for `pen-graph-rs` and `pen-ops-rs`. Without them held-out inputs differ
    although the port is right.
  - `root` in a crate's `rust-anything.json` is relative. An absolute one makes a gate in a worktree
    load half of the original from another tree, and texts measure differently.
- **Known limits of the engine**, each drawn only by some gate seeds: coordinates near 1.8e308
  overflow (a `canvas-input` pointer; `ui-commands-rs` seed 263682477, that many link targets; E9
  writes `null` where TS writes `Infinity` in a draw.io file, seed 551210); E3 seed 61507329 (paste of a corrupted clipboard); E10: a connector attached to its
  own line, the wording of static XPath errors, an empty pause and resume pair in the undo recorder
  for an icon render; the token reader accepts some ill-typed documents (a null id, a missing name)
  at which TS throws a TypeError; `fig-clipboard-encode` with a paste id of NaN
  (`shared/kiwi/src/encode.rs` refuses it, TS writes 0); `desktop-services-rs` with a malformed
  recovery source, a misspelled field or two documents of one id; E4 `createVariations` with a count
  of 1e-7; a script with a misspelled or ill-typed field in `app-collab-extras-rs`,
  `app-design-extras-rs` and `dom-css-vue-session-rs`; a grid line of 2^31 in `yoga-rs`, at which
  Yoga aborts and the port answers.
- **Different from the web app.** New split views copy the pane's zoom and place only. Notes for AI,
  statuses, variations, Slides and the AI chat are dropped (ADR-002, ADR-007). Pasted layers bring
  their images along. The path hatch of a region shows right after the double-click, in the web app
  at the next pointer move. In a live text field of a playing prototype, text from an input method
  shows only once committed, a number button steps once per press, the mouse selects nothing and its
  wheel changes nothing, the caret does not blink, a long text is neither clipped nor scrolled, the
  first Tab goes to the first control, and the focus ring is our own (blue, 2 px). A code word in a
  comment sits about 1 px low. A formula shows its references as pills only while it is not edited;
  while edited it is plain text in which the keys treat a reference as one piece.
- **By the owner's choice not the web app's (ADR-066).** The entries in `menu::REMOVED`, Settings,
  and shortcuts people can change.
- **Open.** The owner's: an update service with its signing key (Check for Updates), an SF Symbols
  provider, the tour (ADR-006 amendment). Not tried by hand: a file dragged from Finder, two windows
  on a screen, the keyboard checks in `rust/target/lanes/{lane-KEYS,u20-keys}.md`, online fonts from
  the real services, the menu bar in another language. Windows and Linux: see
  `docs/specs/native-linux-windows.md`.
- **Broken in the web app too:** a radio or toggle group freshly placed as an instance does not
  react while a prototype plays; its items name the layer they copy, so `behaviourControls`
  (`packages/scene-graph`, and its port) does not list them.
- **Wrong words in published commits**, left because history is not rewritten: `94f714c56a` ("allow
  Slint accessible-checked bindings") also holds the image AI, stock photo and vectorize UI (U8);
  `dfe4b58320` says OKLCH (the picker has OkHCL) and that the texture and noise effect rows are new
  (they were there before).
- **The SSD** unmounts when the charger is unplugged with the lid closed: macOS sleeps on battery
  whatever `caffeinate` says. Stop builds first, then compare the trees with their last backup
  before going on.

## State on 2026-12-19 (milestone 3 closed on the headless path)

- **Counts** (joint verify 11 on the committed tree): CLI Rust-only replay 809/809 (119 out of
  scope); MCP transcripts 942 match / 2 differ / 85 unported of 1029 (the 2 are the lossy
  `export_image/rand_5`, `rand_10`; the 85 are milestone 4); renderer tests 112; renderer parity
  lead 55, m3-ov 35, cov 2, gap1 3, gap2 8, fixr 3, web 2, `gap1c` probe exit 0; `pdf-parity` 24/24;
  `web_font_replay` 20/20; host lib tests 24; 246 drivers diff exact (E8 897, E10 1883, E11 1654,
  fig-graph 7519, sg-behaviour-spec 817, dom-css-project 801).
- **What closed it** (lanes WEB8 to WEB29, reviews REVZ3 to REVZ8): web fonts on the CLI and MCP
  product paths (ADR-051); one edit scope around every core tool call (ADR-055); one process-wide
  estimate face source and JS error class kept apart from its message (ADR-056); E8 text and range
  setters recorded on loaded fonts, `fontStyle` binding; `bakeAdjustedImages` for SVG and PDF
  export (ADR-058); malformed reader diagnostics in E11; stale gates repaired (below).
- **New crates.** `shared/bundled-fonts` (the five embedded fonts, copies checked against
  `packages/core/assets` by `check-shared.sh`, ADR-057); `shared/font-host-sys` (the HarfBuzz
  shims, `vendor/harfbuzz-15.0.0`, `build.rs`, `tools/gen-symbol-prefix.sh`, safe FFI wrappers;
  `core-font-host` has no build script and denies `unsafe`, ADR-059).
- **Gates.** Since 2026-12-13 nobody re-ran `gate`, and 8 crates had stopped passing it while `diff`
  stayed exact. Run `rust-anything gate` on every crate whose port or path dependencies changed
  before closing a milestone. Open held-out findings, out of scope by decision: E3 (a corrupted
  clipboard `blendMode`, ADR-029), `core-font-readiness-rs` (TS's process-global `fontManager`
  makes a script's result depend on earlier scripts in the same process: three TS runs in
  `rust/target/lanes/web27-scratch`), E10 (the 47 unported tools and open XPath messages, drawn
  only by some seeds).
- **Recipes learned.**
  - Host lib tests run in every regression with `env -u PAIRDRAW_RUST_FONT_RESPONSES`; a host
    test that touches process fonts holds `FONT_TEST_LOCK` (a session start resets them).
  - Re-recording never adds wildcards; compare existing CLI cases and `rust-anything.cases.json`
    entries by value against a copy taken before, and every old driver case byte for byte. A
    changed old case is allowed only when the driver now reaches a TS method it could not before
    (E8: 3 cases, listed in `rust/target/lanes/LEDGER-M3.md`).
  - Joint verify: `rust/target/lanes/run/run-verify.sh N` snapshots the tree into
    `rust/target/pdf-wt` and runs every suite (log `verify-jointN.log`); do not re-record while it
    runs, the drivers step reads the live recordings. Build slots: `rust/tools/build-slot.sh`,
    locks in `rust/target/slots`.
  - The omp model proxy rejects any text holding an image data URI: lane briefs say to filter
    base64 out of every read. Lanes run visibly in Herdr panes (`omp-spawn`); a read-only review
    can run on omp POWER-2 or a Sonnet subagent when agy has no quota.
  - The SSD dropped twice during the milestone; keep `git diff --binary HEAD` plus a tar of the
    untracked files in the scratchpad while a large tree is uncommitted.
- **Parked.** MCP `set_text_range_style` is not in the 38-tool manifest (CLI cases only); the connector
  label estimate is covered by a host unit test only; `check_responsive` and
  `replace_matching_properties` do not load tool fonts yet; adjusted-image filter values whose
  embedded raster drifts by 1 level are not recorded (ADR-058); Windows and Linux render
  calibration (MAP 3.1).

## State on 2026-12-15 (milestone 3 in progress)

- **Counts.** MCP transcripts 890 match / 2 differ / 85 unported of 977 (the 2: lossy
  encodes `rand_5`/`rand_10`; the SVG import cases match since 2026-12-16); CLI Rust-only replay 708/708; renderer parity (ADR-042) scene 55/55 and overlays 35/35 played exact, 55/55 scene
  PNGs byte-identical; path-ops 21/21 (31/31 since 2026-12-26); web fonts 20/20; `pdf-parity` 20/20.
  Drivers E2 1040, E5 1959, E6 821, E9 5588, E10 1845, fig-graph 3004, fig-patch 503 diff exact.
- **New crates.** `shared/core-export` (render nodes, `prepare_for_export`: settles only the
  faces of the `prepareIds` nodes, faces demanded while drawing settle for later renders in the
  session), `shared/core-pdf-export` (ADR-045; vendored `vendor/pdf/pdf.bundle.js.txt`, refresh
  with `refresh-pdf.sh`), `core-raster-export` gains `webp160` (ADR-046, symbols `pd_webp160_*`)
  and the scalar unpremul (ADR-047); `core-font-host` compiles a second, subset-only HarfBuzz
  15.0.0 in namespace `pd_hb1500` with a generated prefix header (ADR-048; regenerate with
  `tools/gen-symbol-prefix.sh`; Windows linking unverified). `.fig` text is shaped by `rust/renderer/src/text/shape.rs`;
  `core-text` owns `graphemes.ts` (unicode-segmentation over UTF-16 indices) and a generated
  `Emoji_Presentation` table at Unicode 17.0.0, the oracle Bun 1.4.2's version (regenerate with
  `rust/tools/unicode/emoji-presentation.py`); the `.fig` writer settles font digests (SHA-1) for
  loaded families (`rust/shared/core-export/src/fig_write.rs` since 2026-12-23).
- **Harnesses.**
  - Renderer: `rust/target/ra/release/renderer-parity <dir>`, count `grep -c ": exact$"`;
    dirs `rust/target/render-parity/lead` (55), `m3-ov` (35), `cov` (2), `gap1` (3), `gap2` (8),
    `fixr` (2: node-edit live shape with EVENODD regions and per-vertex radii; record with
    `sh rust/parity/render/fixr/capture.sh <dir>`, overlay JSON ids differ run to run);
    `gap1c` (colour, `PAIRDRAW_COLOUR_EMOJI=1` for capture and replay) is 0/3 with the cause proven by
    `rust/target/ra/release/gap1c-probe rust/target/render-parity/gap1c` (exit 0; ADR-050).
    Record the added sets with `sh rust/parity/render/<cov|gap1|gap2>/capture.sh <dir>` (hermetic
    fonts, private HOME); `.skp` and `.direct.rgba` repeat byte for byte, `scene.json` ids do not.
    `gap2` pins `nowMs` for the flashes and draws once more so a placeholder's font demand settles.
  - Path ops: record `sh rust/parity/path-ops/capture.sh <out>` (ADR-043 hermetic), replay
    `rust/target/ra/release/path-ops-parity <jsonl>`.
  - Fonts: `env -u CI bun rust/parity/fonts/record.ts --out <f>` writes
    `rust/parity/fonts/recorded.json`; replay `cargo run --release --manifest-path
    rust/shared/core-font-host/Cargo.toml --example web_font_replay`.
  - PDF: record `sh rust/parity/pdf/capture.sh [<out> [<prefix>]]` (pins `2026-01-02T03:04:05Z`,
    `Math.random` 0.5; Bun, so the oracle's math is JavaScriptCore's: ADR-045 amendment), replay
    `rust/target/ra/release/pdf-parity rust/target/pdf-parity/capture`. The MCP recording pins
    `2026-12-11T00:00:00Z`, offset 540, seed `0x12345678`.
  - MCP: `RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR=$PWD/rust/target/ra sh rust/tools/build-slot.sh
    cargo test --release --manifest-path rust/mcp/host/Cargo.toml --test transcripts -- --nocapture`;
    the TOTAL line is match / mismatch / unported, and the test fails while any mismatch is left.
    The recorder now writes `useMcpRoot`, the bytes of files a call writes (`writtenFiles`,
    compared by ADR-044 for rasters, byte for byte otherwise) and resets font state per case.
  - CLI: from a path without spaces (`ln -sfn <worktree> <scratch>/pdwt`) and with a private copy of
    the binary (another lane's build can replace `rust/target/ra/release/pairdraw` mid-run):
    `env -u CI PAIRDRAW_RUST_ONLY=1 PAIRDRAW_RUST_BIN=<copy> sh rust/ra.sh app replay . --build
    "sh rust/parity/cli-canon.sh sh rust/parity/cli-rust.sh" --json`.
- **Verifying a lane alone.** Lanes share one tree; to prove one lane's files, check out HEAD in a
  detached worktree under `rust/target/`, copy only that lane's files in, symlink
  `rust/target/skia-src` (no Skia rebuild) and the git-ignored `cases.jsonl` of the drivers you
  diff, and build with `CARGO_TARGET_DIR=rust/target/ra`; commit the files and the lockfiles cargo
  wrote there (`git hash-object -w` + `update-index`), so other lanes' edits stay out.
- **CLI re-record.** Recording new CLI cases re-runs every case and re-adds the 39 out-of-scope
  cases at the top of `rust/app-cases`: move them back to `rust/app-cases/out-of-scope/` and out
  of `rust-anything{,.cases}.json`, then review the whole `rust/app-cases` diff.
- **Never** install a process-wide measurer (`install_shared`) inside an MCP session: a replay
  thread leaked it into later cases (24 mismatches); sessions own a `FontHost`.
- **Lossy amplification.** `export_image/rand_5` (WebP) and `rand_10` (JPEG): the pixels before
  encoding are within ADR-040, and TS's own picture played on Skia m158 encodes to Rust's bytes;
  lossy compression grows the 1-unit drift past 2. They stay recorded mismatches.
- **agy quota.** On a 429, a relaunch stays on the same account; switch with
  `agyp use best --refresh` run through `hc exec` (PATH must include `~/.local/bin`), which
  refuses while any agy process runs (another session's too: ask before closing it).

## State on 2026-12-14 (milestones 1 and 2 closing)

- **Inventory.** `rust/target/lanes/openinv/inventory.sh` lists everything still open by the
  owner's rule (js_only, `--keep`, loosened recordings, `Unported` returns, non-exact diffs, guide
  lines, TS units no crate ports); `lane-OPEN-INVENTORY.md` holds the run and
  `lane-M2-JSONLY.md` / `lane-M2-UNITS.md` / `lane-M1-LAST.md` classify every row with a checked
  file:line (`m2jsonly/check.sh`). Result: milestone 1 has no open row left except the two
  streaming-parser exports ADR-002 drops; milestone 2's js_only rows are served (229), milestone 3
  (131), milestone 4 (78) or ADR-dropped (11); the 70 that were not ported are ported or
  reclassified with evidence (lanes M2-PORT1, M2-PORT2).
- **New gated crates:** `sg-random-rs` (294), `sg-plugin-fields-rs` (590, agent notes and the
  script schema), `dom-css-components-rs` (541), `dom-css-react-session-rs` (360),
  `dom-css-vue-session-rs` (120), `core-code-tokens-rs`; `core-vector-rs` grows to 10279 with the
  vector part edits.
- **Closing sweep** (`rust/target/lanes/lane-SWEEP.md`): all 231 gated crates build and diff
  exact, 344,524 recorded cases (the closing review found `fig-container` and
  `fig-clipboard-encode` outside the `-rs` list; both diff exact, 70/70 and 38/38, so 233
  crates and 344,632 compared cases), none loosened beyond `messages`, none "changed since it was
  recorded"; the core-editor slices E1b, E2, E4, E6, E9 and E11 were re-recorded at unchanged
  counts. `check-shared.sh` passes 88/88 shared crates, `rust/app` and `rust/mcp` compile, the
  MCP host transcript test passes, and the CLI Rust-only replay is 655/704 (the 49 left are
  milestone 3). A fresh E9 diff found the `.fig` patch path refusing `ioSetImage` and
  `setAnnotationCategories`; both are ported.
- **`Unported` left in Rust code:** text shaping in `.fig` write/patch, E5 TEXT booleans and E6
  path text (milestone 3, the font host); the MCP host's app-only commands (milestone 4); the E8
  branches only a script can reach (ADR-004, table in `lane-UNP-EDITOR.md`).
- **Recipes added.** The count of a re-record must not drop (never `--accept-smaller-recording`
  to get under it). Every `bun` step runs under `env -u CI`: with `CI` set, Bun prefixes
  `console.log` with `[log]` and citty prints raw markdown. `sg-comments-rs` diffs with
  `PAIRDRAW_PIN_RANDOM=1`; `design-jsx-overrides-rs` and `sg-instances-graph-rs` with
  `TZ=Asia/Jakarta`. A `cases.jsonl` over 50 MB is packed and git-ignored before the commit
  (GitHub refuses files over 100 MB). The E10 record recipe is in `lane-M2-XPATH.md` ("Corpus").
- **Real-app MCP recordings** (`parity/mcp/app-record.ts`): Chromium's child processes cannot
  start inside the agent session (`bootstrap_check_in ... MachPortRendezvousServer` fails, with or
  without the sandbox), so name the headless shell to run as one process:
  `PAIRDRAW_RECORD_CHROMIUM=<ms-playwright>/chromium_headless_shell-<n>/chrome-headless-shell-mac-arm64/chrome-headless-shell env -u CI bun rust/parity/mcp/app-record.ts --out <dir>`.
  In one process the app's `enumerateDevices()` killed the browser; the recorder passes
  `--use-fake-device-for-media-stream`. Run one recorder at a time (they share ports 1420/7611 and
  the scratch home) and prove determinism with two runs and `cmp`, not `--repeat` (a second pass
  in one session grows the document past the 10000-node edit limit). Recorded 2026-12-14:
  `history` 47 cases, `list_documents` `valid_default`. A real-app case either seeds the core
  tool the app knows (`label_set_fill`, `label_record_design_decision`) or calls the
  consolidated tool, which the shim's app mode sends to the app as its one core step
  (`appearance_fill_undo`, `action_record_undo`, ADR-038); the undo reply's label is the proof.
- **Pushing:** this worktree sets `lfs.<mine>/info/lfs.locksverify false`; the LFS lock check
  failed TLS verification from the agent session and no LFS file is pushed from `rust/`.

## State on 2026-12-13 (milestone 2 on the headless path)

- **Where M2 stands** (numbers in MAP rows 2.1-2.4): editor slices E1-E11 recorded and gated
  (E2 is exact since ADR-035); CLI Rust-only replay 653/700, every other
  case classified as milestone 3 or accepted gold (`rust/target/lanes/lane-CLI9.md`); MCP 681 of
  935 transcripts match end to end, 30 differ only in E6 text height, 224 need milestone 3/4 or a
  real-app recording (`history`). What M2 still owns is the `Unported` list below.
- **New gated crates since 2026-12-11** (each `diff` N/N `comparison: exact`, gate passed; record
  and gate with the node args in "Recipes" below):

  | Crate | Unit | Cases |
  |---|---|---:|
  | `core-editor-e1-rs` ... `e11-rs` | editor slices (`parity/core-engine/eN`) | see MAP |
  | `core-library-revision-rs` | library revisions, hashes, `serialize_typed_revision` (`shared/core-library`) | 641 |
  | `core-diff-documents-rs` | document diff (`shared/core-diff-documents`) | 30 |
  | `core-design-tokens-export-rs` | DTCG export (`shared/design-tokens/src/export.rs`) | 278 |
  | `design-jsx-transform-rs` | sucrase/acorn transform in the sandbox | 654 |
  | `design-jsx-render-rs`, `design-jsx-extra-ops-rs`, `design-jsx-render-graph-rs` | render path, helpers, printers, reconcile | 335, 784, 236 |
  | `dom-css-jsx-source-rs` | static JSX source reader (`shared/dom-css-jsx-source`) | 365 |
  | `dom-css-graph-async-rs` | `htmlToSceneGraph`, `tailwindHTMLToSceneGraph`, `designDocumentToSceneGraph` | 346 |
  | `tailwind-compile-rs` | Tailwind v4 compile in the sandbox | 229 |
  | `mermaid-parse-rs`, `mermaid-layers-rs` | Mermaid grammar + builder, layers (`shared/mermaid`, `shared/core-mermaid-layers`) | 546, 598 |
  | `sg-extra-rs` | 53 more SceneGraph exports | 530 |
  | `arrange-boxes-rs` | ELK arrange (`shared/core-arrange`) | 175 |

- **Recipes.** Core-editor crates record and gate with the tsx loader, `raw/load.mjs` and
  `--conditions=bun` only; the ids hook (`parity/ids/load.mjs`) is for the pen crates, and handing
  it to a core-editor crate shifts component property ids. Gates and records of `core-*`, `fig-*` and `dom-css-*` drivers need
  `TSX_TSCONFIG_PATH="$PWD/tsconfig.json"` (without it tsx loads a second module graph:
  `ERR_MODULE_NOT_FOUND` or random ids); the pen crates also need
  `--node-arg=--import=$PWD/rust/parity/ids/load.mjs`. Build only in the main tree through
  `build-slot.sh`: a gate inside a temporary worktree builds a crate-local `target/` (2+ GB per
  crate) and a sweep that way filled the SSD on 2026-12-12. The `fig.kiwi` schema lives as Rust
  source (`shared/fig-kiwi/src/fig_schema.rs`, regeneration recipe inside); an `include_*` of a
  data file fails gate's `runtime` check. The MCP e2e test takes `PAIRDRAW_REPLAY_ROOT` and
  normalizes recorded absolute paths. E11's pool reads the slice pools, so regenerating its inputs
  after a slice change re-checks the cross-slice differences; each mixed script holds at most one
  deferred read (TS settles several in promise order).
- **`Unported` closed on 2026-12-13** (lanes UNP-A to UNP-D, FIX6): `.fig` write of page
  backgrounds, canvas guides, annotation categories, component behaviours and images; E8 variant
  name sync, variable-bound paints, noise/texture effects, image/video paints, sticky and
  shape-with-text text, text character bindings; E7 bound-icon redraw; E5 vectorize placement;
  E10 XPath syntax-error text and image URL fetch; E11 capture session and `info` diagnostics.
  What stays is milestone 3 (shaping, measurement, raster, the font host), values the TS types
  forbid (ADR-029), E10's AI tools and 7 XPath static-error messages.
- **Exact ports landed 2026-12-13:** `shared/yoga` (ADR-035; `yoga-rs` 3456/3456, E2 1040/1040;
  after the speed work a layout takes 2.72 ms vs taffy's 3.10 ms, with `yoga-rs` 3456/3456 and E2
  1040/1040 unchanged; a repeated layout ~1,000x faster from the measure cache; lane `lane-YOGA.md`), `shared/parse5` (ADR-036;
  tokenizer fuzz 4018/0, tree fuzz 6011/0, `html-dom` on it, html5ever gone; `lane-HTML.md`), the
  MCP `history` tool on the app's `undo`/`redo` RPC, recorded against the real app
  (`rust/parity/mcp/app-record.ts`: dev server with an isolated env, fixture fulfilment, agent and
  `document_id` injection, session identity normalised, two runs compared with `cmp`; a transcript
  line may carry `seed` RPC requests that both replays send first).
- **Milestone 1 closing (owner, 2026-12-13):** every row 1.x item still open is listed in
  `rust/target/lanes/lane-M1-INV.md` (~294 h) and split into lanes M1-A to M1-F; milestone 2 is
  called done only after them.
- **Open differences no recorded case reaches:** `fig-graph-rs`'s `materializeInstance` on the
  shared empty overrides failed once in the sweep and not in 10 later gates; a duplicate-id
  `select` (E8) did not reproduce in 16 probes; a nested-only unknown key in a pasted clipboard
  record is not detected (E3). The E10 `render`, text and font tools are ported (milestone 3,
  lane E10R); E10 installs its own pure-sfnt measurer only when no host measurer is installed,
  so the CLI keeps the font host's measure.
- **MCP recordings:** `history`, `browser`, `document` and `list_documents` transcripts hold the
  fake RPC server's answers (`startFakeRPCServer`); they judge the shim, not an engine, and need a
  re-recording against the real app before their tools can be ported.

## State on 2026-12-11 (milestone 2 started)

- Owner gates answered (ADR-031, ADR-032): out-of-scope CLI cases moved aside, `.fig` CLI cases
  compare a decoded dump, the Core engine is ported in driver slices, layout differences go into
  one list the owner approves. The MCP surface spec is a draft
  (`../docs/specs/rust-mcp-surface.md`); row 2.4 waits for its approval.
- **CLI recording:** 692 cases (731 minus 39 in `app-cases/out-of-scope/`), replay 692/692 against
  the TS original. The recording's `run` is `sh rust/parity/cli-canon.sh sh rust/parity/ts-cli.sh`:
  the wrapper replaces each written `out/*.fig` with a canonical dump (`parity/fig-dump.ts`:
  decoded canvas message, `meta.json` without `exported_at`, blobs as size + sha256, fresh session
  ids as `S1, S2, ...`). Replay a Rust build with `--build "sh rust/parity/cli-canon.sh <binary>"`.
  The invalid-format error and the global help still name `storybook`, `gif`, `mp4`: the Rust CLI
  prints them as recorded or those cases are re-recorded once the names go.
  `rust/obligations-source.toml` lists 26 commands and 197 `<command> --flag` entries.
- **Core engine (row 2.1):** slices E1-E11 in MAP. E1 is in `shared/core-editor` with the drivers
  `parity/core-engine/editor.ts` (E1a) and `e1b.ts`, both on `editor/ops.ts`. Recipe for a slice
  lane (`research/core-engine.md`, "Recipe for slice lanes"): own TS driver chaining `runEditorScriptWith`, own `src/<slice>/` module with an `ops`
  function, one `mod` line, one `Editor` field, one `Act` variant and arm in `lib.rs`, a driver
  crate whose `port.rs` calls `core_editor::driver::editor_ops(.., Some(core_editor::<slice>::ops))`.
  Record and gate core-engine drivers with `TSX_TSCONFIG_PATH="$PWD/tsconfig.json"` plus the tsx,
  `?raw` and `--conditions=bun` node arguments (tsx otherwise resolves `#core/...` wrongly from the
  driver folder). Ops that reach a later slice return `Unported: <what> (slice En)` on the Rust side
  only where no recorded case reaches them. `documentKind`/`documentColorSpace` live on the Rust
  editor for now; they belong on `Graph`.
- **Graph-taking exports of the format packages as driver ops:** `pen-ops-rs` (392/392; all pen
  exports but `readPenFile`), `pen-graph-rs` (1688/1688, now with `fonts`, `imports`, library
  roots), `fig-graph-rs` (432/432, 23 of 29; `Graph` gained `annotation_categories`,
  `record_written_bound_paints` is `pub`), `fig-style-runs-rs` (1191/1191), `dom-css-graph-rs`
  (1759/1759, packed), `design-jsx-graph-rs` (201/201). New shared crates: `fig-font`,
  `fig-style-runs`, `fig-graph`, `dom-css-graph`, `design-jsx`, `core-editor`.
- **Driver script trap:** `sg-script` ignores unknown op keys, so `createNode` with `fields`
  instead of `overrides` (or `updateNode` without `changes`) silently does nothing, and a fresh
  graph allocates `0:0` root, `0:1` page, `0:2` internal page, so the first created node is `0:3`.
  The first fig graph inputs fell into both; every committed driver's inputs were checked on
  2026-12-11 and use the right keys. Making `sg-script` reject unknown keys is open.
- `dom-css-graph-rs`'s gate reads the export line recorded in `rust-anything.json`: keep `line`
  equal to `runDomCssScript`'s line in `graph.ts` after editing it. `pen-ops-rs` parses scripts
  as plain JSON on both sides (no marker revival).
- The `sg-variable-ops` `unknown mutator` errors now keep lone surrogates (U+FDD0 spelling);
  `sg-instance-ops` had no such error.
- agy (`gemini-4-neon-medium`) ran out of quota after about an hour of two lanes; its stopped
  lanes left partial work, so a lead restores the touched shared crates before other lanes build.

## State on 2026-12-10 (milestone 1 holds closed; SceneGraph slices S1 to S7 done)

- The owner took the lead's recommendations on every hold (ADR-021 to ADR-025). ADR-026 records how
  shared crates are checked. ADR-027 to ADR-029 (accepted 2026-12-10) set the SceneGraph plan
  (`../docs/specs/rust-scene-graph.md`, evidence in `research/scene-graph.md`, slices in `MAP.md`
  row 1.6). S1 is done.
- Shared crates (`rust/shared/`, ADR-021/026): `fflate` (0.8.3), `svgpath` (2.6.0), `culori`
  (4.0.2), `xmldom` (0.9.12 `text/xml` with a throwing handler; no HTML mode, locator or
  recovery), `js-object`, `js-json`, `js-value`, `emit`, `destr` (2.0.5), `valibot` (1.5.0: the sync schemas including `lazy`, the pipe actions including `minEntries` and
  `maxLength`, `strictTuple`, message functions on schemas, `safeParse`/`is` and issues the ported exports use; object keys are UTF-16, so a lone-surrogate key survives; no async or message stores), `sg-css` (postcss-value-parser and
  the scene-graph CSS helpers), `sg-parse-path`, `core-svg-paint`, `core-svg-element` (the xmldom element walkers and
  `parseSVGFragment`), `scene-graph` (the typed
  `SceneNode` and the typed `Graph`; it depends on `sg-shaders` and `valibot` for shader uniform
  bindings), `sg-script` (the S1 driver's op interpreter, with the
  `ExtraOps` extension point for slice drivers), and the scene-graph leaf ports `sg-color`, `sg-font-style`, `sg-gradient`,
  `sg-vector-network` (their napi crates `sg-color-rs`, `font-style-rs`, `sg-gradient-rs`,
  `vector-network-rs` are now thin layers), `kiwi` (the Kiwi decoder: binary schemas, compiled message decoding, `decodeWhole`), `jsdiff` (jsdiff 8.0.4: line diffs and unified patches for `jsxPatch`), `sg-shaders` (the shader paint schemas and the pure model
  helpers `fig-images-rs`, `sg-shaders-rs` and `design-jsx-paints-rs` share), `sg-variable-ops`
  (the S3 driver ops, chained by later slice drivers), `sg-instance-ops` (the S4 and S6 driver
  ops, chained the same way), `core-rpc` (the read commands of `/rpc` on JSON arguments and answers, over
  `core-editor`'s; `tests/record.ts` records the TS answers its test replays), `fig-image-walk` (the image-reference walk of `fig-images-rs`),
  `sg-order-keys` (the order-key code of `order-keys-rs`), `drawio-read` (the reader of
  `read-rs`), `fig-paint` (the paint conversion of `fig-paint-rs`), `fig-vector` (the vector code
  of `fig-vector-rs`), `core-tool-color` (`parseToolColor` and
  `parseOptionalToolColor`, shared by `core-tools-rs` and `core-gradient-css-rs`), `pen` (`.pen`
  comment stripping, V8's `JSON.parse` messages, the `.pen` document schema, `readPen` into the
  graph, `writePen`, the icon helpers `assets-rs` uses), and `sg-images` (the image-header reader
  `sg-images-rs` and `pen` share). `svgpath` also mirrors the transforms, `toString` and `round` (with a `to_fixed` that
  matches JS `toFixed`); `culori` also has the rgb-to-hsl/hwb/lab/lch/oklab converters;
  `scene-graph` also spells the instance field lists (`instance_fields`, ADR-022). Check every change with
  `sh rust/tools/check-shared.sh rust/shared/<crate>`.
- Holds closed and committed (each `diff` N/N, `Gate passed.`, `comparison: exact`): `fig-rs`,
  `inflate-rs`, `emit-jsx-rs`, `fig-font-rs`, `assets-rs` (removed inputs restored),
  `dom-css-react-rs`, `sg-parse-path-rs`, `read-rs`; new: `sg-color-rs`. `estree-rs`,
  `emit-jsx-rs` and `sg-css-rs` now build on shared crates and still pass. `write-rs` removed
  (ADR-025); the `ids-rs`, `sg-components-rs` and `sg-text-rs` scaffolds removed (ADR-024/025).
- No crate is held: `fig-images-rs` and `core-figma-api-rs` pass gate on `shared/valibot` and the
  shared instance field lists.
- Verification: `bun run check` exit 0 after the shared-crate and driver commits.
- Later on 2026-12-10, up to ten Opus lanes (owner's cap since then: five) ported the plain-value
  helpers of `packages/core` (46 `core-*` crates) and the milestone-1 leftovers (`sg-formula-rs`,
  `pen-write-rs`, five `design-jsx-*` crates), each `diff` N/N and `Gate passed.` with
  `comparison: exact`, rechecked by the lead. New shared crate: `js-value` (JS value semantics:
  coercion, `+`, comparison, number formatting). Most core units keep every export in TS because
  it takes an `Editor`, `EditorContext`, `SceneGraph` or `SceneNode`; those wait for the graph.
- S1 done: the typed `SceneNode` (`rust/shared/scene-graph/src/types`, ADR-029) and the typed
  `Graph` (`src/scene`, ADR-028) are committed. `sg-core-rs` ports the S1 driver: 930 cases,
  `diff` 930/930 exact, gate passed with no `--accept-*` flag. Cloning a layer into its own
  subtree, where TS overflows V8's stack at a depth that changes between runs, is refused by both
  drivers since ADR-030 (`2a323bfe96`), so the earlier known difference is gone. The S0 spike is retired, and the op interpreter
  lives in `rust/shared/sg-script` for the slice drivers.
- S2 done: `sg-spatial-rs` 661/661, gate passed (hit testing, coordinate readers, bounds and
  visual bounds, snap, group bounds, draw order, comments, guides); `sg-geometry-rs`,
  `arrow-caps-rs` and `ancestor-turn-rs` take their arithmetic from `scene/geometry/`. `sg-script`
  keeps `-0` in node fields and gives slice ops node events (`Script::record_node_events`,
  `take_recorded`, `with_slice_state`). S5 done (plugin data, statuses, design memory, behaviours,
  icon model with `iconGlyph`/`isIconModified`, OkHCL, FigJam, shared styles, resize, scaling,
  layout and guides, connectors with routing, polygons; `sg-features-rs` 846/846); vector regions
  keep their stored key order (ADR-029). S4 done: instances with sync and swap, components, slots with their writers, the slot claim
  undo snapshots and `slots/owners.ts`; S6 adds variations and scaling on instances
  (`sg-instances-graph-rs` 1039/1039, gate passed twice); an empty `instanceOverrides` is the shared empty override state, as
  `shareEmptyNodeValues` makes it. S3 done: the Graph owns the
  variable tables (`scene/variables/`), the core paths call the bound-paint hooks, and
  `sg-variables-graph-rs` reruns the S1 scripts with variables, formulas and token sources included
  (1256/1256 with shader uniform bindings, gate passed). S7 done: `UndoManager` (`scene/undo.rs`) and the mutation impact
  recorder (`scene/mutation_impact.rs`), `sg-history-graph-rs` 767/767; checkpoints, transfer and
  `collectSceneMutation` stay in TS. Since S6 the Rust default node key order is hard-coded from
  `createDefaultNode`; a key TS deletes and re-adds moves to the end there (no recorded case).
- Exports kept in TS for a callback, an xmldom `Element` or module state now run in Rust through
  own-root data-only drivers (lane AL, which finished the agy lanes CB and FP): `forEachImageReference`
  (`fig-image-refs-rs`), `figmaStyleName` (`fig-style-name-rs`), `ancestorTurnOf`
  (`sg-ancestor-turn-of-rs`), `siblingOrderKeys` with its option (`sg-sibling-keys-rs`),
  `drawioRoot` and `readDrawIORoot` (`drawio-root-rs`), `convertFills` and `convertStrokes` with
  the variable color resolver (`fig-convert-paints-rs`), `resolveStyleOverrideFills`
  (`fig-style-fills-rs`), `resolveVectorStyleOverrideFills` and `resolveGeometryPaths`
  (`fig-vector-fills-rs`). Each moved its body into a shared crate the old crate now uses; every
  old crate still diffs N/N and passes gate. `importStyleRuns` is not started: it needs
  `savedFace`, `convertFontVariations` and `convertFontFeatures` out of `fig-font-rs` into a shared
  crate, and `textRunVariableBindings`, which no crate ports yet.
- Pen adapter done in its driver: `pen-graph-rs` 1678/1678, three gate runs passed. It proves
  `parsePen`, `readPen` into the Rust graph (stickies through `scene/sticky.rs`, field assignment
  through `scene/assign.rs`, icons and icon swap, the `penImports` and
  `sourceLibraryPublication` root plugin data, token sources, mesh paints, images, slots with
  content claims, refs with their own children, swap and detach) and `writePen`, chained with
  `instanceOps` and then `variableOps` as `runInstancesScript` does. `Graph` holds `images` and
  `enabled_libraries` (ADR-028). Still refused as `Unported`, with no recorded script reaching
  them: `readPen`'s `fonts` and `imports` options, `createLibraryRoots`, and writing components
  resolved through imports; the driver's graph is always sRGB, so the Display P3 warning never
  shows. `Graph::add_page` takes a `JsString`.
- Error messages keep lone surrogates: an error `String` spells a lone surrogate, and the mark
  itself, as U+FDD0 plus four hex digits (`scene_graph::types` `spell_units`, `read_spelled`,
  `JsString::spelled()`), and the driver encoders read it back, so V8's
  `Unexpected token '\ud83d'` reaches the result as in TS. `sg-script`, the scene-graph id and
  name errors and `pen` use it.


## State on 2026-12-09 (end of Phase 0)

Phase 0 is done and waits for the owner's approval. No port code exists yet: no `src/port.rs` has
been written, and nothing is wired or enabled.

| Item | State | Evidence |
|---|---|---|
| Plan | `plan.md` from `rust-anything analyze --whole-app` | 1,213 units, 401,848 lines; 447 ready, 345 caution, 413 keep, 8 blocked |
| Decisions | ADR-001 to ADR-020 in `DECISIONS.md` | owner's answers in three grilling rounds |
| Research | 11 files in `research/` | primary sources; key claims re-checked by the lead |
| TS baseline | `bun run test:unit` at `003ed1ce49` in this worktree | 16,129 pass, 0 fail, exit 0 |
| CLI recording | `app-cases/`: 731 cases | `app replay`: 725/731 against the TS original; see "CLI recording" |
| Unit recordings | `order-keys-rs` 1,757 cases, `schema-runtime-rs` 1,101 cases (napi scaffolds) | `record --from-tests`; see "Unit recordings" |
| Render references | `parity/render/`: 22 PNGs (11 targets × scale 1 and 2) + `manifest.tsv` | byte-identical over two runs |
| Obligations | 17,405 listed, 9 matched | see "Obligations" |
| Flows | `parity/flows.md`: 25 core flows, 131 shortcuts | no YAML flow files yet |

## CLI recording

- Command: `rust-anything app record . --name pairdraw --inputs rust/parity/cli-inputs.jsonl --fresh rust/parity/fixtures --timeout 120 --normalize timestamps --normalize uuids -- sh rust/parity/cli-canon.sh sh rust/parity/ts-cli.sh` (without the canon wrapper
  `.fig` writes record raw ZIP bytes and twelve cases go red).
- 731 cases: 140 from documented examples, 291 from `parity/cli-inputs.jsonl`, 300 semantic traps.
- Raster and PDF exports are not CLI cases on purpose: they go through render parity (ADR-020).
- Noise, `values` (became `[..]`): `.pen` page and variable listings, several conversion stderr
  lines, `tool-call-render` stdout, one `libraries` catalog file name.
- **Replay against the original: 725/731.** The six that fail are the original's own run-to-run
  differences, so they are owner decisions (MAP open questions), not port bugs:
  - five cases write a `.fig` (`export-fig-from-pen`, `import-html`, `import-tsx`,
    `import-tsx-tailwind`, `import-prose`). Measured on `import-html`: `meta.json` carries
    `exported_at` (wall clock), the ZIP entries carry the local time, and the compressed data chunk
    of `canvas.fig` differs (likely fresh node ids; not proven);
  - `export-svg-pensimple`: the text "Aurora Scout" is sometimes written as one `tspan`, sometimes
    split per glyph run with `font-family="Geist"`. Likely a race in font loading under parallel
    load; not proven.
- **Weak spot:** `app record` wildcarded the whole written `.fig` of those five cases, so they do
  not check the file's content at all. Row 1.2's unit recordings must cover the decoded message.
- **Out of scope but recorded:** 39 cases from documented examples and traps exercise dropped or
  later features (`eval`, `agent`, `models`, `export -f storybook|gif|mp4`). They stay until the
  owner says how to retire them at the CLI milestone (ADR-002, ADR-004, ADR-007); do not delete
  them on your own.

## Unit recordings

- Bridges are napi and temporary (ADR-016).
- `schema-runtime-rs` bridges only `encodeBinarySchema`, `parseSchema`, `quote`, `findDefinition`
  and `findField`. The decoder uses classes, `instanceof` and returned functions, so it is recorded
  through the data-only driver `rust/parity/kiwi/decode.ts` (bytes in, plain values out) and ported
  in `shared/kiwi` (`kiwi-decode-rs`).
- The recorder runs originals under node; files that import types without `import type` need the
  tsx loader: `--node-arg="--import=$(sh rust/parity/node-tools.sh)"` (installs tsx 4.23.15 into the
  ignored `rust/target/node-tools`).
- `order-keys-rs` coverage: 90 of 155 lines; `siblingOrderKeys` (function-typed options) runs through `sg-sibling-keys-rs` since 2026-12-10.
- Units with clocks or randomness: record with `--pin-clock`.

## Ports

| Crate | Unit | In Rust | Still TS | Evidence |
|---|---|---|---|---|
| `schema-runtime-rs` | `packages/kiwi/src/schema-runtime/` | `parseSchema`, `encodeBinarySchema`, `quote`, `findDefinition`, `findField`, `validateSchema`, `expectFieldNumber`, `expectEnumValue` (port in `shared/kiwi-text-schema`; `index.cjs` block hand-written, re-append after a refresh) | decoder (in Rust through `kiwi-decode-rs`); `ByteBuffer`, `compileSchemaRuntime` (returns functions; its tables are proven by `kiwi-decode-rs`), `error` | `diff` 1918/1918; `gate` passed with no escape hatch; held-out 270 inputs (seed 479720260) |
| `kiwi-decode-rs` | `rust/parity/kiwi/decode.ts` (own root, a data-only seam over the unchanged TS decoder) | `decodeSchema`, `decodeMessage` (with `decodeWhole` of each header-decoded part): `ByteBuffer`, `decodeBinarySchema`, the compiled decoder, in `shared/kiwi`; ops `schemaTables` (compiled tables) and `pageManifest` (`extractFigPageManifest`), hand-written in `index.cjs` | — | 5409/5409; two gate runs passed; `cases.jsonl` and `inputs.jsonl` are `.gz`; `--dyn` wire patch; inputs from `parity/kiwi/build-inputs.ts` plus the kiwi tests' decoder calls caught by `capture-preload.ts` |
| `order-keys-rs` | `scene-graph/src/order-keys.ts` | `compareOrderKeys`, `fractionalPosition`, `orderKeyBetween`, `hasOrderKeyBetween` | none (`siblingOrderKeys` through `sg-sibling-keys-rs`) | 1757/1757; gate passed; order-key code in `shared/sg-order-keys` |
| `font-style-rs` | `scene-graph/src/font-style.ts` | 9 exports (`parseFontStyle`, `styleToWeight`, ...) | `FONT_WEIGHT_NAMES` constant | 1825/1825; gate passed; thin napi layer over `shared/sg-font-style` |
| `variant-name-rs` | `scene-graph/src/variant-name.ts` | `parseVariantName`, `buildVariantName` | none | 411/411; gate passed |
| `export-format-rs` | `scene-graph/src/export-format.ts` | `clampExportQuality` | `isExportFormatId` | 25/25; gate passed |
| `export-scale-rs` | `scene-graph/src/export-scale.ts` | `clampExportScale`, `isValidExportScale` | none | 50/50; gate passed |
| `asset-keys-rs` | `scene-graph/src/asset-keys.ts` | `derivedAssetKey`, `derivedAssetVersion` | none | 422/422; gate passed |
| `ancestor-turn-rs` | `scene-graph/src/ancestor-turn.ts` | 8 exports (`rotatePoint`, `transformedLocalBounds`, ...) | none (`ancestorTurnOf` through `sg-ancestor-turn-of-rs`) | 7525/7525; gate passed |
| `shared-styles-rs` | `scene-graph/src/shared-styles.ts` | `sharedStyleTypeForKind` | `rangeFontStyle`, `styleDetachmentChanges`, `sharedStyleRefKey` | 149/149; gate passed; held-out tried nothing new; open difference below |
| `arrow-caps-rs` | `scene-graph/src/arrow-caps.ts` | all 11 exports | none | 2928/2928; gate passed |
| `vector-network-rs` | `scene-graph/src/vector-network.ts` | all 10 exports | none | 1934/1934; gate passed; thin napi layer over `shared/sg-vector-network` |
| `placement-rs` | `pen/src/placement.ts` | `isPlain` | `placeLayers` (SceneGraph) | 384/384; gate passed |
| `jsonc-rs` | `pen/src/jsonc.ts` | `stripJSONComments` | none | 440/440; gate passed |
| `images-rs` | `pen/src/images.ts` | `penCropTransform` | `createImageStore`, `imagePaint` | 224/224; gate passed |
| `plugin-data-rs` | `pen/src/plugin-data.ts` | `unresolvedRef` | `writeIconOrigin`, `readIconOrigin`, `applyPenPluginData` | 259/259; gate passed |
| `variables-rs` | `pen/src/variables.ts` | `isVarRef` | `bindIfVar`, `resolve*`, `possibleValues` | 86/86; gate passed; held-out tried nothing new |
| `geometry-rs` | `pen/src/geometry.ts` | `pathNetwork`, `lineNetwork`, `networkToSVGPath` | `ellipseArc` | 839/839; gate passed |
| `layout-rs` | `pen/src/layout.ts` | `mapLayoutMode`, `mapJustifyContent`, `mapAlignItems` | `applyCornerRadius`, `applyPadding`, `parseSize` | 1513/1513; gate passed; open difference below |
| `placeholders-rs` | `pen/src/placeholders.ts` | `isPlaceholder`, `placeholderLabel` | `applyPlaceholderLook` | 2090/2090; gate passed |
| `paints-rs` | `pen/src/paints.ts` | `mapBlendMode`, `strokeFields` | `convertPaints`, `applyStroke` | 1466/1466; gate passed; open difference below |
| `style-rs` | `drawio/src/style.ts` | all exports | none | 977/977; gate passed |
| `embedded-rs` | `drawio/src/embedded.ts` | all but `drawioRoot` | none (`drawioRoot` through `drawio-root-rs`) | 231/231; gate passed |
| `estree-rs` | `emit/src/estree.ts` | node builders, `fill`, `printModule`, `printExpression`, `parseModule`, `parseExpression`, `parseType` (on `shared/emit`, `shared/esrap`, `shared/acorn`; `index.cjs` parse block hand-written) | `OMIT` is a JS symbol no input can hold | 3850/3850; gate passed |
| `emit-jsx-rs` | `emit/src/jsx.ts` | JSX node builders, `printJSX`, `printModule` (on `shared/emit` and `shared/esrap`) | — | 2850/2850; gate passed; recording is `cases.jsonl.gz` (ADR-023) |
| `dom-css-react-rs` | `dom-css/src/export/components/react/` | bridged exports (on `shared/emit`) | `reactComponent`, `NUMBER_STATE`, `reactImport` (acorn/esrap) | 1772/1772; gate passed |
| `emit-vue-rs` | `emit/src/vue.ts` | helpers, `printTemplate`, `componentElements`, `printComponent` (on `shared/emit` and `shared/esrap`) | — | 2363/2363; gate passed |
| `design-jsx-definitions-rs` | `design-jsx/src/definitions.ts` | all exports | none | 604/604; gate passed |
| `design-jsx-effects-rs` | `design-jsx/src/effects.ts` | all 7 exports (shadows and `noise` on `shared/sg-color`) | none | 1100/1100; gate passed; `?raw` loader and `--conditions=bun`; `--dyn` wire patch |
| `design-jsx-paints-rs` | `design-jsx/src/paints.ts` | `isShaderFill`, `solid`, `gradient`, `linearGradient`, `radialGradient`, `angularGradient`, `diamondGradient` (recorded with `--messages`) | `shader`, `shaderSource` (their recording holds random image names; ported and proved in `design-jsx-shader-rs`) | 1644/1644; gate passed; shader model from `shared/sg-shaders`; export lines in `rust-anything.json` moved by hand; gate needs `--node-arg=--conditions=bun` |
| `design-jsx-shader-rs` | `rust/parity/design-jsx/paints.ts` (own root: `seededShader`, `seededShaderSource` seed `crypto.getRandomValues` with splitmix64 for one call, ADR-024) | `shader`, `shaderSource` with the byte source as an argument | — | 539/539 with `--messages`; two gate runs passed; `--dyn` wire patch; `--node-arg=--conditions=bun`; `root` in `rust-anything.json` set by hand; `parse_script_input`/`summarize` duplicated with `design-jsx-paints-rs` until a shared design JSX crate exists; the OS RNG source for the app is still to add (ADR-024) |
| `design-jsx-tree-rs` | `design-jsx/src/tree.ts` | helpers (Dates print as V8's `Date.prototype.toString`, `shared/js-value/src/date_text.rs`; lone surrogates kept) | `resolveToTree`, `node` (call function components) | 500/500; gate passed |
| `design-jsx-variables-rs` | `design-jsx/src/variables/` | pure helpers; `isVariableInput` in `shared/design-jsx/src/variable_input.rs` (driver op in `design-jsx-extra-ops-rs`; a handle is a Rust value) | `graph.ts` (SceneGraph, as `design-jsx-graph-rs` ops) | 31/31; gate passed; held-out tried nothing new |
| `design-jsx-overrides-rs` | `design-jsx/src/overrides/` | pure helpers and `fillFromValue` | builders that take a `SceneNode` or a callback; `applyEffectOverrides` also needs `parseCSSShadows` (not in `shared/sg-css`) | 452/452 (record and diff with `TZ=Asia/Jakarta`: three pre-1900 Date cases); gate passed; `?raw` loader and `--conditions=bun`; `--dyn` wire patch |
| `design-jsx-props-overrides-rs` | `design-jsx/src/props-overrides.ts` | `normalizeStyleProps` | `applySizeOverrides`, `shapeOverrides`, `propsToOverrides` (`SceneNode`) | 234/234; gate passed; `?raw` loader and `--conditions=bun`; `--dyn` wire patch |
| `css-rs` | `dom-css/src/runtime/css/` | bridged exports | per bridge | 2219/2219; gate passed |
| `dom-css-states-rs` | `dom-css/src/behaviours/states/` | bridged exports | per bridge | 783/783; gate passed |
| `dom-css-behaviours-rs` | `dom-css/src/behaviours/` | bridged exports (`controlRoles` returns a `Map`: wire patch) | per bridge | 724/724; gate passed |
| `dom-css-tokens-rs` | `dom-css/src/tokens/` | 11 exports | `parseFeatureCondition`, `modeConditionName`, `readCustomProperties`, `modeConditionKey` (css-tree 3.2.1; kept by the lane with `--keep`, owner to confirm) | 2698/2698; gate passed |
| `node-classification-rs` | `fig/src/node-classification.ts` | bridged exports | per bridge | 474/474; gate passed |
| `source-metadata-rs` | `fig/src/source-metadata.ts` | bridged exports (wire patch) | per bridge | 302/302; gate passed |
| `thumbnail-rs` | `fig/src/thumbnail.ts` | bridged exports | per bridge | 287/287; gate passed |
| `fig-path-rs` | `fig/src/node-change/path/` | bridged exports (wire patch) | per bridge | 1925/1925; gate passed |
| `fig-component-rs` | `fig/src/document/component/` | bridged exports (wire patch) | per bridge | 606/606; gate passed; held-out tried nothing new |
| `fig-fonts-rs` | `fig/src/fonts.ts` | bridged exports (wire patch) | per bridge | 662/662; gate passed |
| `fig-vector-rs` | `fig/src/node-change/vector/` | bridged exports (wire patch) | none (`resolveVectorStyleOverrideFills`, `resolveGeometryPaths` through `fig-vector-fills-rs`) | 2175/2175; gate passed; vector code in `shared/fig-vector` |
| `fig-style-rs` | `fig/src/node-change/style/` | bridged exports | `importStyleRuns` (not started: needs `fig-font-rs` helpers in a shared crate and `textRunVariableBindings`); `resolveStyleOverrideFills` lives in `vector/geometry.ts` and runs through `fig-style-fills-rs` | 95/95; gate passed; held-out tried nothing new; needs the `?raw` loader |
| `fig-text-rs` | `fig/src/node-change/text/` | bridged exports | `importStyleRuns` (`--keep`: calls `convertFills`, text values, variable bindings) | 5949/5949; gate passed; needs the `?raw` loader |
| `sg-gradient-rs` | `scene-graph/src/gradient.ts` | bridged exports | `defaultMeshGrid`, `resampleMeshPoints` (`--keep`: generated grid sizes made an 80 MB recording) | 2476/2476; gate passed; thin napi layer over `shared/sg-gradient` |
| `sg-effects-rs` | `scene-graph/src/effects.ts` | bridged exports | per bridge | 623/623; gate passed |
| `sg-clipping-rs` | `scene-graph/src/clipping.ts` | bridged exports | per bridge | 564/564; gate passed |
| `sg-css-rs` | `scene-graph/src/css/` | all 16 function exports | none | 3996/3996; gate passed; a thin layer over `shared/sg-css` (postcss-value-parser; culori and fdlibm `cbrt` from `shared/culori`) |
| `sg-color-rs` | `scene-graph/src/color/` | 32 exports | 9 okhcl/node functions (`SceneNode`); `fitIntoProfile` is in Rust through `sg-color-fit-rs` | 8043/8043; gate passed; thin napi layer over `shared/sg-color` |
| `sg-parse-path-rs` | `scene-graph/src/parse-path.ts` | `parseSVGPath`, `parseSVGPathData`, `parsePluginVectorPath` | none | 1690/1690; gate passed; a thin layer over `shared/sg-parse-path` (on `shared/svgpath`) |
| `read-rs` | `drawio/src/read.ts` | `parseDrawIOFile` (on `shared/xmldom`, `shared/fflate`) | none (`readDrawIORoot` through `drawio-root-rs`) | 511/511; gate passed; reader in `shared/drawio-read` |
| `sg-core-rs` | `rust/parity/scene-graph/core.ts` (own root) | `runGraphScript` (slice S1), a thin layer over `shared/sg-script` | — | 930/930; gate passed twice with `--node-arg="--import=$(sh rust/parity/node-tools.sh)"` and no `--accept-*`; cloning into the source's own subtree is refused (ADR-030); recording is `.gz`; the export line in `rust-anything.json` (663) is set by hand because `refresh` keeps a stale one and gate's error-cases check then fails |
| `sg-spatial-rs` | `rust/parity/scene-graph/spatial.ts` (own root) | `runSpatialScript` (slice S2) on `runGraphScriptWith`: hit testing, 14 coordinate readers, bounds and visual bounds (`scene/geometry/`), `polygonVertices`, snap, group bounds and fitting, draw order, comments, guide owners (over recorded node events) | `listCommentThreads` (takes no graph; locale lowercasing) | 661/661; three gate runs passed; recording is `.gz`; `root` and the export line in `rust-anything.json` set by hand; the generator does not emit `guideOwnersOnPage`, so only hand scripts test guides; both drivers refuse polygons over 10,000 points (node's `Array.from` would hang) |
| `sg-features-rs` | `rust/parity/scene-graph/features.ts` (own root) | `runFeaturesScript` (slice S5) on `runGraphScriptWith`: plugin data fields, statuses, design memory, behaviours (with properties and missing bindings), the icon model, OkHCL payloads and `setNode*OkHCL`, FigJam readers and field builders, shared styles, `webCitation`, resize, scaling, layout and layout guides, connector queries, routing, `layoutConnector`, `createConnector`, `hitsConnectorLine`, polygons | connector drag helpers, `connectorLabelPositionAt` | 846/846 with `iconGlyph`, `isIconModified`, `stampIconGlyph` (regions keep their key order, ADR-029); gate passed; recording is `.gz`; the export line in `rust-anything.json` set by hand; `webCitation` on the `url` crate with a fallback for the invalid Punycode hosts Node accepts; `localeCompare` on `icu_collator` |
| `sg-variables-graph-rs` | `rust/parity/scene-graph/variables.ts` (own root) | `runVariablesScript` (slice S3) on `runGraphScriptWith`: collections, modes, variables, bindings, resolution with formula, COMPOSE_COLOR and UNSUPPORTED values (the formula tokenizer, parser and evaluator in `scene/variables/formula/`), the variable commands, bound-paint hooks, `token-sources/`, shader uniform bindings (`scene/variables/uniforms.rs`); 506 S1 scripts rerun with variables | none | 1256/1256; gate passed twice; uniform inputs from `variables/uniforms.ts`; recording is `.gz`; named `-graph-rs` because `sg-variables-rs` (the variable helpers) exists |
| `sg-instances-graph-rs` | `rust/parity/scene-graph/instances.ts` (own root) | `runInstancesScript` (slice S4) on `runGraphScriptWith`: S4 and S6 ops in `shared/sg-instance-ops` (`instanceOps`), chained with S3's `variableOps` (`shared/sg-variable-ops`): creating, populating, detaching, syncing and swapping instances (removed-copy store, override capture and restore, slot parking), their readers, cycles, replaced layers, assignment overrides, the source walk; component properties with apply and remove, exposure, variant sets with the `localeCompare` helpers, library definitions page; slot readers, limits, property authoring and content claim/reset/clear, the slot claim undo snapshots (`snapshotSlotClaim`, `restoreSlotClaim`, which runs nested ops between snapshot and restore), `slots/owners.ts` | restoring a claim on an instance whose `source` became `undefined` mid-undo (TS writes a partial object; Rust returns `Unported`, no input reaches it) | 1039/1039 with S6 variations and scaling (`instances/variations.ts`, `variation-scripts.ts`); two gate runs passed; recording is `.gz`; inputs from `instances/build-inputs.ts` (reads `instances/traces.jsonl`); property ids reach `createSlotProperty` as arguments (ADR-024); `copyVersion` into its own subtree is refused (ADR-030) |
| `sg-history-graph-rs` | `rust/parity/scene-graph/history.ts` (own root) | `runHistoryScript` (slice S7): `UndoManager`, the mutation impact recorder | checkpoints (object identity), transfer (two graphs, `crypto.randomUUID`), `collectSceneMutation` (async) | 767/767; two gate runs passed; recording is `.gz`; inputs from `history/build-inputs.ts` (22 hand scripts, 150 generated, 13 traces in `history/traces.jsonl`, every third S1 script) |
| `fig-image-refs-rs` | `rust/parity/fig/image-refs.ts` (own root) | `forEachImageReference`, its callback calls collected into a list, on `shared/fig-image-walk` | — | 22/22; gate passed; hand-written inputs only (no package tests or `.fig` fixture inputs), weaker evidence than the other rows |
| `fig-style-name-rs` | `rust/parity/fig/style/name.ts` (own root) | `figmaStyleName` with the callback the app passes | — | 324/324; gate passed |
| `sg-ancestor-turn-of-rs` | `rust/parity/scene-graph/ancestor-turn-of.ts` (own root) | `ancestorTurnOf` with the callback the app passes | — | 211/211; gate passed |
| `sg-sibling-keys-rs` | `rust/parity/scene-graph/sibling-keys.ts` (own root) | `siblingOrderKeys` with and without its option, on `shared/sg-order-keys` | — | 270/270; gate passed; one fixed suffix per call |
| `drawio-root-rs` | `rust/parity/drawio/root.ts` (own root) | `drawioRoot`, `readDrawIORoot` (bytes and a budget in, the `readDrawIORoot` result out), on `shared/drawio-read` | — | 224/224; gate passed; wire patch (bytes) |
| `fig-convert-paints-rs` | `rust/parity/fig/paints.ts` (own root, resolver table in `resolver.ts`) | `convertFills`, `convertStrokes` with the variable color resolver set from a plain alias-to-color table or `null`, on `shared/fig-paint` | — | 841/841; gate passed |
| `fig-style-fills-rs` | `rust/parity/fig/style/fills.ts` (own root) | `resolveStyleOverrideFills`, on `shared/fig-vector` | — | 214/214; gate passed |
| `fig-vector-fills-rs` | `rust/parity/fig/vector-fills.ts` (own root) | `resolveVectorStyleOverrideFills`, `resolveGeometryPaths`, on `shared/fig-vector` | — | 763/763; gate passed |
| `pen-graph-rs` | `rust/parity/pen/graph.ts` (own root) | `runPenScript`, chained with `instanceOps` and S3's `variableOps`: `parsePen`, `readPen`, `writePen` (on `shared/pen`) | `readPen`'s `fonts` and `imports` options, `createLibraryRoots`, writing components resolved through imports (no recorded script reaches them) | 1678/1678 (969 parse scripts, 690 read scripts, 7 instance-op scripts on a read graph, broken-JSON, surrogate and CJK inputs); three gate runs passed; gate needs `--node-arg=--conditions=bun`, the tsx loader and the ids hook (`rust/parity/ids/load.mjs`, see the crate README); `cases.jsonl` (43.8 MB) is not packed |
| `sg-color-fit-rs` | `rust/parity/scene-graph/color-fit.ts` (own root: plain culori color objects) | `fitColorIntoProfile` (`fitIntoProfile`) | — | 389/389; gate passed; object-marker wire patch |
| `core-gradient-css-rs` | `rust/parity/core/gradient.ts` (own root: wires core's `parseToolColor`) | `parseCSSGradientFill` (`gradientFillFromCSS`) on `shared/core-tool-color` and `shared/sg-gradient` | — | 359/359; gate passed; `--conditions=bun`; object-marker wire patch |
| `fig-rs` | `kiwi/src/fig/` | pure parts (on `shared/fflate`) | per bridge | 4510/4510; gate passed; `?raw` loader; wire patch; decodes through `shared/kiwi`; `src/port/schema.rs` holds `fig.kiwi` byte for byte: regenerate it if the schema changes |
| `fig-images-rs` | `fig/src/node-change/images.ts` | the pure helpers, with the shader-paint schema on `shared/valibot` | none (`forEachImageReference` through `fig-image-refs-rs`) | 454/454; gate passed (344 lines, limit 368); `?raw` loader; errors compared by class (recorded before messages); shader schema from `shared/sg-shaders` |
| `inflate-rs` | `drawio/src/inflate.ts` | `inflateBudget`, `boundedInflate`, `percentDecoded` (on `shared/fflate`) | none | 825/825; gate passed; wire patch; recording is `cases.jsonl.gz` |
| `fig-font-rs` | `fig/src/node-change/font/` | 7 exports (on `shared/js-object`) | none (`figmaStyleName` through `fig-style-name-rs`) | 8075/8075; gate passed; `?raw` loader |
| `assets-rs` | `pen/src/assets.ts` | `iconName`, `iconOptions`, `isDocumentAssetPath`, `isDataURL`, `parseImportedImageURL` (on `shared/js-object`) | `penAssets` (`InferOutput`) | 1346/1346; gate passed; icon helpers in `shared/pen` |
| `sg-layout-rs` | `scene-graph/src/layout/` | 9 pure helpers | per bridge | 1549/1549; gate passed |
| `sg-connectors-rs` | `scene-graph/src/connectors/` | all 32 exports | none | 10910/10910; gate passed; object-marker wire patch |
| `sg-variables-rs` | `scene-graph/src/variables/` | 10 pure helpers | per bridge | 2258/2258; gate passed |
| `sg-comments-rs` | `scene-graph/src/comments/` | 12 exports | `createCommentReply` (`--keep`: `crypto.getRandomValues` id; owner to confirm) | 2487/2487; gate passed; `icu_collator` for `localeCompare`; both wire patches |
| `sg-icons-rs` | `scene-graph/src/icons/` | 2 exports | none | 445/445; gate passed |
| `sg-shaders-rs` | `scene-graph/src/shaders/` | `parseShaderUniforms`, `shaderSourceKey`, `shaderFramePixels` | per bridge | 662/662; gate passed; constant and `shaderSourceKey` from `shared/sg-shaders` |
| `sg-instances-rs` | `scene-graph/src/instances/overrides.ts` | 16 exports | rest of `instances/` (SceneGraph, SceneNode, callbacks) | 3291/3291; gate passed; wire patch |
| `sg-transfer-rs` | `scene-graph/src/transfer/` | `requireTransferReference` | per bridge | 284/284; gate passed; wire patch |
| `sg-shape-with-text-rs` | `scene-graph/src/shape-with-text/` | `databaseCap`, `parallelogramSlant` | per bridge | 444/444; gate passed |
| `sg-behaviours-rs` | `scene-graph/src/behaviours/` | `isNumberRange`, `guessOnOff` | per bridge | 410/410; gate passed |
| `sg-generated-rs` | `scene-graph/src/generated/` | `stickyShadows`, `stickyWidth` | per bridge | 45/45; gate passed |
| `sg-figjam-rs` | `scene-graph/src/figjam/` | `figJamFillMode` | per bridge | 201/201; gate passed |
| `sg-plugin-data-rs` | `scene-graph/src/plugin-data/` | `isPluginDataEntry`, `hasPluginData`, `withoutPluginData` | `contentPluginData` (`--keep`: ICU sort over the whole table; owner to confirm) | 685/685; gate passed |
| `sg-mutation-impact-rs` | `scene-graph/src/mutation-impact.ts` | bridged exports | per bridge | 215/215; gate passed; `--dyn` wire patch |
| `sg-images-rs` | `scene-graph/src/images.ts` | bridged exports | per bridge | 1168/1168; gate passed; image-header reader in `shared/sg-images` |
| `sg-coordinate-rs` | `scene-graph/src/coordinate.ts` | bridged exports | per bridge | 214/214; gate passed |
| `sg-node-defaults-rs` | `scene-graph/src/node-defaults.ts` | bridged exports | per bridge | 471/471; gate passed |
| `sg-snap-rs` | `scene-graph/src/snap.ts` | bridged exports | per bridge | 661/661; gate passed |
| `sg-resize-rs` | `scene-graph/src/resize.ts` | bridged exports | per bridge | 722/722; gate passed |
| `sg-geometry-rs` | `scene-graph/src/geometry.ts` | bridged exports | `polygonVertices` (`--keep`: 2^31 point counts crash the original; owner to confirm) | 3751/3751; gate passed; object-marker wire patch |
| `pen-annotations-rs` | `pen/src/annotations.ts` | bridged exports | per bridge | 44/44; gate passed; held-out tried nothing new |
| `fig-paint-rs` | `fig/src/node-change/paint.ts` | bridged exports | none (`convertFills`, `convertStrokes` through `fig-convert-paints-rs`) | 1068/1068; gate passed; wire patch; paint code in `shared/fig-paint` |
| `fig-annotations-rs` | `fig/src/node-change/annotations.ts` | bridged exports | per bridge | 1098/1098; gate passed |
| `fig-variable-rs` | `fig/src/node-change/variable/` | bridged exports | 8 exports (`--keep`: call unported plugin-data and binding helpers) | 29046/29046; gate passed |
| `fig-plugin-data-rs` | `fig/src/node-change/plugin-data.ts` | bridged exports | 4 exports (`--keep`: call unported scene-graph plugin data and variables) | 2061/2061; gate passed |
| `fig-archive-rs` | `fig/src/archive.ts` | bridged exports | `readFigArchiveMeta`, `renameFigArchive` (`--keep`: V8 JSON error text, fflate deflate bytes) | 285/285; gate passed |
| `fig-generated-rs` | `fig/src/node-change/generated/` | bridged exports | per bridge | 2101/2101; gate passed; `?raw` loader; wire patch |
| `fig-derived-text-rs` | `fig/src/node-change/derived-text/` | bridged exports | per bridge | 615/615; gate passed; `?raw` loader; wire patch |
| `fig-fragment-rs` | `fig/src/document/fragment.ts` | bridged exports | per bridge | 265/265; gate passed; `?raw` loader |
| `fig-document-variables-rs` | `fig/src/document/variables.ts` | bridged exports | per bridge | 34/34; gate passed; `?raw` loader |
| `fig-source-index-rs` | `fig/src/instance-overrides/source-index.ts` | bridged exports | per bridge | 10786/10786; wire patch; gate passed; `?raw` loader |
| `fig-binding-properties-rs` | `fig/src/instance-overrides/bindings/properties.ts` | bridged exports | per bridge | 481/481; gate passed; `?raw` loader |
| `fig-export-slots-rs` | `fig/src/node-change/export/slots.ts` | bridged exports | per bridge | 223/223; gate passed; `?raw` loader |
| `fig-export-context-rs` | `fig/src/node-change/export/context.ts` | bridged exports | per bridge | 309/309; gate passed; `?raw` loader |
| `fig-override-claims-rs` | `fig/src/node-change/export/override-claims.ts` | bridged exports | per bridge | 241/241; gate passed; `?raw` loader |
| `fig-slot-content-rs` | `fig/src/record-patch/slot-content.ts` | bridged exports | per bridge | 226/226; gate passed; `?raw` loader |
| `fig-clipboard-import-rs` | `fig/src/clipboard/import.ts` | bridged exports | per bridge | 648/648; gate passed; `?raw` loader |
| `fig-record-pages-rs` | `fig/src/record-patch/record-pages.ts` | bridged exports | `figArchiveRecordPages` (`--keep`: module cache, decodes through TS units; owner to confirm) | 765/765; gate passed; `?raw` loader; wire patch |
| `core-geometry-rs` | `core/src/geometry/` | 23 exports (`panelNumber`, `figmaRotation`, `gradientHandles`, `moveGradientHandle`, ...) | connector and panel-change helpers (`SceneNode`, functions) | 10002/10002; gate passed; on `shared/scene-graph` and `shared/sg-gradient`; object-marker wire patch; `figmaRotation` and the line-end snap use `ferrigura_jsmath::node::atan2` |
| `core-geometry-handles-rs` | `core/src/geometry/handles/` | 6 exports (`isWholeArc`, `arcFieldValue`, `arcWithField`, ...) | arc, corner and star handle helpers (`SceneNode`) | 908/908; gate passed |
| `core-alignment-rs` | `core/src/editor/alignment/` | `tidyPositions`, `packPositions` | `createArrangeActions`, `createFlipRotateActions` (editor) | 751/751; gate passed; both wire patches |
| `core-scale-rs` | `core/src/editor/scale/` | `scaleAroundPoint`, `scaleFactorForSize`, `parseScaleFactor` | scale actions and rescale helpers (`SceneNode`, editor) | 676/676; gate passed |
| `core-connectors-rs` | `core/src/editor/connectors/` | `magnetAt` | connector actions and routing (editor) | 265/265; gate passed |
| `core-text-path-rs` | `core/src/text/path/` | 10 exports (`pathTextIndexAt`, `pathTextSelectionQuads`, `fitTextPathBoxToGlyphs`, ...) | `pathTextCaret`, `getTextPathData`; `sampleTextPath` (`--keep`: returns a `Float32Array`, which the bindings cannot carry) | 5029/5029; gate passed; both wire patches |
| `core-figma-text-rs` | `core/src/figma-api/text/` | `lineHeightValue`, `letterSpacingValue`, `spacingProblem` | text range accessors (`SceneNode`, editor) | 136/136; gate passed; object-marker wire patch |
| `core-icons-svg-rs` | `core/src/icons/svg/` | `presentationVisible`, `opacityValue`, `normalizeSVGPaint` (on `shared/core-svg-paint`) | the element walkers as exports (they take an xmldom `Element`, which the bindings cannot carry; their logic is in `shared/core-svg-element`) | 683/683; gate passed; object-marker wire patch |
| `core-tools-css-rs` | `core/src/tools/css/` | `parseLengthShorthand` | `lengthShorthandInput` (returns a Valibot schema); `gradientFillFromCSS` is in Rust through `core-gradient-css-rs` | 245/245; gate passed; object-marker wire patch |
| `core-tools-vector-rs` | `core/src/tools/vector/` | `boundedRasterScale`, `parseVectorNetworkJSON` (on `shared/valibot` and `shared/sg-vector-network`) | the vectorizer registry (module state) | 724/724 with messages; gate passed; `?raw` loader |
| `core-overlaps-rs` | `core/src/tools/analyze/overlaps/` | 7 exports (`parseNodeTypes`, `matchesParentOverflowScope`, `scoredSeverity`, ...) | node walkers (`SceneGraph`, `SceneNode`) | 2383/2383; gate passed; both wire patches |
| `core-analyze-rs` | `core/src/tools/analyze/` | `calcClusterConfidence` | none | 220/220; gate passed |
| `core-responsive-rs` | `core/src/tools/analyze/responsive/` | `widthVariants` | `layoutFrameAtWidth` (`SceneGraph`) | 42/42; gate passed |
| `core-eval-rs` | `core/src/tools/analyze/eval/` | `wrapEvalCode` | `compileScript` (returns a function) | 388/388; gate passed; parses with oxc 0.162 where the TS uses acorn; oxc needs rustc 1.98 or later |
| `core-token-sync-rs` | `core/src/io/formats/design-tokens/sync/` | `driftNeedsChoice` | token sync and drift tracking (`SceneGraph`, file I/O) | 213/213; gate passed |
| `core-html-rs` | `core/src/io/formats/html/` | `htmlClassNames`, `htmlElementCount` | HTML readers and renderers (`SceneGraph`, DOM) | 511/511; gate passed |
| `core-code-rs` | `core/src/io/formats/code/` | `detectCodeText`, `codeStylesheet` | code document readers and token binding (`SceneGraph`) | 526/526; gate passed |
| `core-editor-views-rs` | `core/src/editor/views/` | `presentationViewport` | view, presentation and shader-mode actions (editor) | 316/316; gate passed |
| `core-text-font-rs` | `core/src/text/font/` | 11 exports (`isDocumentFontFileName`, `facesFromStyles`, `standardFace`, ...) | `browserFaceDescriptors`, `hasNamedInstance`, `namedInstanceVariations` and the font table readers (`ArrayBuffer`), font collections and document fonts (CanvasKit, `fontManager`) | 2069/2069; gate passed; on `shared/sg-font-style`; `?raw` loader |
| `core-text-resolver-rs` | `core/src/text/resolver/` | `fontFaceDemand`, `fontRemoteCoverageDemand` | missing-glyph helpers and `FontResolver` (CanvasKit, async) | 545/545; gate passed |
| `core-text-rs` | `core/src/text/` | 14 exports (`transformTextCase`, `textHasFallbackScript`, `emojiText`, ...) | text style, shown-text and fallback helpers that take a `SceneNode` | 5268/5268; gate passed; ICU4X segmenter with V8's grapheme grouping; `src/port/ts-characters.txt` is OpenCC's Traditional-to-Simplified table under Apache-2.0 (`LICENSE-OpenCC`) |
| `core-layout-rs` | `core/src/layout/` | `hitAutoLayoutHandle`, `autoLayoutDragValue` | Yoga layout and auto-layout changes (`SceneGraph`, Yoga) | 3313/3313; gate passed |
| `core-svg-rs` | `core/src/io/formats/svg/` | 11 exports (`formatColor`, `formatSolidColor`, `solidFillOpacity`, `parseSVGViewBox`, ...) | SVG document readers and renderers (`SceneGraph`) | 3731/3731; gate passed; on `shared/xmldom` and `shared/sg-color` |
| `core-design-tokens-rs` | `core/src/io/formats/design-tokens/` | 20 exports (`referencePath`, `decodeColor`, `colorTokenValue`, `shadowTokenValue`, ...) | token import/export (`SceneGraph`) | 4160/4160 with messages; gate passed; on `shared/valibot` and `shared/sg-color`; record and gate with the `?raw` loader and `--node-arg=--conditions=bun`; `tokenTree` keeps JS object identity, so a group that is also a placed token changes the caller's token as in TS |
| `core-design-tokens-css-rs` | `core/src/io/formats/design-tokens/css/` | `namesFont`, `formatCSSColor` (on `shared/culori`) | stylesheet readers and patchers (css-tree) | 676/678: `formatCSSColor` with channels that are strings or booleans, which the app never holds, differs twice, so its gate fails on the new recording; record and gate with `--node-arg=--conditions=bun`; object-marker wire patch |
| `core-icons-rs` | `core/src/icons/` | `createPathStroke`, `parseIconName`, `isSVGPathShown`, `scalePathInfos`, `extractPathsFromElements`, `extractSVGContent`, `extractPaths` (on `shared/svgpath` and `shared/core-svg-element`) | icon providers, placement and recolor (network, `SceneGraph`), `pathStrokeLineStyle`, `buildIconData` | 5157/5157; gate passed; record and gate with `--node-arg=--conditions=bun`; object-marker wire patch |
| `core-library-rs` | `core/src/library/` | 7 exports (`canonicalJSONString`, `contentHash`, `isValidLibraryId`, ...) | library publishing and manifest diffs (`SceneGraph`) | 2034/2034; gate passed; `contentHash` on sha2; both wire patches plus a local `read_dyn` patch that escapes marker-shaped plain-object arguments (re-apply after `refresh`) |
| `core-fig-export-rs` | `core/src/io/formats/fig/export/` | `encodeFigFilePayload` | `.fig` export and record preparation (`SceneGraph`) | 203/203; gate passed; both wire patches; errors compared by class |
| `core-history-rs` | `core/src/editor/history/` | `diffFields`, `writeRecord` | document change capture and replay (`SceneGraph`, editor) | 599/599; gate passed; bridged with `--as-json T`; errors compared by class |
| `core-web-font-rs` | `core/src/text/web-font/` | `normalizedCoverageText`, `webFontSubsetsForText` | `exportWebFontFaceAssets` (prints), `createProviderUnifont`, `isRemoteFontSource`, `WebFontResolver` (async) | 1126/1126; gate passed; `regex` script tables may be older than Node 26's Unicode 18 (unchecked) |
| `core-figma-accessors-text-rs` | `core/src/figma-api/accessors/text/` | `invalid`, `received`, `numberProblem` | text node proxy accessors (proxy internals) | 520/520; gate passed |
| `core-figma-variables-rs` | `core/src/figma-api/variables/` | `variableAlias` | variable binding API (`SceneNode`, classes) | 235/235; gate passed |
| `core-drawio-rs` | `core/src/io/formats/drawio/` | `labelPositionOf`, `dashOf`, `shapeName`, `lineColor`, `labelFormat` | draw.io scene conversion (`SceneGraph`); the export side is dropped (ADR-002/003) | 1220/1220; gate passed; record and gate with `--node-arg=--conditions=bun`; object-marker wire patch; local JS `parseFloat` |
| `core-diff-rs` | `core/src/tools/analyze/diff/` | `formatOperations`, `parseOperations`, `jsxPatch` (on `shared/jsdiff`) | diff planning and application (`SceneGraph`) | 953/953; gate passed; object-marker wire patch; record and gate need `--node-arg=--conditions=bun` and the `?raw` loader |
| `core-tools-rs` | `core/src/tools/` | `buildDebugLog`, `nodeNotFound`, `parseToolColor`, `parseOptionalToolColor` | `textRangeError` (`--keep`: grapheme code in a napi crate), `nodeTraversalInput`, `nodeIdsField` (Valibot schemas) | 1118/1118; gate passed; record and gate with `--node-arg=--conditions=bun`; both wire patches; the color parsers live in `shared/core-tool-color` |
| `core-stock-photo-rs` | `core/src/tools/stock-photo/` | `parsePhotoRequests` (on `shared/destr`) | — | 244/244; gate passed |
| `core-figma-api-rs` | `core/src/figma-api/` | the pure helpers, `isOverrideMarkerField` (on `shared/scene-graph` `instance_fields`), `parseFigmaEffects`, `tryParseFigmaEffects`, `parseFigmaPaints` (on `shared/valibot`) | 88 exports that take a `SceneGraph`, proxy internals, a function or a class | 3788/3788 with messages; gate passed; object-marker wire patch; every pre-Valibot input kept in `inputs.jsonl` (`--from-tests` replaces `test-inputs.jsonl`) |
| `core-clipboard-rs` | `core/src/editor/clipboard/` | `addsRenamed`, `clipboardImportHasDependencies`, `clipboardImportHasConflicts` | paste and import (`SceneGraph`, editor) | 781/781; gate passed |
| `core-editor-rs` | `core/src/editor/` | `scenePixelColor`, `opacityFromBuffer` | 66 editor exports (editor, `SceneGraph`) | 527/527; gate passed; `?raw` loader |
| `core-image-ai-rs` | `core/src/tools/image-ai/` | `layerNameFromPrompt`, `imageFill` | `orientationFor` (bridge cannot read its return type), provider calls (network) | 509/509; gate passed; object-marker wire patch; `?raw` loader |
| `sg-formula-rs` | `scene-graph/src/variables/formula/` | `formulaValueType`, `readFormulaToken`, `formulaTokens`, `formulaTokenName` | formula parser, checker and evaluator (`SceneGraph`, variables) | 2248/2248; gate passed |
| `pen-write-rs` | `pen/src/write.ts` | `penWriteWarningText` | `.pen` writer (`SceneGraph`) | 217/217; gate passed |
| `design-jsx-connectors-rs` | `design-jsx/src/connectors.ts` | `connectorRefDeclarations` | connector rendering and binding (`SceneNode`) | 211/211; gate passed |
| `design-jsx-elements-rs` | `design-jsx/src/elements.ts` | `elementNodeType`, `elementTag`, `elementBindings`, `elementProps`, `elementPropsByName`, `elementSchema`, `elementOwnLayer` (tables generated by `parity/design-jsx/build/element-data.ts` into `src/data.rs`) | — | 1344/1344; gate passed; on `shared/js-object`; object-marker wire patch |
| `design-jsx-behaviours-rs` | `design-jsx/src/behaviours/` | `containerPart`, `namesComponent` | Reka behaviour rendering (functions, `SceneNode`) | 426/426; gate passed; object-marker wire patch |
| `design-jsx-text-content-rs` | `design-jsx/src/text-content.ts` | `isTextContent` | `textContentFields` | 281/281; gate passed |
| `design-jsx-streaming-rs` | `design-jsx/src/streaming/` | `readLiteral` | none needed: `createStreamingJSXParser` and `projectPreview` serve only the AI chat preview, dropped by ADR-002 | 748/748; gate passed; identifier and letter classes come from Rust Unicode tables, not V8 or acorn |
| `core-vector-rs` | `core/src/vector/` | 46 exports (`bendSegment`, `splitSegmentAt`, `removeVertex`, ...) | vector editing that takes a `SceneNode` or the editor | 10514/10514; gate passed; both wire patches; `clippy.toml` allows nine arguments (`evalCubic`, also in the generated bindings) |
| `core-prototype-rs` | `core/src/prototype/` | 13 exports (`easingAt`, `easingCSS`, `pathChanges`, ...) | `asInstanceEdit` (`--keep`: advances the module-level id counter), flows on the graph | 5698/5698; gate passed; on `shared/scene-graph` (`PrototypeEasingType`); recording and test inputs are `.gz`; gate needs `--node-arg=--conditions=bun` and `--node-arg=--import=$(sh rust/parity/node-tools.sh)` (with only the first, node's strip-only mode refuses a parameter property during held-out) |
| `core-design-memory-rs` | `core/src/design-memory/` | `isColor` | design memory on the graph | 29/29; gate passed |
| `core-lint-rs` | `core/src/lint/` | 7 exports (`safeFixes`, `isDefaultName`, `nameWords`, ...) | `createLinter` (returns a class over a `SceneGraph`), the rules | 1622/1622; gate passed |
| `core-raster-rs` | `core/src/io/formats/raster/` | `exportRenderScale` | raster export (CanvasKit) | 222/222; gate passed; `?raw` loader |
| `core-profiler-frame-rs` | `core/src/profiler/frame/` | `toSpeedscopeJSON` | `CaptureStack` (`--keep`: reads `performance.now()`, which `--pin-clock` does not pin), `FrameStats` (class) | 235/235; gate passed |
| `core-tools-read-rs` | `core/src/tools/read/` | `rectsOverlap` | `findEmptySpace` (bridge cannot read the `SPACE_DIRECTIONS` type), `childBoxes`, `spaceBesideContent`, the tool definitions (`SceneGraph`, Valibot) | 227/227; gate passed |
| `core-vectorize-svg-rs` | `core/src/vector/vectorize/svg/` | `resolveSVGViewportMapping`, `transformSVGPoint`, `parseSVGGradients` | `mapSVGPathToViewport`, `mapSVGPointToViewport`, `resolveGradientFill` (a string field makes JS `+` join strings inside svgpath's matrix; the mirror is numeric) | 1078/1078; gate passed; on `shared/svgpath`; `?raw` loader; both wire patches |

Most units above move only their pure helpers: every export that takes a `SceneGraph`, a
`SceneNode`, a function or a Valibot type stays in TS until the scene graph itself is in Rust.

Held for the owner, not committed (crates stay in the worktree):

| Crate | State | Why |
|---|---|---|
| `matrix.ts`, `polygon.ts`, `strokes.ts`, `grid-values.ts`, `empty-values.ts`, `naming.ts`, `variant-properties.ts` (scene graph) | not bridgeable now | bridge keeps every export: object default export, `SceneNode`, `Iterable` or function arguments |
| `primitives/`, `paints/`, `fields/`, `token-sources/`, `scaling/`, `design-memory/` (scene graph) | nothing to port | no function exports, or every export takes `SceneGraph`/`SceneNode` |
| fig `document/dependency-closure`, `document/replaced-layers`, `document/bindings/references` (its export returns a function), `instance-overrides/source-children`, `fields`, `occurrence/claims`, `scale/layout`, `style/inherited-text`, `node-change/instance/geometry`, `instance/linkage`, `export/assignments/nested` | not bridgeable now | every export takes `SceneGraph`/`SceneNode`/functions |
| pen `text`, `imports`, `library`, `icons`, `instances`, `nodes`, `read`; draw.io `xml`, `model`; scene graph `bindings`, `events`, `guides`, `canvas-layout`, `constants` | not bridgeable now | SceneNode, SceneGraph, Valibot `InferOutput`, xmldom `Element`, function arguments, or no functions |
| scene graph `group-bounds.ts` | kept in TS (owner to confirm) | `groupFitCount` returns a module-level counter; a Rust copy would return 0 and still match every case |
| `zip.ts`, scene graph `variations/`, `slots/`, `statuses/`, `hit-test/` | not bridgeable now | exports return fflate's `Unzipped` or take `SceneGraph`/`SceneNode` |
| core `kiwi/fig/session/archive/`, `kiwi/fig/population/`, `io/formats/fig/`, `figma-api/accessors/`, `pairdraw-api/`, `editor/structure/`, `editor/components/` (and `variants/`, `authoring/`), `editor/text/`, `editor/selection/`, `editor/bridges/`, `editor/clipboard/paste/`, `io/formats/svg/text/`, `vector/vectorize/`, `editor/shapes/`, `text/requirements/`, `io/formats/design-tokens/plan/`, `xpath.ts`, `kiwi/fig/parse/`, `editor/history/snapshot/`, `editor/state/`, `icons/material-symbols/` | not bridgeable now | every export takes an `Editor`, `EditorContext`, `SceneGraph`, `SceneNode`, proxy internals or a function, or bridge cannot read its types |
| core `kiwi/fig/session/` | kept in TS (owner to confirm) | `openReaderSession` returns a session object with its `SceneGraph` and closures |
| core `figma-api/fonts/` | kept in TS (owner to confirm) | `readVariationSettings`, `checkedVariation` read the module-level `fontManager`; a Rust copy returning `undefined` would match every case |
| core `tools/describe/`, `profiler/` (its one plain export wraps `toSpeedscopeJSON`), `tools/modify/`, `tools/create/` (plain exports return Valibot schemas), `io/`, `node/`, `layout.ts`, `io/formats/pen/`, `editor/components/slots/`, `editor/read-only/`, `editor/variations/` | not bridgeable now | `SceneGraph`, `EditorContext`, functions, async, an `Error` subclass, no return value, or a Valibot schema |
| core `layout/arrange/` | not bridgeable | `arrangeBoxes` returns a Promise and runs ELK |
| core `tools/calc/` | not bridged | `evaluateExpression` throws `CalcSyntaxError`, whose class identity does not cross the bindings |
| design JSX `transform.ts`, `helpers.ts`, `order.ts` | not bridgeable | sucrase output byte for byte (no Rust copy); closures; identity-keyed cache and `ref()` identity |
| `--keep` decisions in core crates (owner to confirm) | kept in TS | `sampleTextPath` (typed-array result), `lengthShorthandInput` (returns a Valibot schema), `fontFallbackEntry` (`Object.prototype` keys return functions, which a Rust result cannot be), `liveYogaNodeCount`/`yogaNodeCreationCount` (module counters, the `group-bounds` precedent), `canDrawPlatformEmoji` (`OffscreenCanvas`), `getStockPhotoProviders` (registry state) |

Open differences no recorded case reaches: for `Object.prototype` keys such as `constructor`,
`shared-styles-rs` returns `undefined`, and `layout-rs`/`paints-rs` keyword lookups return a
string, where TS returns the prototype's value, and `source-metadata-rs` `staleFigmaRawFields(["constructor"])` returns an empty set where TS holds `Object`. No caller passes such keys. `fig-fonts-rs` turns a lone surrogate in a family name into U+FFFD.
Closed 2026-12-13 by `1194f0be90` (these now match TS): in `sg-css-rs`, `sg-color-rs` and `sg-color-fit-rs`, 14 of culori's 16 non-standard `color(--…)` profiles (`--hsv`, `--xyb`, `--okhsl`, ...; Jzazbz and Jzczhz are ported) return an error where TS returns a color (about 450-550 more lines in `shared/culori`); `parseOkHCLPayload` rejects `1e999` and lone-surrogate escapes that V8 accepts, and `serializeOkHCLPayload(undefined)` gives `"null"` where TS gives `undefined`; in `read-rs`, a style key holding a lone surrogate becomes U+FFFD, and a budget whose `remaining` is a `Date` gives NaN where TS uses the timestamp (as in `inflate-rs`); `genericFontFamilyClass('constructor')` returns null where TS returns a function; in `sg-layout-rs`, a numeric-string grid count is not Auto where TS compares it as a number.
In `core-icons-rs`, an SVG clipPath that refers to itself recurses without end in both; TS
likely throws a `RangeError` where Rust overflows the stack and aborts the process (not run), and
an entity reference to a lone surrogate (`&#xD800;`) becomes U+FFFD. `scalePathInfos` with a number or boolean `d` throws a TypeError where TS
returns an empty path; in `core-design-tokens-css-rs`, `formatCSSColor` converts a non-number
channel with `Number()` first, so culori may take another branch. In `rust/shared/valibot`,
`minEntries` on null or undefined gives no issue where Valibot throws (no ported schema reaches it).
Recordings run the TS under Node (V8). Bun, and so JavaScriptCore, the engine of the macOS webview
the app runs in, gives `Math.atan2(0.7071067811865475, 0.7071067811865476)` one ulp below Node:
`reparentNode` out of a frame rotated 45 degrees gives rotation `44.99999999999999` there and `45`
under Node and in Rust (seven hand scripts in `core/hand.ts` hold it). "Same behaviour" in these
rows means the same as TS under Node; compare under Node, never under Bun.
On a node without an `instanceOverrides` value the Rust override
writers skip where TS throws a TypeError (no recorded case reaches it).
In `kiwi-decode-rs`, a field named `__proto__` holding an object changes the result's prototype in TS
while Rust drops the key, and nesting deep enough to overflow the JS stack is not reproduced (no
recorded case reaches either).
In `sg-variables-graph-rs`, a bound-paint color lookup starts a fresh resolution memo where TS
shares one (it matters only at the nesting-depth limit), and a token-source collection named like
an `Object.prototype` member reads differently in TS.
In the slice drivers, errors built with `format!` instead of the U+FDD0 spelling still lose a lone
surrogate they quote: `sg-variable-ops` `unknown mutator` (`lib.rs:176`, `:199`), and possibly
`sg-instance-ops` (`lib.rs:398`, not checked).
In `sg-sibling-keys-rs` the driver passes one fixed suffix per call; the app's one caller with the
option (`src/app/collab/shared-tree/sync.ts:237`) passes `randomKeySuffix`, a new random suffix per
call, so a Rust caller still needs a suffix source. `fig-style-name-rs` returns a non-string
`fontStyle` as a string where TS returns it unchanged, and turns lone surrogates into U+FFFD.
`fig-convert-paints-rs` turns a non-string stroke `align` into absent before the call (no recorded
or held-out case showed a difference). In the app only a test
(`packages/fig/tests/node-change/index.test.ts:308`) installs `setVariableColorResolver`, so
production runs `convertFills` with no resolver. `shared/fig-paint` and `shared/fig-vector` each
carry their own JS-value helper module (`jsv.rs`), copies from before the move.
`sg-variables-graph-rs`: binding a stroke shader uniform drops the fill shader entries and the
other way round, as TS does (a TS bug, ported as is).
In `core-gradient-css-rs`, a lone surrogate in a stop becomes U+FFFD or is refused by the napi string guard.
In `design-jsx-overrides-rs` and `design-jsx-props-overrides-rs`, `props` and `style` read own
properties only, so inherited `Object.prototype` members read as `undefined` (no caller passes them).
`sg-features-rs` sorts with `icu_collator` where V8 uses ICU4C; the recorded strings agree, other
scripts may not.
In `sg-spatial-rs`, sorting spacing targets with NaN positions may order differently from V8, and
parent cycles stop where TS loops forever in some walks.
In `sg-connectors-rs`, a side or cap named `constructor` throws where TS gives NaN, and a string coordinate (`{x: "5"}`) is converted to a number where TS's `+` concatenates. fig lookup tables read own keys only. `sg-shaders-rs` does not resolve `Object.prototype` names (`@toString`); hex literals wider than 128 bits round differently in shaders, behaviours and figjam.
`fig-override-claims-rs`/`fig-source-index-rs` `mergeOverrides` throws a TypeError for a `Map`, `Set` or `Uint8Array` path where TS fails later or builds a key; `bySavedPosition` with a bigint returns 1.
In `sg-snap-rs`, `sg-resize-rs` and `sg-geometry-rs`, a string in a number field is converted (`{x: "1", width: 2}` gives 3) where TS concatenates (`"12"`).
Core and design JSX ports: for `Object.prototype` keys such as `constructor`, `decodeFontWeight`,
`createPathStroke`, `diffFields` and `writeRecord` differ from TS (no caller passes them), and an
own `__proto__` key is a plain property in `writeRecord`; a `Date` where a string is expected is an
error in `core-fig-export-rs`, `core-figma-api-rs` and the design JSX template fields where TS
prints the local date; a lone surrogate in a string argument throws a `TypeError` from the
generated guard or becomes U+FFFD; `tokenTree` does not mutate the caller's token in the
nested-object edge case; `encodeFigFilePayload` fails above 2^31 bytes where Node succeeds;
`core-web-font-rs` and `design-jsx-streaming-rs` take their script and identifier classes from Rust
Unicode tables, which may be older than Node 26's Unicode 18.
In `--inputs`, write -0 as `{"$num":"-0"}`: a bare `-0.0` is recorded as argument `0`.

- Run rust-anything through `sh rust/ra.sh <args>` from the worktree root: it sets the stable
  toolchain and `CARGO_TARGET_DIR=rust/target/ra` on the SSD. rust-anything's default build folder,
  `~/Library/Caches/rust-anything/target`, is on the Mac's internal disk, which has about 11 GB free.
- Gate and record for TS units run the original under node with the tsx loader:
  `sh rust/ra.sh gate <crate> --node-arg="--import=$(sh rust/parity/node-tools.sh)"`.
- Parallel lanes: earlier runs filled the internal disk (another project's build cache, 25 GB) and
  hung every program launch while the SSD had linked at USB 1.1 speed. Check
  `system_profiler SPUSBHostDataType | grep "Link Speed"` (10 Gb/s) and `df -h /` before starting
  lanes. On 2026-12-10 eight lanes ran at once when every compiling command went through
  `sh rust/tools/build-slot.sh`. The owner raised the limit from two to three Rust builds at a time
  that day, on the condition that it goes back to two if swap passes 6 GB or the Mac slows down.
- `schema-runtime-rs/inputs.jsonl` holds real inputs (the Figma schema `fig.kiwi`, the test
  schema, one schema text per parser and verify error, malformed encoder inputs), built from the
  TS original. Record with it plus `test-inputs.jsonl`.
- **Local patch in generated code:** `schema-runtime-rs/src/wire.rs` returns a wire mismatch for
  `$bytes`, `$buffer`, `$map`, `$set`, `$bigint` and `$date` markers so the call falls back to
  the JSON bridge. rust-anything 5.2.0's binary wire has no tag for them, so a `Uint8Array`
  result arrived in JS as a plain object. `refresh` overwrites the patch: re-apply it, or every
  `encodeBinarySchema` success case fails. Any unit returning bytes, maps or sets needs it.
- `rust/audit.jsonl` is rust-anything's log of gate runs; keep it.
- Bridge with `--kind napi`: the plan's default picked wasm for one unit. Write public results as
  `Result<T, String>`; a type alias breaks the generated bindings.
- JS `Math` trig: V8 uses fdlibm with fused multiply-add on arm64, and neither std nor `libm`
  matches it in the last bit. `ferrigura-jsmath` 0.11 (crates.io, `forbid(unsafe_code)`, no build
  script) matches V8 and is used by ancestor-turn, arrow-caps and vector-network; it assumes FMA,
  so x86-64 without FMA is unchecked. `geometry-rs/src/port/trig.rs` is a separate hand port of
  the same functions (libm fallback above |x| > 2^19*pi/2); move it to `ferrigura-jsmath` later. `Math.cbrt` also differs from `f64::cbrt` (23,131 of 200,000 samples); `sg-css-rs` carries fdlibm `cbrt`.
  The engine differs per path: the editor and MCP recordings run on V8 (fdlibm), the CLI recordings
  on Bun's JavaScriptCore, which calls the platform libm; a CLI-only result that holds such bits
  takes the platform-libm variant (`core_overlaps_graph::compute_overlaps_for_cli`).
- `--pin-clock` pins `Date` and `Math.random`, not `crypto.getRandomValues`.
- `python3 rust/tools/wire-patch.py rust/<crate> [--dyn]` re-applies the local wire patches after
  `refresh`: the object-marker guard (a `$undefined` result where the wire expects an object) and,
  with `--dyn`, the `Map`/`Set`/bytes guard.
- `inflate-rs` and `fig-rs` return `Uint8Array`, and `dom-css-behaviours-rs` returns a `Map`: all carry the `wire.rs` patch.
- Units that import `fig.kiwi?raw` record and gate with one more loader:
  `--node-arg="--import=$PWD/rust/parity/raw/load.mjs"` (Vite `?raw` imports under node).
- For a `T | undefined` return, return `Value` with `js::undefined()`, not `Option<Value>`: the generated bridges turn `None` into `null` or an object.
- Code more than one crate needs goes in a plain crate under `rust/shared/` (ADR-026). Gate refuses
  a path dependency with a `build.rs`, so a napi crate is never a dependency. Gate reads shared
  crates only for `runtime` and through behaviour; `sh rust/tools/check-shared.sh` covers fmt,
  clippy, panics and tests, and the lead reviews literals and size in the diff.
- Recordings over 50 MB: `sh rust/tools/recordings.sh pack rust/<crate>`, commit `cases.jsonl.gz`,
  add `rust/<crate>/cases.jsonl` to `.gitignore`; after a checkout run `sh rust/tools/recordings.sh
  unpack` before `diff` or `gate` (ADR-023).
- A TS file outside the analyzed units (the SceneGraph drivers) is bridged with its folder as its
  own root: `sh rust/ra.sh bridge rust/parity/scene-graph <file>.ts --kind napi --end-state scaffold
  --name <crate> --out rust/<crate>`. Change the absolute `root` it writes in
  `rust-anything.json` to a path relative to the crate (`../parity/scene-graph`).
- A shared crate's test must not `include_str!` a `.jsonl` fixture: gate's `runtime` reads it as
  the recording. Inline the expected values or use a `.json` file.
- Take expected values for Rust tests from Node, not Bun: Bun prints different last digits for some
  culori conversions.
- `rust/parity/scene-graph/trace/` traces SceneGraph calls in the TS tests and replays them; usage
  in `research/scene-graph.md`.
- Most `packages/core` units record and gate with one more node argument,
  `--node-arg=--conditions=bun`: it resolves workspace packages to their sources, because
  `packages/dom-css/dist` is stale in this worktree (no `names.js`). It changes module resolution
  only. Units whose tests load `fig.kiwi` also need the `?raw` loader.
- The generated bindings cannot carry an `ArrayBuffer` or a typed array (`Float32Array`,
  `Uint16Array`, ...) in either direction: the marker JSON sends them as `{}` or index-keyed
  objects. Exports that take or return them stay in TS (`sampleTextPath`, the font table readers,
  the missing-glyph helpers).
- The binary wire passes a plain-object argument shaped like a marker (`{"$bytes": "AQID"}`) to Rust
  as that marker; the JSON bridge escapes it under `$object`. `core-library-rs/src/wire.rs`
  carries a local `read_dyn` patch for it (re-apply after `refresh`); other crates that take
  untyped JSON may share the latent bug.
- `bridge --as-json T` lets a generic type parameter cross as JSON values (`core-history-rs`).
- `core-eval-rs` uses oxc 0.162, which needs rustc 1.98 or later (the workspace pins 1.99.1).
- `core-text-rs` reproduces V8's grapheme grouping on top of ICU4X: V8's ICU4C applies GB9c from
  the virama on without a consonant before it, ICU4X does not.
- S1 typed nodes: regenerate in this order from the worktree root, with
  `rust/parity/scene-graph/types/` as the folder: `bun <folder>/gen/table.ts`,
  `bun <folder>/gen/rust.ts`, `bun <folder>/gen/ill-typed.ts`, then `<folder>/dump-fixtures.ts`
  under node with the tsx and `?raw` loaders (its header has the command). Each rerun rewrites no byte.
  The driver's check errors are the op's error result verbatim (`InvalidField: <path>: ...`).
- JS `Math` in Node recordings: use `ferrigura_jsmath::node::*`; its default functions follow
  Chromium and differed from Node on 21 `core-vector-rs` cases. `Math.exp` (prototype spring easing)
  and `Math.log2` (vector) still use Rust std; no recorded case shows a difference.
- An export that calls `generateId` (module-level id counter) stays in TS with `--keep`.
- `record --from-tests` can write a `test-inputs.jsonl` over 100 MB (GitHub's limit):
  `recordings.sh pack` gzips it too when it passes 50 MB, and an `inputs.jsonl` over 50 MB the same
  way (`kiwi-decode-rs`); add the raw file to `.gitignore`.
- Lead: commit each crate with `git commit -- <paths>` (only its own paths). A plain `git commit`
  takes whatever a lane left staged; one did (`ead6c6ae7f` took a staged removal from
  `sg-color-rs`, repaired in `741dc822e1`). Lanes must not touch the index.
- Out of S1's driver: cloning a node into its own subtree recurses until the stack overflows in TS,
  at a depth that differs between Bun and Node, so no case records it; `waitOutsideEdit` is async
  and has no driver op.
- A unit whose exports an earlier `--keep` parked in `js_only` does not get them back from
  `refresh`, and `bridge` refuses an existing crate: bridge the unit again into a scratch folder and
  copy its export list into the crate's `rust-anything.json`, then `refresh` (lane shared-V).

- Slice driver inputs rebuild from committed files: `bun rust/parity/scene-graph/<slice>/build-inputs.ts
  <traces>` with `core/traces.jsonl` for `core` and `features`, `spatial/traces.jsonl` for
  `spatial`, and no argument for `variables` (it reads `core/inputs.jsonl`). The traces are
  `convert-traces.ts` output of the scene-graph test run (`trace/`); each rebuild gives the
  committed `inputs.jsonl` byte for byte.

## Obligations

`rust-anything obligations . --evidence`: 17,405 obligations, 9 matched (the two bridged units).
Uncovered by family: exports 14,935, error paths 2,241, routes 114, environment variables 54,
flags 52. By a path filter of the dropped areas (rough, not exact): about 4,650 exports, 750 error
paths, 109 routes and all 52 flags (they are `tools/` scripts) are out of scope. The detectors do
not enumerate citty commands, so the CLI's commands and flags are not listed: write them into
`rust/obligations-source.toml` (`commands`, `flags`) before the CLI milestone. In-scope exports and
error paths are covered unit by unit as milestone rows are ported.

## Next steps

RESUME HERE: the open work, in order, and the rules for pushing are in `docs/specs/native-remaining.md`. An item is done
only when its check passes. The rest of this file is history from the owner's Mac: lanes, build slots and the external
disk do not apply elsewhere.

### A. Milestone 2 leftovers (finish before milestone 3)

1. Done 2026-12-14 (ADR-038): the shim's app mode sends a consolidated write's one core step to
   the app; `appearance_fill_undo` and `action_record_undo` are recorded on the real app (two runs
   byte-identical, the 46 earlier cases unchanged) and replay in the host and stdio harnesses.
2. Done 2026-12-14: oxlint is clean on `record.ts`, `app-record.ts` and `shim.ts`; a re-record is
   byte-identical to the recorder at HEAD across all 38 transcripts. `record.ts` must run under
   node with the id preload, not bun (bun leaves ids random):
   `env -u CI node --conditions=bun --import="$(sh rust/parity/node-tools.sh)" --import="$PWD/rust/parity/raw/load.mjs" --import="$PWD/rust/parity/ids/load.mjs" rust/parity/mcp/record.ts <dir>`.
   `history.jsonl` and `list_documents.jsonl` hold real-app cases from `app-record.ts`, so they
   differ from `record.ts` output by design.
3. Done 2026-12-14: the culori profiles were already ported (`1194f0be90`); the `.fig` questions
   are ADR-039; the parse5 row is gone. MAP's open questions hold only the render tolerance.
4. Done 2026-12-14: closing review of `c69c5143bb..HEAD` by omp `POWER-1` read-only (agy was
   signed out), `rust/target/lanes/review-omp-2.md`: no code finding, three docs findings, each
   verified and fixed (stale `history` count, MAP row 2.4 totals, two crates outside the sweep's
   `-rs` list). `fig-container` 70/70 and `fig-clipboard-encode` 38/38 diff exact, so 233 crates
   and 344,632 cases; MCP host 2/2 and stdio pass at 729 match / 30 text height / 200 unported.
   No crate, `rust/shared`, `rust/app` or TS source changed since the closing sweep
   (`git diff 69e73fac89..HEAD` on those paths is empty), so its other results stand.
   **Milestone 2 is closed on the headless path; next is B.5, an owner gate.**

### B. Before milestone 3

5. **Calibration run (row 3.1, ADR-020).** Measured 2026-12-14 (`research/render-calibration.md`,
   recipe `parity/render/calib/README.md`): Skia m158 at the ADR-013 pin builds from source here
   (shallow rust-skia checkout in `rust/target/skia-src`, the network is too slow for cargo's
   full Skia fetch) and draws the 30 captured pictures within 2 of CanvasKit's export pixels
   (text, images, documents within 1); m150 matches m158 on shapes and effects, so the drift is
   WebAssembly against native, not milestones. Done: the owner set one tolerance, each channel
   within 2 on every pixel (ADR-040). Not measured on Windows and Linux yet: run the players
   there before their render parity counts.
6. **Slint canvas spike (row 4.1, ADR-017)**: done on Metal 2026-12-14 (`spikes/slint-canvas`,
   `research/ui-framework.md` "Spike result"): Skia m158 draws into a wgpu texture on Slint's own
   device and queue, Slint shows it and draws a popover over it; `check.sh` passes (texel readback
   plus window snapshot), Skia frame 0.64-0.76 ms p50. Needs ADR-041 (stand-in for Slint's Skia
   renderer crate). GUI runs need the Aqua session: from the Claude shell use
   `hc exec rust/spikes/slint-canvas/check.sh`. Open: D3D12 and Vulkan on Windows and Linux
   machines; skia-safe needs `ganesh` beside `metal`.

### C. Milestone 3 (renderer, fonts, text)

7. Done 2026-12-19 on the headless path (see "State on 2026-12-19"). Rows 3.2 and 3.3 in MAP (history: in progress 2026-12-15: done are the E6 text heights, the CLI cases,
   the MCP export/raster/font/`set_text`/`diff_visual` tools, `.fig` text shaping, E5 TEXT booleans
   and E6 path text; colour emoji are recorded behind an opt-in with the
   raster difference proven (ADR-050, 2026-12-16); open is lane WEB: the product paths never fetch
   web fonts as TS headless does (Google and Fontsource on), so CLI/MCP substitute non-bundled
   faces and draw no colour emoji. The three MCP `import` SVG
   cases match since 2026-12-16: `run_import` loads the faces `svgImportFonts` names before it
   creates layers and measures with the `measureTextWithFont` estimate, as headless TS does). They also close: the 30 MCP text-height differences (E6 metrics), the
   49 CLI cases left in `lane-STILLOPEN.md` (raster export, 512 px `.fig` thumbnails), the MCP
   unported export/raster/font/`set_text`/`diff_visual` tools, text shaping in `.fig` write and
   patch, E5 TEXT booleans, E6 path text, and E10's text and font tools (ported 2026-12-16,
   E10 1845 exact after review REVJ's fixes; valid `<Icon>` and inline `<svg>` in `render`
   still return host errors).

### D. Milestone 4 (native UI)

8. Built 2026-12-19 to 2026-12-23: slices U0-U19 in `docs/specs/rust-native-ui.md` (ADR-060, ADR-061); lead ledger `rust/target/lanes/LEDGER-M4.md`. Rows 4.2 to 4.5. They also closed: the MCP host's app-only commands, the `document` and
   `browser` MCP re-recordings (tab registry and webview), libraries (`src/app/libraries`), and the
   DOM/CSS browser runtime. Then "After the milestones" in MAP.

### How to run it

- Lanes: omp presets `POWER-1`/`POWER-2` (at most one `SUPER` per project), agy only with
  `gemini-4-neon-medium`; at most three Rust builds at once through `rust/tools/build-slot.sh`
  into `rust/target/ra`. A lane brief names its files, its done-check and its log in
  `rust/target/lanes/`.
- Every `bun` step under `env -u CI`; the count of a re-record never drops; a `cases.jsonl` over
  50 MB is packed (`rust/tools/recordings.sh pack`) before the commit.
- Commit through a detached verification worktree when lanes are still writing (stage an explicit
  path list, apply it there, verify, commit); `bun run check:commits --last` before every push.
- The real-app MCP recorder runs here with the single-process recipe in "State on 2026-12-14".
  When another dev server holds port 1420, set `PAIRDRAW_RECORD_APP_PORT` (for example 1431).

## Environment notes

- Run rust-anything as `sh rust/ra.sh ...` from the worktree root; the workspace pins 1.99.1 in
  `rust/rust-toolchain.toml`. Global default stays 1.90.
- At most three Rust builds at once through `tools/build-slot.sh` (16 GB Mac, owner's limit since
  2026-12-10; back to two if swap passes 6 GB); skia-safe from git builds Skia from source.
- Watch the SSD's free space (`df -h "/Volumes/Badry's SSD"`): it filled twice on 2026-12-12 and
  dropped off once while full.
- The external SSD can unmount mid-session: commit and push to `mine` often.
- Record the TS app only through `parity/ts-cli.sh`.
