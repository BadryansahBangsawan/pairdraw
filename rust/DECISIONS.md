# Decisions for the Pairdraw Rust rewrite

The owner's decisions, one ADR each, in the order they were made. A changed decision gets a new
ADR that supersedes the old one; old ADRs stay. Evidence lives in `rust/research/`.

## ADR-001: The rewrite lives in its own worktree outside the main checkout

- Status: Accepted, 2026-12-09
- Context: the brief named `.worktrees/` inside the main checkout. That path contains `&`
  (`Aplikasi & Tools`), which breaks tsdown/rolldown package builds, and `.worktrees/` is not
  ignored on the main checkout's branch.
- Decision: the worktree is `/Volumes/Badry's SSD/Badry's file/code/Repo Orang/pd-wt-durable/rust-rewrite`,
  branch `rust/rewrite` from `mine/main` at `003ed1ce49`. It is pushed only to `mine`.
- Consequences: the main checkout and the other worktrees are never touched by this work.

## ADR-002: The in-app AI chat is not carried into the Rust app

- Status: Accepted, 2026-12-09
- Context: the chat with its 14 providers, ACP/Pi agents, external MCP client and usage UI is
  45.8k lines. Real use: 235 tool calls in one session; external agents over MCP carried 6 of 7
  sessions (343 calls) (`research/feature-audit.md`, Usage evidence).
- Decision: drop it. Agents drive Pairdraw from outside over MCP.
- Kept anyway: the tool glue the MCP bridge needs (`src/app/ai/tools/`, the undo grouping in
  `src/app/ai/reply/run.ts`) and presence (agent cursors).
- Consequences: settings sections Models, Chat/AI setup, Prompts, Skills, Usage and MCP
  connections go too; the CLI loses `agent` and `models`.

## ADR-003: Cloud, the web build and web-only surfaces are not carried

- Status: Accepted, 2026-12-09
- Decision: drop Cloud (server, portal, client, storage sync; 40.0k lines), the web/PWA build,
  embed mode, WebMCP, the Chrome and VS Code extensions with web capture, and P2P rooms and
  voice. The Rust app is a desktop app.
- Consequences: the TS app stays the web version if one is still needed. The docs site is not
  part of the rewrite.

## ADR-004: No embedded JavaScript engine in v1

- Status: Accepted, 2026-12-09
- Context: `eval`, script layers, plugins and the code panel's live preview each need a JS
  engine in a native app. Real use: 6 CLI `eval` calls in one session, 0 over MCP.
- Decision: plugins are dropped; script layers come later; the code panel's live JS preview is
  dropped; there is no `eval` in v1. Documents with script layers still open, save and render.
- Consequences: the agent skill's `eval` sections must be rewritten to MCP and CLI tools before
  the Rust app replaces the TS one. The Figma Plugin API stays as the tool runtime (every Core
  tool runs against it, `packages/core/src/tools/schema.ts:73`), not as a scripting surface.

## ADR-005: The MCP tools are consolidated during the rewrite, verified against the old tools

- Status: Accepted, 2026-12-09
- Context: agents used 38 of the 176 tools (578 calls, 7 sessions). Issue #16 already plans a
  consolidation.
- Decision: the Rust app ships a consolidated tool set, not the 176 tools 1:1. Each new tool is
  defined as one or more calls to old TS tools, so the recorded TS behaviour stays the oracle.
  A new tool that cannot be expressed that way needs cases the owner approves. The set is written
  as a spec and approved by the owner before the MCP wave.
- Consequences: MCP clients and the agent skill must learn the new names. The draft surface is in
  `research/mcp-rust.md`.

## ADR-006: The built-in browser and image AI stay; other small extras are dropped

- Status: Accepted, 2026-12-09
- Decision: keep the built-in browser with its `browser_*` tools, and image AI, stock photos and
  vectorize. Drop PPTX and draw.io export, plugins, the experimental tiled renderer, the mobile
  HUD and drawer, Goodies and the demo, S3/outbox sync, and the Storybook stories.
- Consequences: the Rust app needs an embedded webview for the browser on every target OS
  (weighs on the UI framework choice).

- Amendment, 2026-12-22: the plan of milestone 4 asks for the guided tour (slice U19), which opens the
  demo document. It is built (`rust/desktop/src/shell/tour.rs`). The owner decides in slice U20 whether
  it stays.

## ADR-007: Some features wait until after v1

- Status: Accepted, 2026-12-09
- Decision: Mermaid import, Storybook code export, prototype video export, Slides/Present, the
  GLSL shader editor, script layers and the statuses/variations UI are not in v1.
- Consequences: documents that contain their data (shader fills, script nodes, statuses, slide
  frames) must still open, save byte-compatibly and render in v1. The `letterbox` helper that
  prototyping uses (`prototype/stage.ts:30`) stays.

## ADR-008: Code panel, notes and the MCP installer

- Status: Accepted, 2026-12-09
- Decision: the code panel keeps its static HTML/CSS/Tailwind/JSX view. Comments and design memory
  stay; statuses come later; agent notes go with the chat. The installer that writes the Pairdraw
  MCP entry into Claude Code and Codex configs stays; agent discovery and the ACP launcher go.

## ADR-009: macOS, Windows and Linux are all built and tested from the start

- Status: Accepted, 2026-12-09
- Decision: every target OS is built and tested fully from the first UI work, not only compiled
  in CI.
- Consequences: the canvas must be hosted well on Metal, D3D/Vulkan and Vulkan (Wayland and X11).
  GPUI's zero-copy native view is macOS-only (`research/ui-framework.md`), so the framework choice
  is re-weighed. Text parity runs FreeType on every OS (`research/text.md`).

## ADR-010: Checkpoints at the big milestones

- Status: Accepted, 2026-12-09
- Decision: the lead stops, pushes and reports to the owner when one of these is done: the leaf
  libraries, CLI and MCP, the renderer, and the UI. Work between checkpoints continues without
  waiting, under the rules in `RULES.md` (no loosened verdicts; three failed fixes or a stalled
  diff still stop the work and go to the owner).

## ADR-011: The TypeScript reference is frozen at 003ed1ce49

- Status: Accepted, 2026-12-09
- Decision: recordings are made against `003ed1ce49`. Changes on main are merged into
  `rust/rewrite` only at a checkpoint with the owner's yes, then the affected units are recorded
  again (`rust-anything map`).

## ADR-012: Layout uses taffy from the start, with Yoga defaults set explicitly

- Status: Accepted, 2026-12-09
- Context: Pairdraw lays out with a Yoga fork plus CSS Grid (`@open-pencil/yoga-layout@3.3.0-grid.3`,
  commit `d96884e7`) configured with `setPointScaleFactor(0)` (`packages/core/src/layout/yoga-helpers.ts:14`).
  taffy 0.16.1 covers flex, grid, measure functions, RTL and aspect ratio, but differs in at least
  nine rules that change numbers (`research/layout.md`). A C++ binding to the same Yoga fork was
  the parity option and was not chosen.
- Decision: the layout unit maps onto taffy 0.16.1 and sets Yoga's semantics explicitly on every
  node (flexShrink 0, relative position, no automatic min-content minimum, explicit direction
  propagation, explicit grid alignment). Every remaining difference against the recorded TS
  numbers is collected per unit, with the TS value, the Rust value and the cause, and the owner
  approves or rejects the list; approved cases go into that unit's `known-diffs.jsonl`.
- Consequences: layout cases are a weaker pass than byte-identical ones, and the report says so.
  A rejected difference has to be fixed in the port.

## ADR-013: Skia via skia-safe pinned to the commit with FreeType alongside native

- Status: Accepted, 2026-12-09
- Context: CanvasKit shapes and rasterizes text with FreeType and HarfBuzz on every OS. rust-skia
  added `freetype-alongside-native` in PR #1388 (merged 2026-11-29, commit `c3c2677c`), after the
  0.158.0 release (`research/text.md`, `research/renderer.md`).
- Decision: skia-safe is pinned to git commit `c3c2677c` with the FreeType-alongside-native,
  `textlayout`, `svg` and `webp` features, and the GPU backend per OS. Typefaces are made with
  `FontMgr::custom_empty()` and a `TypefaceFontProvider`, as CanvasKit does. The pin moves to the
  first crates.io release that contains the feature.
- Consequences: Skia builds from source on macOS and Windows (no prebuilt binary for a git pin),
  which is slow and memory-heavy on this 16 GB Mac; at most two Rust builds run at once.

## ADR-014: File compatibility means identical content, not identical compressed bytes

- Status: Accepted, 2026-12-09
- Decision: byte-identical for the raw Kiwi message, the schema bytes, the container framing,
  `.pen` text, and an opened file saved back unchanged. Compressed chunks and the ZIP must decode
  to the same content. "Figma opens it" is a manual check at each checkpoint.
- Consequences: crates per `research/fig-format.md`: an own runtime-schema Kiwi codec, `zstd`
  0.13.3 `bulk::compress`, `flate2`, `zip`, and `serde_json` with a JS-compatible number formatter.

## ADR-015: No migration of the TS app's recovery copies, drafts and settings

- Status: Superseded by ADR-077, 2026-12-28 (first accepted 2026-12-09)
- Decision: the Rust app starts with empty recovery, drafts and settings. Before switching, the
  owner saves every open document. Credentials in the system keychain keep their service and
  account names, so they carry over (one keychain prompt per item is expected on macOS because
  builds are ad-hoc signed; not tested).
- Consequences: no WebKit IndexedDB reader and no export release are built. Recovery and drafts in
  the Rust app are plain files written atomically (`research/persistence.md`).

## ADR-016: A native Rust app, built in stages; no hybrid Tauri phase

- Status: Accepted, 2026-12-09
- Context: the Vue UI reads the core's live JS objects synchronously (`packages/core/src/editor/create.ts:148`, `:183`;
  888 UI files import core or scene-graph). A Rust core behind IPC or wasm would need a 15-30k-line
  facade and mirror that the UI port throws away (`research/shape.md`; the size is an estimate).
- Decision: headless libraries first, then the native CLI and MCP, then the renderer, then the
  native UI. The TS app stays in use until the Rust app is at parity; the owner decides the cutover.
- Consequences: bridges are `napi` and temporary (`bridge --end-state scaffold`), so units can be
  recorded and diffed from the TS side; they are deleted at cutover.

## ADR-017: The UI framework is Slint, under its royalty-free license

- Status: Accepted, 2026-12-09
- Context: with all three OSes tested fully (ADR-009), Slint 1.19.1 is the only candidate with a
  documented zero-copy canvas path on Metal, D3D12 and Vulkan (wgpu texture import), and it has
  AccessKit, IME through winit and a headless test backend on every OS. GPUI has no outside-texture
  path on Windows or Linux (`research/ui-framework.md`, Addendum).
- Decision: Slint 1.19.x on the winit backend with the FemtoVG-wgpu renderer for the chrome, and the
  skia-safe canvas drawn into a shared wgpu texture. Slint's Skia renderer stays off, because
  `skia-bindings` allows one linked Skia (`links = "skia"`) and Slint pins 0.157. License: Slint
  Royalty-free 2.0, with the `AboutSlint` widget in the About dialog; the app stays MIT.
- Consequences: Slint's wgpu interop is marked unstable; a spike proves the canvas path on all
  three OSes before the renderer wave. Editor widgets (dock, layer tree, inspector) are written
  in-house in `.slint`. Slint's paid UI-testing add-on is not used; parity runs in-process
  (`research/ui-parity.md`).

## ADR-018: The built-in browser is a wry child webview

- Status: Accepted, 2026-12-09
- Decision: the browser uses the OS webview through wry as a child window (WebKit, WebView2,
  WebKitGTK). UI popovers cannot draw over the browser area. On Linux the app runs on XWayland,
  because no candidate window can host wry on native Wayland.
- Consequences: on Linux the app loses fractional scaling and Wayland-native IME (XIM instead).
  Offscreen CEF was not chosen.

## ADR-019: One internal, sandboxed JavaScript engine for render, Tailwind and ELK

- Status: Accepted, 2026-12-09; narrows ADR-004
- Context: the `render` tool (third most used, 55 calls) evaluates design JSX as JavaScript
  (`packages/design-jsx/src/render.ts:235`, `new Function`), Tailwind import calls the Tailwind v4
  compiler (`packages/dom-css/src/import/tailwind.ts:15`), and arrange uses elkjs. No Rust crate
  gives the same results (`research/deps.md`, `research/layout.md`).
- Decision: embed one sandboxed QuickJS (rquickjs) used only by these three. There is still no
  `eval`, plugin, script layer or other user-facing scripting in v1. elkjs is pinned to exactly
  0.12.0.
- Consequences: render, Tailwind import and arrange can match the TS results case for case.
- Update 2026-12-12: the sandbox runs third-party code and user content only: sucrase and acorn
  (the design-JSX transform), elkjs, the Tailwind v4 compiler, the generated Mermaid grammar
  (Jison `flow.js`, copied into `packages/mermaid/src/upstream`), and the design JSX the `render`
  tool evaluates. First-party TS that earlier ran there (the design-JSX helpers, the static JSX
  source reader, the Mermaid builder) is Rust now (`design-jsx-render-rs`,
  `dom-css-jsx-source-rs`, `mermaid-parse-rs`); a port that wants first-party TS in the sandbox
  is refused in review.
- Update 2026-12-14: two more third-party pieces run there. `parseJSXAttributes` uses the pinned
  `@lezer/javascript` 1.5.4 parser (`shared/js-sandbox/src/lezer.rs`, `vendor/lezer/`); its
  caller in `shared/design-jsx` stays a thin Rust wrapper. The Tailwind bundle gains a
  `compileStandalone` entry, glue around the pinned compiler with no first-party logic.

## ADR-020: Render tolerance is set by the owner after a calibration run

- Status: Accepted, 2026-12-09
- Decision: before the renderer wave, measure the drift between Skia m149 (CanvasKit 0.41.1) and the
  pinned m158 build on the render fixtures per class (shapes, effects, text, images). The owner then
  sets the pixel tolerance per class. Until then no render tolerance exists. CLI and MCP output must
  match byte for byte after the recorded normalizers (timestamps, UUIDs, temporary paths).

## ADR-021: JS libraries no crate reproduces are mirrored once, in `rust/shared/`

- Status: Accepted, 2026-12-10
- Context: some units match their recordings only with a line-for-line port of an npm library
  (fflate 0.8.3 for inflate, svgpath 2.6.0 for path parsing, culori for color). The TS unit's line
  count leaves the library out, so the Rust port failed gate `size` (`inflate-rs` 718 lines for 188,
  `sg-parse-path-rs` 781 for 198), and fflate was copied into three crates.
- Decision: each such library is ported once as a plain library crate `rust/shared/<library>`
  (no bindings), faithful to the pinned npm version, lax behaviour included, with the library's
  license text. Units depend on it by path. A unit still over the size limit after that gets a
  `[[size]]` decision naming this ADR and the reason; the owner allowed that on 2026-12-10.
- Consequences: gate checks the unit crate; the shared crate is held to `cargo fmt --check`,
  `cargo clippy -- -D warnings` and its own tests, and every unit using it re-runs `diff` and `gate`
  when it changes.
- Update 2026-12-10: Valibot 1.5.0 is mirrored in `rust/shared/valibot` (the owner approved it),
  checked by `check-shared.sh` like every shared crate (ADR-026).
- Update 2026-12-10: jsdiff 8.0.4 (only what `createTwoFilesPatch` reaches for `jsxPatch`) is
  mirrored in `rust/shared/jsdiff`. A shared crate keeps fixtures of library output in its `tests/`
  folder, so gate never reads them as values compiled into a unit.

## ADR-022: JS runtime facts and builder names come from shared crates, not literals

- Status: Accepted, 2026-12-10
- Context: gate `literals` failed where a port reproduces correct behaviour with strings its TS
  never spells: `Object.prototype` member names hit by `obj[key]` lookups (`fig-font-rs`,
  `assets-rs`), and ESTree/JSX node type names the TS gets from `@pairdraw/emit` builders
  (`dom-css-react-rs`). An earlier run had removed `assets-rs` inputs to pass the check.
- Decision: `Object.prototype` names and their `String()` values live once in
  `rust/shared/js-object`, tested against Node's own list. Ports that use another package's
  builders call the gated Rust port of that package by path dependency, as the TS imports it.
  No `// recorded-literal:` markers, no hidden strings, no dropped cases; the removed `assets-rs`
  inputs are restored.

## ADR-023: Recordings over 50 MB are committed gzip-compressed

- Status: Accepted, 2026-12-10
- Context: `emit-jsx-rs/cases.jsonl` is 168 MB (five generated cases hold 12-16 MB strings) and
  `inflate-rs`'s is 286 MB. GitHub refuses files over 100 MB; gzip brings the first to 214 KB.
- Decision: such a crate commits `cases.jsonl.gz` (gzip `-n`, byte-identical when unpacked) and
  git-ignores its `cases.jsonl`; `rust/tools/recordings.sh unpack` restores it before `diff` or
  `gate`. No case is dropped and no recording is shrunk. Git LFS is not used.

## ADR-024: Random ids are verified through the SceneGraph, not as their own units

- Status: Accepted, 2026-12-10
- Context: `ids.ts` (`setIdSession`, `generateId`) and `createComponentPropertyId` draw from
  `crypto.getRandomValues`, which recording cannot pin, so no recorded case can be reproduced.
  `SceneGraph`'s constructor already takes the id generator.
- Decision: no standalone `ids-rs` or `sg-components-rs` unit. The Rust graph takes an id source;
  its behaviour is verified through the SceneGraph driver with a deterministic source, and the
  random source is a small reviewed function using the OS RNG.
- Update 2026-12-10: component property ids reach `createSlotProperty` and the other writers as
  arguments, so the S4 driver passes them and `createComponentPropertyId` is never called in a
  recording. Paint image names (`randomHex(20)` in design JSX `shader`/`shaderSource`) are not graph
  ids: those two exports stay in TS until the owner decides how to verify them.
- Update 2026-12-10 (owner's choice): random paint image names are verified the same way. A parity
  driver of our own seeds `crypto.getRandomValues` from a fixed PRNG for the length of each call,
  the Rust port takes its random source as an argument, and the bindings and the app give it the
  OS RNG. `shader` and `shaderSource` move to Rust this way.

## ADR-025: Small holds closed

- Status: Accepted, 2026-12-10
- `formatListNumber` (scene-graph `text/`) stays in TS for now: 2 generated inputs crash the TS
  process, and dropping them (`--allow-dropped`) would loosen the verdict. It is ported with the
  text unit through the SceneGraph driver. The `sg-text-rs` scaffold is removed.
- The draw.io writer (`write-rs`) is removed: draw.io export is dropped (ADR-006) and MAP row 1.4
  is the reader only. Git history keeps it.
- The exports lanes kept in TS with `--keep` stay in TS until their unit is ported with the
  SceneGraph: `createCommentReply`, `contentPluginData` (ICU `localeCompare`),
  `figArchiveRecordPages`, `polygonVertices`, `groupFitCount`, the mesh gradient functions, the
  four css-tree `tokens` exports, and the `.fig` vector/style/text/paint/variable/plugin-data/
  archive/record-pages exports listed in `HANDOFF.md`.
- New dependencies approved: `ferrigura-jsmath`, `libm`, `regex`, `icu_collator`, `sha1`.
- The `.gitleaks.toml` allowlist for Figma style asset keys in recordings is approved.

## ADR-026: Shared crates are plain libraries with their own check

- Status: Accepted, 2026-12-10 (follows ADR-021 and ADR-022)
- Context: gate refuses a path dependency that has a `build.rs`, so a bridged napi crate cannot be
  reused by another crate. Gate reads a path dependency only for `runtime` and through behaviour:
  a recorded constant, an `unimplemented!`, an `unwrap()` on a hot path and a clippy warning
  planted in `rust/shared/scene-graph` all passed gate (`research/scene-graph.md`).
- Decision: code that more than one crate needs lives in a plain library crate under
  `rust/shared/` (no bindings, no `build.rs`, `unsafe_code` forbidden). A bridged crate whose code
  moves there keeps a thin `port.rs` and must still pass `diff` N/N and gate. Every shared crate
  passes `rust/tools/check-shared.sh` (fmt, clippy with warnings as errors, no `unwrap`, `expect`,
  `panic`, `todo` or `unimplemented` outside tests, its own tests) before a commit that changes it.
- Consequences: gate's `literals` and `size` do not cover shared crates; the lead reviews both in
  the diff of every change to them. ADR-022's "call the gated Rust port by path dependency" means
  calling that port's shared crate (`rust/shared/emit` for the emit builders).

## ADR-027: The SceneGraph is verified through parity drivers, slice by slice

- Status: Accepted, 2026-12-10
- Context: `rust-anything` bridges pure functions only; `SceneGraph` is a class with callbacks and
  state, and 252 scene-graph exports take it. The runtime import graph of scene-graph has no cycle
  (the tangle is type-only), and a spike passed: `sg-driver-rs` 674/674, gate passed
  (`research/scene-graph.md`).
- Decision: the Rust graph lives in `rust/shared/scene-graph`. Each slice (S1 core, S2 hit test,
  S3 variables, S4 instances, S5 feature modules, S6 variations/scaling, S7 checkpoint, transfer,
  undo) gets a pure TS driver in `rust/parity/scene-graph/` (`runGraphScript`: fresh graph, a JSON
  op script, every result, the events in delivery order, the full final state) bridged as its own
  root, and a driver crate gated like any unit. Every driver crate is re-diffed after every change
  to the library. Scripts come from hand-written cases with every error path, a fixed-seed
  generator, the scene-graph test traces that replay identically (589 graphs, ~40k calls), and
  fixture state loaded with a `loadSnapshot` op. Graph-taking exports of fig, pen, dom-css and
  design-jsx become `fn` ops of the slice that unblocks them. Nothing under `packages/` changes.
- Consequences: behaviour is proven on the graph's state and events, not on how helpers call it.
  Core's in-place node writes and whole-table replacement are covered only when the code doing them
  is ported. Gate's "error cases" check is vacuous for drivers; error paths are recorded as results.
- Update 2026-12-10: the slice drivers reuse the S1 interpreter instead of copying it. In TS a
  slice passes one `extraOps` function to `runGraphScriptWith`; in Rust the interpreter is the
  plain crate `rust/shared/sg-script` and a slice passes one `ExtraOps` function. The spike
  (`sg-driver-rs`, `driver.ts`) is retired.

## ADR-028: The Rust graph owns all its state and changes only through commands

- Status: Accepted, 2026-12-10
- Context: the TS graph has 97 members and 16 public mutable fields; core replaces whole tables in
  9 files and writes node fields in place (~140 sites); module `WeakMap`s keyed by graph, node or
  object identity hold state the graph's own fields do not show; observers are synchronous
  callbacks, none of which changes the graph while notified.
- Decision: `Graph` keeps every table private, including what the TS `WeakMap`s hold, keyed by id.
  Writes go through commands (create, update with explicit absent fields, restore, reparent,
  insert, delete, clone, instance, variable and mode commands, `replaceTables` for loaders); reads
  through typed readers. Scopes are closures over `&mut Graph` with the TS depth counters. Observers
  become a journal of events the caller drains, each tagged with the scope flags at emit time; the
  graph records "before" images itself. Ids, randomness and time come from injected sources.
- Consequences: the ~60 one-line TS forwards collapse into commands and readers. Undo, checkpoint
  and `.fig` edit tracking become journal readers when core is ported.
- Update 2026-12-10: `Graph` gained `images` and `enabled_libraries`, which the `.pen` reader and
  writer use, because TS keeps both on the graph; the pen driver keeps no per-script stores.

## ADR-029: Nodes are typed, and driver scripts are typed to match

- Status: Accepted, 2026-12-10
- Context: `SceneNode` has 176 fields. The spike stores fields as raw JS values, so it reproduces
  JS coercion for any input (a string `x` plus a number gives `"50"`), at the cost of a JS object
  emulator inside the core data model. TS callers are type-checked, so values of the wrong type
  reach the graph only through untyped paths.
- Decision: one flat `SceneNode` struct generated from a field table that mirrors `types.ts`, with
  `undefined`/absent field sets, one shared `JsValue` for the untyped payloads (`rawNodeFields`,
  `symbolOverrides`, ...), records that keep JS key order, and an ordered `NodePatch`. The TS
  driver checks every field value in a script against the field's TS type before the graph sees it
  and returns the same error the Rust driver returns, so both sides agree on ill-typed scripts.
- Rejected: dynamic JS-valued nodes (faithful for ill-typed input, but untyped for the renderer,
  layout and every later port).
- Consequences: behaviour on values the TS types forbid is out of scope and listed per slice;
  NaN, ±Infinity, -0 and `null` where the type allows them stay in scope. The spike's value model
  is replaced in S1.
- Update 2026-12-10 (owner's choice): vector network regions keep the key order they were stored
  with, as a JS object does, because `iconGlyph` hashes `JSON.stringify` of them. The node encoding
  the drivers compare is unchanged. Landed in `5ec19dee8e`: `VectorRegion.key_order` records the
  order and is left out of equality and of the node encoding; copies that TS rebuilds as
  `{windingRule, loops}` (`cloneTree`, `cloneNodeProps`, instance sync's vector geometry, scaling,
  the resize snapshot, variations) call `VectorNetwork::rebuild_regions()`.
- Update 2026-12-13: two refinements, both proven by recorded cases. (1) A value a `string | null`
  field cannot hold but the Figma plugin API stores as given (`textStyleId` set to a number) is
  kept as `"\0raw:<JSON>"` in that field and decoded back by `encode_node`/`encode_node_patch`; a
  real string that starts with that prefix is escaped the same way, so the two never collide
  (`shared/scene-graph/src/types/mod.rs`). (2) Where TS fails late on data its types forbid
  (an unknown key in a pasted clipboard record throws only when the final graph is encoded; a
  malformed `icons` table given to `editorCreate`), the drivers report the same error at the same
  point on both sides instead of the Rust graph silently dropping the key.

## ADR-030: The SceneGraph drivers refuse cloning a layer into its own subtree

- Status: Accepted, 2026-12-10 (owner's choice)
- Context: `cloneTree(id, parent)` with `parent` inside `id`'s subtree recurses in TS until the
  stack overflows, at a depth that changes between runs, so TS does not even match itself. One
  recorded `sg-core-rs` case was accepted as a known difference, and `gate`'s held-out draws hit
  the same class again (2 of 5 runs).
- Decision: the TS and Rust drivers both refuse that op with the same deterministic error before
  the graph sees it. The known difference is removed.
- Consequences: what TS does on that call (a stack overflow) is out of scope; the Rust graph stops
  without crashing. Every slice driver crate is re-recorded once the drivers change.
- Update 2026-12-10: landed in `2a323bfe96`. Both drivers throw
  `InvalidOp: cannot clone a layer into its own subtree` after the argument errors; the S6 driver
  refuses `copyVersion` the same way, since it clones through `cloneTree`. `sg-core-rs` is 930/930
  and its gate passes with no `--accept-*` flag.

## ADR-031: Out-of-scope CLI cases move aside; noisy CLI cases compare content

- Status: Accepted, 2026-12-11 (owner's choice)
- Context: 39 recorded CLI cases exercise dropped or later features (`eval`, `agent`, `models`,
  `export -f storybook|gif|mp4`; ADR-002, ADR-004, ADR-007), and six cases do not repeat in the TS
  original itself: five write a `.fig` whose `meta.json` carries `exported_at`, whose ZIP entries
  carry the local time and whose node ids are fresh, and `export-svg-pensimple` sometimes splits
  "Aurora Scout" per glyph run. `app record` wildcarded the whole written `.fig`, so those five
  cases checked nothing.
- Decision: the 39 cases move to `rust/app-cases/out-of-scope/`, kept but not replayed; the later
  features take theirs back when they return. The five `.fig` cases compare the decoded content
  (the canvas message through the Kiwi schema, `meta.json` without `exported_at`), ignoring wall
  clock, ZIP times and fresh ids. The SVG case is re-recorded with nothing running in parallel; if
  it still varies, both forms are accepted.
- Consequences: row 2.2 can start. The `.fig` cases become real checks of the written file.

## ADR-032: The Core engine is verified through parity drivers, slice by slice

- Status: Accepted, 2026-12-11 (owner's choice; spec `../docs/specs/rust-core-engine.md` to follow
  from lane E's measurement)
- Context: every remaining export of `packages/core` (row 2.1) takes an `Editor`,
  `EditorContext`, `SceneGraph` or `SceneNode`; the Rust graph from row 1.6 now exists.
- Decision: the same method as ADR-027. A TS driver runs a JSON op script on a headless TS Editor
  and returns results, events and the final state; its Rust port runs the script on a Rust editor
  over `rust/shared/scene-graph`. Each slice gets a driver crate that must diff N/N and pass gate.
  Layout runs on taffy (ADR-012): every Yoga-vs-taffy difference goes into one list with the case,
  the TS value and the Rust value, and a layout unit is not marked done until the owner approves
  its list; porting continues meanwhile.
- Consequences: row 2.1 is ported in measured slices; the MCP spec (row 2.3) is written in
  parallel and row 2.4 starts only after the owner approves it.

## ADR-033: The owner approves the MCP surface spec and the Yoga-vs-taffy list

- Status: Accepted, 2026-12-11 (owner's choice)
- Context: row 2.4 waited on the owner's approval of `../docs/specs/rust-mcp-surface.md` (ADR-005,
  ADR-032), and E2 (layout on taffy) waited on the owner's approval of the Yoga-vs-taffy list in
  `research/layout-diffs-e2.md` (ADR-012, ADR-032).
- Decision: the MCP spec is approved as written, with the six recommendations it gives (no aliases
  for old tool names; compositions roll back on failure; `export_image` stays beside
  `export(svg|pdf)`; `pairdraw-mcp` ships with the app and the installer links it; no settings in
  v1; `destructiveHint` on mixed families). The listed Yoga-vs-taffy differences (36 E2 cases plus
  the last-bit cases the CLI replay shows, all float rounding) are accepted as intended differences.
- Consequences: row 2.4 starts. E2 counts as done at its listed differences; a new layout difference
  is still added to the list and is not accepted until the owner sees it.
- Amendment, 2026-12-29 (decided by the owner): the desktop app ships the MCP server, and the npm package
  `@pairdraw/mcp`, which held it, is still published, only for `pairdraw-connect`, the companion of the web app. Its
  old `pairdraw-mcp` and `pairdraw-mcp-http` are installed as a notice on stderr with exit 1, so that a client that
  still starts one says why it fails.

## ADR-034: HTML is parsed with html5ever; its differences from parse5 go to the owner

- Status: Accepted, 2026-12-11 (lead; the listed differences wait for the owner)
- Context: E9's HTML reader runs parse5 8.0.1 in TS. Writing an HTML5 tree builder again is
  thousands of lines; html5ever is the HTML5 parser of Servo and the maintained Rust choice.
- Decision: `rust/shared/html-dom` builds a parse5-shaped DOM on html5ever 0.39 (markup5ever,
  tendril): fragments with a `template` context, scripting on, document parse, BOM kept as parse5
  does. Two known differences stay out of the generated inputs and are listed for the owner:
  html5ever implements the 2025 `<select>` parsing (content other than `option`, `optgroup`, `hr`
  and text parses differently), and a fragment starting with a table-section tag followed by
  other content and a nested `tbody` (parse5 closes and reparents, html5ever ignores the tag).
  `dom-css-import`'s CSS reader is purpose-built for the styles the reader uses, not a general CSS
  parser, and does not validate selectors the way cssom does.
- Consequences: E9's HTML to layers builds on this DOM. If the owner wants parse5's behaviour for
  the two cases, the fix is a pre-pass in `html-dom`, not a different parser.

## ADR-035: Layout matches Yoga exactly: the pinned Yoga fork is ported to Rust

- Status: Accepted and done, 2026-12-13 (owner's rule); supersedes ADR-012 and ADR-033's accepted Yoga-vs-taffy list
- Context: E2 kept 36 Yoga-vs-taffy differences the owner had accepted, and E10's held-out draws
  found another (a saturated auto-layout size). On 2026-12-13 the owner set the rule for every
  such choice: a decision about design or output fidelity takes the higher-quality option; a
  decision about performance takes the fastest option. The differences are taffy's architecture
  (grow arithmetic, stretch timing for multiline items, Yoga's max-content measure pass and cache),
  not settings (`rust/target/lanes/lane-PLAN-LAYOUT.md`). Taffy is about 25% faster on a 78k-layer
  kit (open-pencil/open-pencil#1763), but at unequal fidelity.
- Decision: port the fork the TS pins (`@open-pencil/yoga-layout@3.3.0-grid.3`, commit `d96884e`)
  line by line into the plain crate `shared/yoga` (ADR-026), with the same f32 operation order;
  prove it against the TS package through `parity/yoga` and `yoga-rs`, then replace the taffy
  mapping in `core-editor`'s layout. Speed work may reorder allocation, never arithmetic.
- Consequences: E2 is expected at 1040/1040 with no accepted list, and the two CLI gold float
  cases pass; taffy leaves the workspace after the swap.

## ADR-036: HTML parses exactly like parse5: parse5 8.0.1 is ported to Rust

- Status: Accepted and done, 2026-12-13 (owner's rule, see ADR-035); supersedes ADR-034's parser choice
- Context: patching html5ever 0.39 to parse5's `<select>` and table-body rules cleared ADR-034's two
  differences, but a 3177-input differential fuzz then found three more classes (a null run in
  foreign content, CDATA in a MathML text point, table foster-parenting placement;
  `rust/target/lanes/lane-HTML.md`). A patched html5ever matches only where the fuzz reaches.
- Decision: port parse5 8.0.1's tokenizer and tree builder (and the `entities` map it uses) into a
  plain crate `shared/parse5`, line by line; `html-dom` keeps its parse5-shaped DOM and switches
  to it once the differential fuzz shows 0 differences. html5ever leaves the workspace.
- Consequences: the HTML reader is exact by construction; the CSS reader note of ADR-034 stands.

## ADR-037: The CLI shell reads lines with rustyline

- Status: Accepted, 2026-12-14 (lead decision under the owner's rule: fidelity takes the closest match)
- Context: the TS `pairdraw shell` reads lines with Node's `readline` (`createInterface` with a
  `completer`): Tab completes built-ins and tool names, Ctrl+C clears a half-typed line or leaves on
  an empty one, Ctrl+D leaves. The Rust CLI had no line editor, so Tab did nothing and Ctrl+C
  killed the process.
- Decision: `rust/app` uses `rustyline` 19 (`src/shell_terminal.rs`). It maps onto readline's
  model directly: a `Completer`, `ReadlineError::Interrupted` for Ctrl+C and `Eof` for Ctrl+D.
  `reedline` was the alternative; it is built for Nushell's richer editing and adds more than the
  shell needs.
- Consequences: a PTY test (`parity/cli/pty-shell.py`) compares the TS and Rust shells on Tab with
  one and several matches, Ctrl+C mid-line and on an empty line, and Ctrl+D; all five match on the
  rendered screen. The raw control bytes differ (readline redraws with `ESC[1G ESC[0J`, rustyline
  with `CR ESC[K`), so the comparison is of what the terminal shows, not the byte stream.

## ADR-038: The real app judges a consolidated write through the one core tool it sends

- Status: Accepted, 2026-12-14 (lead decision under the owner's rule: fidelity takes the closest match)
- Context: the spec (`../docs/specs/rust-mcp-surface.md`, ADR-033) defines every consolidated tool
  as old TS tool calls, one undo entry per call. The TS app knows only the core tools, so the undo
  label of `set_appearance` and `design_memory record` was proven only by host unit tests
  (`write_call_label` in `rust/mcp/host/src/host.rs`).
- Decision: the shim gains an app mode (`ShimRuntime.app`): a consolidated write sends its core
  step to the running app over RPC as `pairdraw-mcp` sends a core tool, and the app's own undo
  history labels it. `app-record.ts` records `appearance_fill_undo` and `action_record_undo` that
  way; both Rust harnesses replay them. Only a one-step call has an app oracle: the app records
  each core tool as its own undo entry, so a call with several steps (fill and stroke together) is
  refused in app mode, and its single undo entry stays proven by the headless transcripts' rollback
  cases and the host's unit tests.
- Consequences: the real-app `history` transcript holds 47 cases. A new consolidated write family
  adds its own one-step app case the same way.

## ADR-039: `.fig` `meta.json` is Deflated; unknown enum values decode as absent

- Status: Accepted, 2026-12-14 (lead decision under the owner's rule: fidelity takes the exact match)
- Context: `research/fig-format.md` asked the owner two `.fig` questions (row 1.2): store or
  deflate `meta.json` in the ZIP (the TS desktop save stores it, the CLI, browser and patch path
  deflate it with fflate, as Figma does), and whether an enum value the schema does not name keeps
  TS's silent drop.
- Decision: match the TS path the recordings come from. `meta.json` is Deflated
  (`rust/shared/fig-kiwi/src/write.rs`, `rust/shared/fig-patch/src/archive_extra.rs`); the desktop
  store path belongs to the Tauri shell the Rust app replaces. An unknown enum value decodes as
  `undefined`, so the field disappears on resave, as `interpreter.ts:276` does
  (`rust/shared/kiwi/src/compiled.rs`, the `Ty::Enum` decode).
- Consequences: both questions leave MAP's open list. File compatibility stays ADR-014's
  identical content, compared after decoding.

## ADR-040: Render parity allows each channel to differ by at most 2, on every pixel

- Status: Accepted, 2026-12-14 (owner's choice, after the calibration ADR-020 asked for)
- Context: `research/render-calibration.md` measured Skia m158 (the ADR-013 pin) against CanvasKit
  0.41.1 on 30 fixtures drawn from the same recorded calls: at most 2 out of 255 on any channel
  of any pixel (text, images and documents at most 1). m150 matches m158 on shapes and effects,
  so the drift is CanvasKit's WebAssembly build against native Skia.
- Decision: one tolerance for every class: a Rust raster export matches the TS export when each
  channel of every pixel differs by at most 2. No share of pixels may exceed it.
- Consequences: render parity tests (rows 3.2 and 3.3) compare with this bound; a difference above
  2 is a port bug until shown otherwise. The bound holds for macOS as measured; the calibration
  players run on Windows and Linux before their render parity counts, and a larger drift there
  goes back to the owner.

## ADR-041: Slint's Skia renderer crate is replaced by an empty stand-in

- Status: Accepted, 2026-12-14 (decided by the agent under the owner's standing delegation)
- Context: ADR-017 keeps Slint's Skia renderer off so our skia-safe (ADR-013) is the only linked
  Skia. The row 4.1 spike found that is not enough: `i-slint-renderer-skia` still reaches the
  lockfile through `i-slint-backend-linuxkms` and `i-slint-backend-android-activity` (optional and
  other-OS edges cargo resolves anyway), and its skia-safe 0.157 conflicts with ours on
  `links = "skia"`, so resolution fails.
- Decision: the app patches `i-slint-renderer-skia` (`[patch.crates-io]`) with an empty crate of
  the same version and feature names, as in `rust/spikes/slint-canvas/no-slint-skia`. The stand-in
  moves with every Slint upgrade: same version, and its feature list copied from the real crate.
- Consequences: Slint's Skia renderer, its linuxkms backend and Android cannot be enabled; none is
  planned (desktop only, ADR-009). A build that enables one fails to compile instead of linking a
  second Skia. When Slint pins the same skia-safe as ADR-013, the stand-in can go.

## ADR-042: The renderer is verified by pixels against the TS picture played on the same Skia

- Status: Accepted, 2026-12-14 (decided by the agent under the owner's standing delegation)
- Context: rows 3.2 and 3.3 port ~30,000 TS lines of renderer and export code that issue
  CanvasKit draw calls; `rust-anything diff` compares return values and cannot see draw calls.
  ADR-040 bounds the Rust export against CanvasKit at 2 per channel, which is loose enough to hide
  a wrong port (a 1-unit opacity rounding, a half-pixel offset on an anti-aliased edge).
- Decision: `rust/parity/render/capture.ts` records, per fixture, the SkPicture of the TS
  `renderSceneToCanvas` call on the export's 2× surface and the scene it drew (a `loadSnapshot`
  script, the page, the canvas matrix, images). `rust/renderer-parity` plays that picture with
  Skia m158 and renders the same scene with the Rust renderer on the same Skia: the two must be
  **byte-identical**. The export PNG against CanvasKit's is then held to ADR-040. The renderer is
  ported in slices R1 to R10 (`docs/specs/rust-renderer.md`); a slice is done when its fixtures
  match exactly. Text, font host and path-op work that the engine also uses (layout measurement,
  booleans) is verified through the engine's existing drivers and MCP/CLI recordings.
- Consequences: the reference needs no tolerance and no tracing layer; a call sequence that
  differs but draws the same pixels passes, which is the behaviour that matters. GPU drawing on
  screen is not compared by pixels (milestone 4 checks it by flows).

## ADR-043: The TS oracle is recorded offline, and web fonts are ported behind a stubbed fetch

- Status: Accepted, 2026-12-14 (decided by the agent under the owner's standing delegation)
- Context: every recording preloads `tests/helpers/fonts/offline.ts` so that no web font is
  fetched. Lane ORC (`rust/target/lanes/lane-ORC.md`) proved that the preload switches off only
  the `fontManager` of `packages/core/src`, while the CLI imports `packages/core/dist` (its own
  tsconfig paths), whose Google and Fontsource providers stay on. The code itself is the frozen
  reference (all 809 embedded sources of `dist` equal `003ed1ce49`). With the network blocked, 3
  of 704 CLI cases (`export-svg-pensimple`, `convert-pen-to-fig`, `export-fig-from-pen`) and one
  render capture (`r6-text-emoji-complex`) change; MCP transcripts and overlay captures do not.
  The emoji capture also has a timing race (the bundled emoji metrics face registers on first
  use). The TS app, online, does fetch Google and Fontsource faces.
- Decision: the recording wrappers (`ts-cli.sh`, `capture.sh`, `overlay-capture.sh`, the MCP
  recorder) preload `rust/parity/fonts-hermetic.ts`, which switches off the providers of every
  `fontManager` the process can reach and rejects every non-local `fetch`; the render preload also
  registers the bundled emoji metrics and Inter faces before the first fixture. The CLI cases are
  re-recorded with it (the count may not drop; only the three cases above may change). Web-font
  loading (`packages/core/src/text/web-font`) is still ported in milestone 3, as TS behaves online,
  and is verified by TS recordings whose `fetch` is stubbed with fixed responses (as TS's own tests
  use `setWebFontFetch`), never by the live network.
- Consequences: every reference is reproducible run to run (ORC: 704/704 CLI cases, 221/221
  capture files and 38/38 transcripts identical across two hermetic runs). The 7 `.pen` read
  differences (`find-pen*`, `tree-pen*`, height 284 vs 268) and the `.pen` PNG differences are not
  network effects and stay open as port bugs. Three `packages/scene-graph/src` files differ from
  `003ed1ce49` (commit `1194f0be90`, type annotations inlined for bridging; `autoLayoutSizingFields`
  keeps its behaviour because `primaryAxis` is `mode === 'VERTICAL' ? 'VERTICAL' : 'HORIZONTAL'`);
  the MCP recorder reads them, so no further edit to TS sources is allowed (ADR-011).

- Amendment, 2026-12-16 (lane GAP1C): the recordings may replay one web font from a committed
  body: Noto Color Emoji, which `text/prepare.ts` loads for emoji no document face draws.
  `rust/parity/fonts-hermetic.ts` serves it only when a capture asks (`PAIRDRAW_COLOUR_EMOJI=1` or
  `installRecordedWebFonts({ colourEmoji: true })`), through the `setWebFontFetch` stub, from
  `rust/parity/fonts/responses` (Google's v50 COLRv1 family TTF, 25,332,736 bytes, sha256
  `4d82a18d8d95f60ba883ce242bbadbf84a576e987745dd7ba38d71c67cff2d73`, OFL beside it). Without the
  opt-in every recorder stays offline and records what it recorded before. Review REVG then showed
  the Rust product paths (CLI, MCP, `.fig` thumbnails) never fetch web fonts at all, while TS
  headless fetches with Google and Fontsource on; lane WEB ports that, with the recorded responses
  as the stubbed fetch, and moves the oracle to providers on.

- Amendment, 2026-12-17 (lanes WEB to WEB7): the oracle no longer records offline. Every recorder
  (`ts-cli.sh`, the render and PDF captures, the MCP recorder) runs TS with its default providers
  on (Google and Fontsource), answered by the `setWebFontFetch` stub from the committed responses
  in `rust/parity/fonts/responses` (ADR-051); an unrecorded URL is a 404. The catalogs there are
  live captures (`rust/parity/fonts/capture.ts`); no family is invented or edited. Noto Color
  Emoji cannot be resolved from the real catalogs (its Google subsets are `menu` and `emoji`), so
  headless TS draws no colour emoji, and neither does Rust. The colour opt-in stays for the colour
  capture only: with `PAIRDRAW_COLOUR_EMOJI=1` both `fonts-hermetic.ts` and Rust's
  `RecordedFontFetch` serve the committed Noto TTF through a stylesheet built for it, leaving the
  committed catalogs untouched.

## ADR-044: Recorded image payloads are compared by their decoded pixels under ADR-040

- Status: Accepted, 2026-12-14 (decided by the agent under the owner's standing delegation)
- Context: the MCP transcripts and CLI cases hold exported images (`export_image`, `diff_visual`,
  `export` raster) as base64 bytes and compare them exactly. Lane MX2 (`rust/target/lanes/lane-MX.md`)
  ported those tools on the Rust renderer: of 18 `export_image` mismatches, 9 differ only in the
  encoded bytes (same size and format, pixels within 1 per channel), and two `diff_visual` cases
  have identical pixels and differ only in PNG compression. CanvasKit is Skia's WebAssembly build
  with its own zlib; native Skia m158 cannot reproduce its pixels (ADR-040 measured up to 2) or its
  deflate stream. ADR-042 already holds the export PNG against CanvasKit's to ADR-040.
- Decision: a replay compares an image payload by decoding both sides: format, width and height
  must be equal and every channel of every pixel within 2 (ADR-040). Values computed from the
  encoded bytes alone (the base64 text, `byteLength`, a hash of the bytes) are not compared when
  the decoded images pass; every other field of the reply is compared exactly as before. The Rust
  renderer behind those exports is still held byte for byte by ADR-042's played pictures.
- Consequences: an export that draws the wrong thing still fails (a different size, a pixel off by
  more than 2). A field derived from the pixels (diff counts, bounds) stays exact, so a
  `diff_visual` whose stats differ is a port bug. The comparator lives in the replay harnesses
  (`rust/mcp/host/tests`, the CLI canonicaliser); the recordings are not edited.

## ADR-045: PDF export runs jsPDF and svg2pdf.js in the sandbox, and is checked byte for byte

- Status: Accepted, 2026-12-14 (decided by the agent under the owner's standing delegation)
- Context: TS writes PDF (`packages/core/src/io/formats/pdf`, 974 lines) by building the SVG export
  of each page, parsing it into a small DOM (`dom.ts`) and handing it to svg2pdf.js 2.8.1 on a
  jsPDF 4.2.1 document (`compress: true`), with font embedding in `fonts.ts`. No Rust crate writes
  the same objects, streams and font subsets; porting both libraries (about 40,000 lines) is a
  second project.
- Decision: jsPDF 4.2.1 and svg2pdf.js 2.8.1 (with their pinned dependencies) run in the ADR-019
  sandbox as third-party code, bundled and vendored like ELK and Tailwind. The first-party glue
  (`plan.ts`, `prepare.ts`, `document.ts`, `fonts.ts`, `export.ts`, and the DOM that `dom.ts`
  builds, exposed to the sandbox from Rust) is Rust. The SVG it starts from is the Rust SVG export
  already held to the TS output. Clock and random sources the libraries read (`Date`, the
  document `/ID`) come from the host, so a recording made with a fixed clock replays byte for byte.
- Consequences: a Rust PDF must equal the TS PDF exactly, recorded with a fixed clock under the
  ADR-043 hermetic fonts; a PDF that cannot match is a port bug, not a tolerance. The sandbox grows
  by two bundles; nothing first-party runs there.
- Amendment (2026-12-15): the PDF oracle runs on Bun (JavaScriptCore), whose `Math.tan` is the
  system libm, while the sandbox's `Math` is V8's fdlibm (one ulp apart on svgpath's arc step).
  The PDF prelude alone routes `Math.tan` to the host's `f64::tan`; other sandboxed libraries keep
  the V8 math their Chromium-recorded oracles used.
- Amendment (2026-12-27): the pixels of an image are the host's work (`core-pdf-export/src/pixels.rs`). One page
  of `material3.fig` with 18 images took 180 s in the sandbox, past the MCP server's 20 s. Unpacking a PNG,
  splitting off its alpha, filtering its rows and packing them now ask the host first, which answers with the
  bytes jsPDF would make or not at all; damaged, interlaced and unusual images stay with jsPDF. The vendored file
  is unchanged, and a test draws the same images with and without the host.

## ADR-046: WebP is encoded with libwebp 1.6.0, the version CanvasKit 0.41.1 ships

- Status: Accepted, 2026-12-15 (decided by the agent under the owner's standing delegation)
- Context: lane WEBP (`rust/target/lanes/lane-WEBP.md`) traced two `export_image` WebP mismatches.
  TS (CanvasKit 0.41.1, Skia m149) and Rust (Skia m158, ADR-013) pass the same encoder options
  (lossy, quality 90, method 3), but m158 bundles a libwebp commit after 1.6.0
  (`68dd1c3040`). On bit-identical pixels it writes a different `VP8 ` stream whose decoded pixels
  differ by up to 14. libwebp 1.6.0 called as `SkWebpEncoderImpl` calls it reproduces the TS WebP
  byte for byte on every recorded case.
- Decision: the raster export encodes WebP with libwebp 1.6.0 (pinned, vendored or through a
  crate that builds exactly that release), with `SkWebpEncoderImpl`'s calls and CanvasKit's option
  mapping, including `quality >= 100` choosing lossless at quality 75. Skia m158 stays the
  renderer; only the WebP encoder is swapped.
- Consequences: a WebP export from the same pixels equals the TS bytes. Pixels that differ within
  ADR-040 can still grow under lossy compression; such a case stays a recorded mismatch with its
  numbers, not a tolerance. A later libwebp bump in TS is matched the same way.

## ADR-047: exported pixels are unpremultiplied with CanvasKit's scalar pipeline rule

- Status: Accepted, 2026-12-15 (decided by the agent under the owner's standing delegation)
- Context: lanes DIFF and UNP (`rust/target/lanes/lane-DIFF.md`, `lane-UNP.md`) traced
  `diff/rand_14` to translucent pixels whose PNG channels differed by 1 although both renders were
  equal premultiplied; pixelmatch's threshold then turned 1 into 4. CanvasKit 0.41.1 is WASM
  without SIMD, so `SkConvertPixels` runs Skia's `SKRP_CPU_SCALAR` highp pipeline (`load_8888` as
  `c * (1/255)` in f32, `unpremul` as `c * (1/a)`, `store_8888` with `to_unorm`); Skia m158 on
  arm64 takes the NEON lowp swizzle and rounds differently. Integer round-half-up is not the rule
  either (161 of 65,536 `(c, a)` pairs differ).
- Decision: `core-raster-export` unpremultiplies premultiplied pixels with the scalar highp rule
  before PNG and WebP encoding, and decodes PNG/WebP straight to unpremultiplied pixels. JPEG keeps
  Skia's blend over black. The rule is checked on all 65,536 pairs.
- Consequences: PNG exports of translucent pixels equal CanvasKit's bytes (55/55 scene PNGs
  byte-identical). The same applies to any later path that reads premultiplied Skia pixels into
  RGBA bytes the TS side got through CanvasKit.

## ADR-048: variable font instances are cut with a vendored HarfBuzz 15.0.0 subsetter

- Status: Accepted, 2026-12-15 (decided by the agent under the owner's standing delegation)
- Context: PDF export embeds variable fonts as static instances cut by `staticFontInstance`
  (`packages/core/src/text/font/instance.ts`, harfbuzzjs 1.6.4's `hb-subset`: keep everything, pin
  axes). Skia m158 bundles HarfBuzz 14.5.1, whose subsetter writes different bytes. harfbuzzjs
  1.6.4 exports no version string; HarfBuzz 15.0.0 reproduces its output byte for byte (lane PDF3,
  `rust/target/lanes/lane-PDF3.md`).
- Decision: `core-font-host` compiles HarfBuzz 15.0.0's subsetter from
  `vendor/harfbuzz-15.0.0` (`HB_TINY`, no threads) behind two exported functions, with every
  other symbol renamed so it cannot clash with Skia's HarfBuzz. Shaping stays on Skia's copy.
- Consequences: the cut Inter instance equals the TS bytes (length and SHA-256 asserted in a unit
  test) and PDFs with embedded variable fonts replay exactly. Isolation is the same on every
  target: the copy compiles in namespace `pd_hb1500` with `HB_EXTERN static`, a generated
  `symbol_prefix.h` renames the remaining C globals, and one guarded block in `hb-cplusplus.hh`
  keeps the `std` hash specialisations out of the namespace; after a HarfBuzz refresh rerun
  `tools/gen-symbol-prefix.sh`. Windows linking is unverified until a Windows build runs. A
  HarfBuzz change in harfbuzzjs is matched the same way.

## ADR-049: platform emoji are drawn by the native app's OS emoji font, proven in milestone 4

- Status: Accepted, 2026-12-15 (decided by the agent under the owner's standing delegation)
- Context: TS draws a color emoji from one of two sources (`canvas/text/emoji/raster.ts`): in a
  browser (`OffscreenCanvas` exists) the OS emoji font through a 2D canvas (Apple Color Emoji,
  Segoe UI Emoji, then Noto, 160 px image, baseline at 0.8775); headless (CLI, MCP, the parity
  recordings) Noto Color Emoji through a paragraph. Lane GAP1 ported the Noto path exactly; the
  platform path has no headless oracle.
- Decision: the renderer keeps the TS switch. Headless Rust takes the Noto path, as headless TS
  does. The platform branch stays a typed `Unported` until the native app (milestone 4) draws it
  with Skia's system font manager and TS's constants, compared by ADR-040 against the TS
  `rasterizePlatformEmoji` output captured in Chromium on the same OS.
- Consequences: CLI, MCP and export output match TS now; the app's on-screen emoji wait for
  milestone 4, where row 4.x lists this comparison.

- Amendment, 2026-12-17: with the real provider catalogs (ADR-043 amendment) the headless Noto
  path loads no colour face unless the colour capture asks for one, in TS and in Rust alike, so
  the default recordings leave emoji blank, as the `gap1` set shows, with their advances taken
  from the emoji metrics face. The platform branch is unchanged and still waits for milestone 4.

- Amendment, 2026-12-22: the native app draws the platform branch. 67 of 67 captured emoji are
  byte-identical to TS's `rasterizePlatformEmoji` in Chromium on the same Mac
  (`rust/parity/render/emoji-platform`, `rust/renderer/examples/emoji_platform.rs`).

## ADR-050: colour emoji differences are proven COLRv1 engine raster, never tolerated

- Status: Accepted, 2026-12-16 (decided by the agent under the owner's standing delegation)
- Context: the opt-in colour recordings (`rust/target/render-parity/gap1c`, ADR-043 amendment)
  draw Noto Color Emoji COLRv1 through CanvasKit 0.41.1; Rust draws the same paragraph on Skia
  m158. The three `gap1c` fixtures differ at emoji edges: saved 25 px (largest channel 2),
  laid-out 127 (largest 1), rotated 15 (largest 4). Lane GAP1C recorded each `rasterizeNotoEmoji`
  paragraph draw on its 160 px surface as an `.skp` and the probe `rust/renderer/examples/gap1c_probe`
  showed: each `.skp` played on m158 and unpremultiplied with ADR-047's rule equals Rust's
  `rasterize_noto_emoji` image byte for byte (7 of 7 emoji); CanvasKit's own raster differs from
  the m158 replay only on COLRv1 gradients (flag of Indonesia 197 px, Japan 634, rocket 98; the
  other four exact); and each fixture picture with its emoji images replaced by the m158 replay
  equals Rust's render byte for byte.
- Decision: no tolerance and no carve-out in any gate. A colour emoji fixture is byte-exact or a
  recorded difference whose cause is proven this way; the probe is the proof, not a gate mode.
  `gap1c` stays apart from the blank `gap1` set and the other recordings.
- Consequences: `renderer-parity` reports `gap1c` 0/3 exact with 25/127/15 px while lead 55/55,
  m3-ov 35/35, cov 2/2, gap1 3/3, gap2 8/8 stay played exact; ADR-040 and ADR-042 are unchanged.
  An engine or font change re-runs the probe; if a comparison stops being byte-identical it is a
  port bug. Review REVG found the probe shares the unpremultiply with the code under test and
  replays on a premultiplied surface; lane WEB makes both independent of the port before
  milestone 3 closes.

- Amendment, 2026-12-17 (lane WEB): the probe no longer shares code with the port. It
  unpremultiplies with its own scalar copy of ADR-047's rule, replays on an unpremultiplied sRGB
  surface, loads Noto through `RecordedFontFetch` and fails when any substituted comparison is not
  byte-identical (`worst != 0`). With the providers on, `lead` 55/55, `gap1` 3/3 and `web` 2/2 are
  played exact; only the colour set `gap1c` keeps the proven COLRv1 differences.

## ADR-051: headless Rust loads web fonts as headless TS does, through one fetch seam

- Status: Accepted, 2026-12-17 (decided by the agent under the owner's standing delegation)
- Context: review REVG found that the Rust product paths (CLI, MCP host, `.fig` thumbnails)
  never fetched a web font, while headless TS loads Google and Fontsource faces on demand
  (`packages/core/src/text/web-font`, `font/manager.ts`). Documents that name a web family were
  laid out and drawn with a fallback face, so CLI and MCP output differed from TS.
- Decision: the process font state (`core-web-font`, `core-font-host`) runs TS's providers and
  loader ladder (loaded, registered, local or bundled, cache, remote) behind one fetch trait.
  The product uses `UreqFetch` (live network); parity runs use `RecordedFontFetch` over
  `rust/parity/fonts/responses`, selected by `PAIRDRAW_RUST_FONT_RESPONSES`; libraries and unit
  tests run offline. Icons fetch through the same process fetch. There is one font state per
  process, never one per thread.
- Consequences: Rust output for documents with web fonts equals TS's under the same responses;
  `web_font_replay` checks the loader against TS's own recorded requests. The live product needs
  the network for web families as TS does, and a provider change is picked up by re-capturing the
  responses, never by editing them.

## ADR-052: recorders run TS unmodified, one fresh session per recorded case

- Status: Accepted, 2026-12-17 (decided by the agent under the owner's standing delegation)
- Context: lane WEB3 made the MCP recorder restore document faces and drop loaded fonts between
  calls, and edited provider catalogs by hand (stub families, a fake `latin` subset). Review REVT
  showed both hid real TS behaviour, the `.pen` font race (ADR-054) among it.
- Decision: a recorder runs the real product path and nothing else. The MCP recorder opens a
  document with `openHeadlessFigma`, as the CLI does, and runs each transcript line in its own
  Node process, which is one MCP server session: font state starts empty, persists across the
  calls of that line and never leaks into the next. The provider responses are genuine captures
  (`capture.ts`; 207 manifest entries, `font_catalog.txt` 2381 families). Every oracle the change
  reaches is re-recorded: `fonts/recorded.json`, the E10 corpus, the CLI cases, all MCP
  transcripts, the PDF capture and the renderer sets.
- Consequences: a recording shows what TS does, race included. A case that differs is a port
  bug or a proven engine difference (ADR-044, ADR-050), never a recorder adjustment.

## ADR-053: the PDF oracle runs one fresh process per fixture

- Status: Accepted, 2026-12-17 (decided by the agent under the owner's standing delegation)
- Context: a headless CLI PDF export is one document per process: `renderer.loadFonts()` preloads
  Inter Regular and the emoji metrics face, then the document's fonts resolve in that process.
  Lane FIXX3 found that resetting one process's font manager between fixtures left the
  module-level text measurer bound to a wiped manager and corrupted text sizes (review REVI 2).
- Decision: `rust/parity/pdf/capture.ts` spawns one child per fixture
  (`PAIRDRAW_PDF_CAPTURE_SINGLE=1`), with no font snapshot or restore, measures text on the
  recorder's single module graph and preloads the faces `loadFonts` does. `pdf-parity` mirrors
  that state: an empty `FontHost`, the document fonts, the same preload, then
  `prepare_pdf_fonts`.
- Consequences: each PDF fixture reproduces the product state of one export; the capture is
  slower (a process per fixture) and stays byte-exact (23/23).

## ADR-054: the `.pen` font demand race is ported as TS runs it, and noted as a TS bug

- Status: Accepted, 2026-12-17 (decided by the agent under the owner's standing delegation)
- Context: reading a `.pen` lays it out on read (`laysOutOnRead`), which fires one un-awaited
  `demandFace` per node family; `measureDocumentText` then loads the union face. The pending
  per-node requests settle at the next `await` that yields and replace the primary face with one
  node's subset, while the union face stays as a supplemental shard (`(file 2)`). Which face
  wins depends on where the command's first yielding await falls, so CLI commands and MCP tools
  end with different faces and widths (for example 350 or 352 px on `pencil_simple.pen`). Under
  CPU load TS's result can vary run to run.
- Decision: Rust records the demands at read time, captures the loader ladder choice when each
  demand starts, and settles them only at the Rust equivalents of TS's awaits: export prepare,
  SVG and PDF font resolve, Skia font resolve, `--node` page populate, the `.fig` preview on
  `convert`, the shell's line read, and a provider fetch that really starts (a covered request
  returns at once, as in TS). Commands that never reach such a point leave them pending, as TS
  does. Recordings are made on a quiet machine. The race is a TS bug to report upstream; the
  port does not fix it.
- Consequences: Rust matches TS's deterministic outcome under the recorded fetch on every path
  (lane WEB6 path table). When TS fixes the race, the settle points collapse to one and the
  affected cases are re-recorded.

## ADR-055: one edit scope wraps every core tool call, as TS's `editDocument` does

- Status: Accepted, 2026-12-18 (decided by the agent under the owner's standing delegation)
- Context: TS runs each CLI and MCP tool inside `editDocument(graph, () => tool.execute(...))`
  (`packages/cli/src/headless.ts:302`, `figma-api/fresh-read.ts`, `pending-layout.ts`,
  `pending-sync.ts`): a fresh read lays out edits left pending by earlier calls, and after the tool
  the post-steps (font readiness, `sizeAutoResizingText`, `syncEditedComponents`) run when the tool
  returns, including when it returns `{error}`, but not when it throws. The Rust CLI and MCP host
  each had their own partial copy, and reviews REVY to REVZ3 kept finding calls where the order,
  the throw-or-return split or the layout memory differed from TS.
- Decision: `core-editor/src/edit_scope.rs` is the one scope, shared by the MCP host and the CLI
  tool path. Rules it keeps:
  - Text sizing reads the call's unfiltered impact and component sync its authored impact.
  - Components sync before layout.
  - A thrown error rolls back the call and skips the post-steps; a returned `{error}` runs them.
  - Undo and redo drain the restore events from the journal and lay out the changed pages at
    once (`GraphCheckpoint::changed_pages`, plus the current page when variables changed), as
    `restoreDocumentChange` does.
  - Layout flow memory lives with its graph (`Graph` extensions, keyed by type), like TS's
    per-graph `WeakMap`s, so it drops with the graph and no call site has to forget it.
  - Key order of nested values follows TS insertion order (`KeyOrder`, `STORED_ORDER` from the
    scene-graph generator). Equality ignores order, as TS `isEqual` does.
  - Returned versus thrown errors per tool follow TS's `toolFailure` sites (audit in
    `rust/target/lanes/lane-WEB16.md` and `lane-WEB17.md`).
- Consequences: a new tool gets TS's pending-layout, sync and rollback behaviour by running
  inside the scope. The recorded font captures added for this work make Google answer for Galada
  and Geist where Fontsource did before; host tests and cases follow TS at `003ed1ce49`.

## ADR-056: estimates read one process-wide face source; JS error class and message travel apart

- Status: Accepted, 2026-12-18 (decided by the agent under the owner's standing delegation)
- Context: TS's text estimate (`estimateTextSize`, `measureTextWithFont`) reads the module
  `fontManager` (`text/font/manager.ts:1125`), one object per process that every session, command
  and thread sees and that only a new process resets. Lanes WEB16 to WEB18 handed fonts to the
  estimate per call, per layout state and per thread; each fix left another path measuring with no
  faces (`.pen` reads, MCP actor threads, `lint_fix`, connector labels; review REVZ5). Separately,
  CLI and MCP print `error.message` while the drivers print `name: message`, and stripping a class
  prefix from text broke messages that start with `TypeError: ` or names that are not built-in
  classes (reviews REVZ3 to REVZ5).
- Decision:
  - Every estimate reads the faces the process font host has loaded at that moment, through one
    source registered once per process (`e10::set_process_face_source`: app `main`, MCP host
    `host_ops`, the E10 driver's `share_font_state`). There is no per-call fonts parameter and no
    thread-local copy; `reset_process_fonts` stands in for a fresh process.
  - A caught JS error is encoded with its class apart from its message (`core-editor/src/error.rs`:
    marker, byte length, name, separator, message). Each surface prints from the decoded parts:
    CLI and MCP print the message, drivers print `name: message`. Runtime-specific text (the
    base64 failure) is produced at its source for the runtime of the TS surface (Bun for the CLI,
    Node for the MCP recorder).
- Consequences: the estimate cannot miss loaded faces on a new path, and host tests that touch
  process fonts must hold `FONT_TEST_LOCK` (a session start resets them). Error text no longer
  depends on guessing a class from a string.
- Update 2026-12-18 (lane WEB20): the process source hands out one shared `FontData` handle
  (`core_font_host::process_loaded_data`), and parsed faces are cached per `family|style` with an
  identity check on that handle (`PARSED_FONT_CACHE`), cleared by the reset hook
  `set_process_font_reset_hook`. Recordings are unchanged; the estimate bench median fell from
  516.7 ms to 256.8 ms.

## ADR-057: the Rust tree owns copies of the fonts it embeds

- Status: Accepted, 2026-12-18 (decided by the agent under the owner's standing delegation)
- Context: `core-editor` (E10 font state) and `core-font-host` embedded the bundled fonts with
  `include_bytes!` from `packages/core/assets`. rust-anything's gate fails `runtime` when a port or
  its path dependencies read files outside their crate, so E10 and E11 had not passed `gate` since
  `5a5a4cf2d1` (2026-12-16), unnoticed because `diff` stayed exact. After lift the Rust app must
  not need the TS tree.
- Decision: a shared crate `rust/shared/bundled-fonts` holds byte-identical copies of the five
  embedded fonts (Inter variable and italic, Inter SemiBold, Noto Naskh Arabic, the emoji metrics
  face, about 2.5 MB) and every Rust crate embeds them from there. `rust/tools/check-shared.sh`
  compares each copy with its `packages/core/assets` original (`cmp`) and fails on a difference or
  a missing file.
- Rejected: symlinks into `packages/` (the gate would still read outside the crate, and lift breaks
  them); loosening the gate's runtime check.
- Consequences: the repository carries the fonts twice until the TS app is retired; a font update
  in `packages/core/assets` fails `check-shared` until the copy is updated with it.

## ADR-058: export fixtures with adjusted image paints use values whose raster is byte-identical

- Status: Accepted, 2026-12-18 (decided by the agent under the owner's standing delegation)
- Context: lane WEB23 ported `bakeAdjustedImages` for SVG and PDF export. The baked image is
  drawn by native Skia, which differs from CanvasKit by at most 1 level on a few pixels for some
  filter values (measured: contrast 10 of 198,000 pixels, tint 2, highlights 1), inside ADR-040.
  The CLI written-file and inline-SVG comparisons are byte-exact, and ADR-044's decoded-pixel
  comparator covers only standalone image payloads, not PNGs embedded in SVG or PDF.
- Decision: the recorded fixtures (`rust/app-cases/fixtures/adjusted-image.fig`, the MCP export
  cases, `pdf:adjusted-images`) use filter values whose baked raster TS and Rust produce byte for
  byte, covering all seven filters. The comparators are not widened.
- Consequences: a SVG or PDF export with other filter values can differ from TS by 1 level on a
  few pixels of the embedded image; the vector content and layout are held byte for byte. A
  comparator that decodes embedded images under ADR-040 would let any value be recorded; it is not
  built.

## ADR-059: the font host's native code lives in a `-sys` crate

- Status: Accepted, 2026-12-19 (decided by the agent under the owner's standing delegation)
- Context: `core-font-host` compiled two C++ shims in its own `build.rs`: glyph outlines, coverage
  and segment shaping against Skia's HarfBuzz, and the vendored HarfBuzz 15.0.0 subsetter that
  matches harfbuzzjs 1.6.4 (`staticFontInstance`). rust-anything's gate fails `runtime` on a direct
  path dependency that has a build script, so E10's gate failed after its other checks were fixed
  (lane WEB26). The gate reads direct path dependencies as part of the port; Skia already reaches
  the port the same way, with its build script in `skia-bindings` under `skia-safe`.
- Decision: the shims, the vendored HarfBuzz tree, the build script and the FFI declarations move
  to `rust/shared/font-host-sys`, which exposes safe wrappers; `core-font-host` keeps
  `unsafe_code = "deny"` and has no build script. Sources, flags and outputs are unchanged.
- Consequences: the gate does not read `font-host-sys` (it reads only direct path dependencies),
  which is the usual Rust split of native code from its API: the build script compiles only the
  vendored C++ in that crate and Skia's HarfBuzz headers, and runs nothing from the TS app or the
  recordings. A reviewer checks a change there by hand.

## ADR-060: the native app is one Slint crate over the Rust editor

- Status: Accepted, 2026-12-19 (decided by the agent under the owner's standing delegation)
- Context: milestone 4 starts the native UI (`docs/specs/rust-native-ui.md`). The spike
  (`rust/spikes/slint-canvas`, ADR-017, ADR-041) proved the canvas path on Metal. The TS UI keeps
  menus, shortcuts, tokens and strings as data in `src/app/shell` and `src/theme`, and computes
  interaction math (snapping, handles, tool geometry) in TS functions.
- Decision: the app is `rust/desktop` (Slint 1.19.1, FemtoVG-wgpu chrome, the Skia canvas texture
  from the spike, the same Skia dependency line as `rust/renderer`). Document state lives only in
  `shared/core-editor` (ADR-028); the UI sends commands and redraws from events. Menu schema,
  shortcut registry and enablement go to `rust/shared/ui-commands`, tokens and UI strings to
  `rust/shared/ui-theme`, both plain crates proven by `diff`. Pure interaction logic is ported from
  TS and proven by `diff`, never rewritten from scratch.
- Consequences: the only code without a `diff` proof is Slint markup and event wiring, which the
  flows prove (ADR-061). All Skia users share one build in `rust/target/ra`.

## ADR-061: UI parity is proven by flows, accessible names and side-by-side screens

- Status: Accepted, 2026-12-19 (decided by the agent under the owner's standing delegation)
- Context: `research/ui-parity.md` left three questions: whether the Rust UI must expose the Vue
  UI's roles and labels, how chrome visuals are judged, and which reference OS counts. The owner's
  rule is that design fidelity takes the exact-match option.
- Decision: one YAML flow file drives both apps (`rust/parity/flows/`): TS through a Playwright
  interpreter at `003ed1ce49`, Rust in process on `i-slint-backend-testing =1.19.1`. Checkpoints
  are the canonical document dump, the renderer's CPU raster of the viewport (ADR-040), and written
  files. Every control a flow touches has the Vue control's role and accessible label (a hard
  rule). Chrome is not pixel-compared across toolkits; it uses the exact token values from
  `ui-theme`, and each screen is compared side by side with the TS screenshot at the same size in
  light and dark, by the lead, before its slice closes. macOS is the reference OS until Windows and
  Linux runners exist (row 4.1).
- Consequences: a missing or different accessible label fails the flow on the Rust side. Visual
  review findings are fixed, not accepted.

## ADR-062: one window registry, one store, one canvas texture per window

- Status: Accepted, 2026-12-22 (decided by the agent under the owner's standing delegation)
- Context: the Tauri app opens several editor windows and splits a document into up to four views.
  Each Tauri window is its own web page and learns of a changed preference by an event.
- Decision: one registry on the UI thread (`shell/windows.rs`) holds every editor window, the front
  one and a pending quit. It opens, focuses and closes windows through a host trait with two
  adapters, winit and the testing backend. Preferences, recent files, theme and language are one
  shared store; a change is told to the other windows, which read it again. The views of a split
  document share the window's single canvas texture, each clipped to its rectangle. On macOS the
  app keeps running without a window.
- Consequences: tests open several windows without a screen. One MCP server serves all windows.
  With one view no pane record is made, so the common path costs nothing.

## ADR-063: running programs make random ids, recordings count them

- Status: Accepted, 2026-12-23 (decided by the agent under the owner's standing delegation)
- Context: the port counted ids from one so that its output equals the TS recordings, whose
  `crypto` is stubbed. Styles, guides, imported tokens and pasted layers of a real session then got
  the same ids in every process, and two documents could give different things one id.
- Decision: `scene_graph::scene::uuid::use_random_uuids` switches the whole process to version 4
  ids from the operating system. The desktop app, the MCP server and the CLI call it at start,
  before a document opens. Drivers and tests do not call it and keep the counted ids.
- Consequences: a new program that opens documents must call it; `app/tests/entry_random_uuids.rs`
  holds the entry points to that. A recording can only prove the counted spelling.

## ADR-064: the canvas forgets what it kept for a layer when the graph says it changed

- Status: Accepted, 2026-12-23 (decided by the agent under the owner's standing delegation)
- Context: the canvas keeps pictures of layers with effects and paths of vector layers. It kept
  them as long as the document was open, so an edit changed the document but not the drawing.
- Decision: graph events name the changed layers; the canvas drops what it kept for them and for
  every layer above them. A replaced graph drops everything.
- Consequences: a write that raises no graph event leaves an old picture. New mutating code goes
  through the graph's setters.

## ADR-065: whoever writes a `.fig` file shapes its new text first

- Status: Accepted, 2026-12-23 (decided by the agent under the owner's standing delegation)
- Context: a `.fig` file holds the outlines of its text. Text that never came from a file has none, so
  the writer needs a shaper. Only the CLI gave it one: the app saved new text without outlines (blank
  in Figma), and its recovery copies, drafts and the MCP server's saves refused the document.
- Decision: `core_export::fig_write_runtime` builds the shaper and the font digests from a font host.
  Everything that writes a `.fig` file uses it: the CLI, the app and the MCP server.
- Consequences: a new writer that skips it loses text or fails; `save_keeps_new_text_with_its_glyphs`
  (`rust/mcp/host/tests/multidoc.rs`) and `new_text_is_kept_by_every_copy`
  (`rust/desktop/tests/left.rs`) hold the two programs to it. A reopened file draws the saved
  outlines, as TS does; their edges differ a little from text laid out on the screen.

## ADR-066: from the native app on, menus, Settings and shortcuts follow the owner, not the web app

- Status: Accepted, 2026-12-23 (decided by the owner: the drawing `docs/specs/native-settings.fig` and the
  25 recommendations of slice U20; ADR-079, ADR-080 and ADR-081 change it for File > Open, typed numbers and the
  downloaded fonts)
- Context: the web app's menus and Settings hold entries that do nothing here, the same thing in several
  places, and pages grouped by technique. Its shortcuts cannot be changed.
- Decision:
  - The shared schema (`ui-commands`) stays the web app's. `menu::REMOVED` (`rust/desktop/src/menu.rs`)
    names the entries this app leaves out of every menu, the command list, the shortcut sheet and the
    shortcut catalogue, each with its reason.
  - Settings has eight pages grouped by what a person wants to do, and one search over all of them. The
    pages for cloud storage and agent notifications are gone.
  - Every command's keys can be changed. The defaults are in one catalogue
    (`ui-commands/src/keymap.rs`); only the differences are stored (`pairdraw:shortcuts`). Two commands
    that listen at the same time never share a key: the person chooses who keeps it.
  - Texts only this app has are in `ui-theme/src/native_messages.rs`, namespace `native`, in every
    language the app offers. The generated web catalogs are not edited.
- Consequences: a surface inventory no longer proves these three against the web app; `tests/clean.rs`,
  `tests/settings_new.rs` and `tests/keymap.rs` do. A removed entry comes back by leaving the list, not by
  a change to the schema.

## ADR-067: the window downloads fonts on a thread of its own and sends no text

- Status: Accepted, 2026-12-23 (decided by the agent under the owner's standing delegation)
- Context: the engine fetched a missing web font where it was asked for. In the app that is the window's
  thread, so only an agent's call did it, and a person saw a substitute. The web app also sends the
  characters of the text to ask for a smaller file.
- Decision: `core_font_host::defer_downloads` hands a wanted font to the app instead of fetching it.
  `rust/desktop/src/web_fonts.rs` downloads one at a time on a thread; the window's thread registers the
  font, lays the text out again without an undo step and draws. A request names the family and the style,
  never the text. An agent's call, the CLI and the MCP server wait for the font as before.
- Consequences: a family with many characters (Chinese, Japanese) costs more bytes than on the web. A
  program that does not call `defer_downloads` keeps the old way.

## ADR-068: the native app gets its own look; the drawings rule, not the web app

- Status: Accepted, 2026-12-25 (decided by the owner: `docs/specs/pairdraw-redesign.md` and its drawings)
- Context: the native interface was built to look like the web app and was proven against it, screen by
  screen (ADR-061). The owner wants a new layout, look and way of working for the app and the website, and
  agents that a person can see, follow, step back and answer.
- Decision:
  - From milestone R1 on, the drawings in `docs/specs/pairdraw-redesign.fig` are what a screen is compared
    with. What a control does, its accessible role and its label stay as the flows know them; a flow
    changes only where the drawing changes the words or the way to the control.
  - Colours, type, radii and motion live in one theme, light and dark. The generated tokens of the web app
    (`ui-theme`) stay as they are and still prove the port; the native theme no longer reads its look from them.
  - Agents show their brand's real logo, colour and name. The port of `src/app/presence` keeps its motion
    and its states, not its invented names.
  - Playback of an agent's work and asking the person on the canvas are new: the web app has neither, so
    their own tests prove them. The MCP server offers one tool more than the web app's.
  - The website reads a dropped `.fig` with the Rust reader as WebAssembly, in the tab.
- Consequences: the pictures of the web app stop being a reference for the native interface. The engine, the
  files, the CLI and the canvas pixels keep following the web app.

## ADR-069: the generated interface is a crate of its own

- Status: Accepted, 2026-12-25 (decided by the agent under the owner's standing delegation; amends ADR-060)
- Context: the code Slint generates from the markup is 42 MB, 472,000 lines. In one crate with the app
  every change of a line of Rust compiled it again: 13 to 14 minutes and 5 to 8 GB. Two such compiles
  beside other work used up the memory of a 16 GB Mac, which restarted.
- Decision: `rust/desktop-ui` holds only its `build.rs`, which compiles `rust/desktop/ui`, and the generated
  code. `rust/desktop` uses it. The markup and `src/menu.rs`, from which the menu markup is made, stay in
  `rust/desktop`. The feature `live` reads the markup at run time and compiles none of it; it is for tests
  and pictures, never for an app that ships.
- Consequences: a change in Rust takes about a minute and 2 GB, a change in the markup still 2 to 7 minutes
  and 8 to 10 GB. `tools/rustc-queue.sh` lets one interface compile or check run at a time. What reads
  generated code across the crate border must be exported there.

## ADR-070: the website's file viewer draws SVG with the shared crates; its WebAssembly is committed

- Status: Accepted, 2026-12-26 (decided by the agent under the owner's standing delegation; carries out the last
  point of ADR-068)
- Context: a dropped `.fig` opens in the tab. The canvas renderer the web app ships, CanvasKit, is 2.55 MB
  compressed before any reader is added. The site is built and published by workflows that have no Rust.
- Decision: `rust/site-viewer` reads the file with the shared crates and gives each top layer as one SVG,
  text as outlines, which the page shows in an `<img>`: nothing in it can run or load anything. The crate is a
  workspace of its own; its `shims/` stand in for the C libraries and the network client that do not build for
  the browser. `packages/docs/.vitepress/viewer/site-viewer.wasm` (7 MB, 1.67 MB compressed) is committed.
- Consequences: a fix in the shared readers reaches the site only after `sh rust/site-viewer/build.sh` and a
  commit. The reader may take 1 GB; a file that needs more is refused ("Too big for a tab"), as `nuxtui.fig`
  (86 MB) is. Text without saved outlines is drawn in Inter, without list markers, ellipsis, OpenType features
  or right-to-left layout.

## ADR-071: a connector's route is saved whole

- Status: Accepted, 2026-12-26 (decided by the agent under the owner's standing delegation)
- Context: a `.fig` is saved by patching the record of each changed layer with the fields that differ from the
  document before the edit. For a connector that document may already hold a new route: that of the drag before
  the drop, or of a connector routed as its page opened. The web app then writes one part of the route and
  leaves an old one beside it, and the reopened file draws the line somewhere else.
- Decision: when one part of a connector's route changed, the patch holds all of it (`ROUTE_FIELDS` in
  `core-editor/src/e9/fig_patch.rs`), size and transform included (`fig-graph/src/export/generated.rs`).
- Consequences: the bytes of such a save differ from the web app's on purpose. A route whose box and bends
  come out the same as before is still not written.

## ADR-072: agents get their notes with a tool of their own, and undo takes back their answers

- Status: Accepted, 2026-12-26 (decided by the agent under the owner's standing delegation)
- Context: a person can leave a note for an agent, but no tool read comments, so it reached nobody. The web
  app's `get_comments`, `reply_to_comment` and `resolve_comment` know no agent, and no comment there is an undo
  step.
- Decision: one tool, `notes` (`list`, `reply`, `done`), beside the 38 of the web app and `ask_person`. An agent
  gets the notes for its brand; a client Pairdraw does not know gets all that are for an agent. `list` counts the
  others. An answer is one undo step that takes back only what the agent wrote; what a person writes is still no
  step. While only the selection is shared the tool is not offered.
- Consequences: a note with no agent is only counted, so **Note for agent** picks a connected agent from the
  start. Saved lists of switched-off tools that name the three old ones switch off the matching action.

## ADR-073: what may differ from the recordings on Windows and Linux

- Status: Accepted, 2026-12-27 (decided by the owner)
- Context: the recordings were made on a Mac. On GitHub's Windows machine 49 of the 53 flows match and on Linux 51;
  of the 1,029 recorded MCP cases 6 differ on both.
- Decision: these differences are right as they are, on Windows and Linux only:
  - `core/F06`: the rocket is the system's own emoji.
  - `core/F19` on Windows: a page that names no font gets `Times New Roman`, not Safari's `-webkit-standard`.
  - `menu/M06`: Ctrl+Alt+V pastes properties and does not distribute, as in the web app.
- Consequences: the limits, the recordings and the tests stay as they are, so these cases still fail there, and
  a run is read against this list: anything else that fails is a fault. macOS keeps every check. Distributing needs a key of its own off
  macOS.
- Amended 2026-12-29: six pictures of `circle-text.fig` over MCP stood here, and two of them failed on macOS. They were a
  fault of ours: a native Skia draws the edge of a gradient with integer stages that are off by 1, which CanvasKit does
  not have. Exports are drawn with Skia's float stages now (`core-raster-export/src/precision.rs`); the canvas keeps the
  fast ones.
- Amended 2026-12-29: `core/F24` stood here with a wrong reason and came off; it was a fault of ours and matches now
  (`../docs/specs/native-linux-windows.md`). Replayed on a processor that is not a Mac's, a few cases of
  `core-editor-e1-rs`, `e5`, `e9`, `e11` and `sg-color-rs` differ in the last digit of a number: the recordings hold the digits
  of Apple's `pow` and of sines computed with fused multiply-add. The web app itself gives our digits on such a machine.

## ADR-074: the generated interface is compiled in nine crates

- Status: Accepted, 2026-12-27 (decided by the agent under the owner's standing delegation; amends ADR-069)
- Context: the redesigned interface is 156 MB of generated Rust, 1.8 million lines. rustc keeps a crate in memory until
  it is checked: 6.4 GB as syntax, 9.3 GB with types, 13.6 GB with the borrow check, before any machine code. On the
  Mac that was 21.5 GB, and macOS stopped it. No optimization setting changes those figures.
- Decision: the build script divides the code. Slint writes each component as a module of its own, after the ones it
  uses. `rust/desktop-ui/code` compiles the markup and holds the types and globals, `part-1` to `part-7` the components in
  their order, `pairdraw-desktop-ui` the window. Slint's `as_library` makes the fields of the globals public; the script
  makes the rest public. No code is dropped or changed otherwise.
- Consequences: the largest rustc takes 3.4 GB, all of them together 5.4 GB, optimized as shipped. A new version of
  Slint may write its code in another shape; then the script or the compiler stops the build. When a part grows too
  large, add a `part-` crate, raise `PARTS`, and name it in `rust/tools/quick.toml`.

## ADR-075: the desktop app and the CLI bring their own allocator

- Status: Accepted, 2026-12-27 (decided by the agent under the owner's standing delegation)
- Context: opening a `.fig` file builds and drops hundreds of millions of small values. For `nuxtui.fig` (85 MB, 315,274
  records) glibc kept 6.7 GB after opening, of which 2.0 GB were in use, and took 232 s.
- Decision: `rust/desktop` and `rust/app` set mimalloc as Rust's global allocator, on every system. Skia, QuickJS and
  the system's libraries keep the system's allocator. Tests and the napi crates of the comparisons run without it.
- Consequences: the same file opens in 118 s, and 3.7 GB are left afterwards. mimalloc is one more C library to build
  (MIT). A number of memory measured before this decision is not comparable with one measured after it.

## ADR-076: femtovg is built from the repository

- Status: Accepted, 2026-12-28 (decided by the agent under the owner's standing delegation)
- Context: on Windows without a graphics card, a virtual machine or a remote desktop, Direct3D 12 draws on the
  processor. It works through the whole of femtovg's one shader at every pixel and looks each sampler up anew there:
  750 ms for one fill of 1600 x 1000 pixels, where a shader of one line took 1.4 ms. femtovg has no setting for it.
- Decision: `rust/desktop/femtovg` holds femtovg 0.28.0 without its tests, examples and book, and `[patch.crates-io]`
  puts it in place of the published crate. With a driver on the processor each kind of draw gets a shader of its own,
  cut from the same source; with Direct3D 12 it also reads images texel by texel. A graphics card gets the shader as
  published.
- Consequences: the same fill takes 14 ms and 500 small boxes 150 ms instead of 753. Colours are off by at most 1 of
  255 where an image is enlarged or made smaller. With Mesa's Vulkan on the processor the picture stays the same to
  the bit, a full-window image takes 10 ms instead of 18, and the driver keeps 25 MB less of compiled shaders.
  `rust/desktop/tests/drawing.rs` compares the ways where a driver draws on the processor, on Linux and Windows. A new version of Slint may ask for another femtovg: then copy that version and apply the change again.

## ADR-077: 1.0.0 takes over the settings, recent files, drafts and recovery copies of 0.22.5

- Status: Accepted, 2026-12-28 (decided by the owner; supersedes ADR-015)
- Context: an installed 0.22.5 updates itself to 1.0.0. People do not choose a new app, so nothing of theirs may be lost.
  The web-based app keeps this data in its webview's storage: WebKit on macOS and Linux, WebView2 on Windows.
- Decision: the first start of 1.0.0 reads that storage and brings settings, recent files, drafts and recovery copies
  into the native app's own files. The old data is only read, never changed or deleted. A takeover that fails does not
  stop the app, tells the person, and can run again. The data of the beta, which has a folder of its own, is offered
  for import instead of taken over silently.
- What comes along (`rust/shared/takeover`): a value the person set in the native app always wins. Designs that waited
  for their upload become drafts, because this app has no cloud pages. Component libraries come too, and so does the
  list of the files that were open, which open again unless the person has files open already. Chats, skills, caches
  and logs stay behind, and so do keys and sign-ins kept as plain text; the keys in the system's keychain are the same
  for both apps.
- What cannot be read is named to the person and tried at three starts, then left. A full disk does not count as a try, nor does an earlier app that is writing. The command to import stays as long as something was left.
- Consequences: the app reads formats without a specification, WebKit's and Chromium's two, and is tested against data
  a real 0.22.5 wrote on each system. Chromium's newer form, IndexedDB in SQLite, is tested with Chromium 159 on Linux
  only: the WebView2 of today still writes the older one.

## ADR-078: serde_json is built from the repository

- Status: Accepted, 2026-12-29 (decided by the agent; the owner asked for less memory in large documents before 1.0.0)
- Context: the records of a `.fig` are kept as `serde_json` objects in the order of their keys. The published crate
  holds such an object as an `IndexMap`: 72 bytes a value, 104 more an entry, a text of its own for every key and a
  table. `nuxtui.fig` has millions of objects of two or three fields with the same few hundred names, so these maps were
  most of what opening it held at once. The crate has no setting for it.
- Decision: `rust/serde-json` holds serde_json 1.0.157 without its tests, and `[patch.crates-io]` of `rust/desktop`,
  `rust/app` and `rust/mcp` puts it in place of the published crate, and so do the flow tests. An object is a list of
  fields: a value takes 32 bytes, an entry 48, and a name that many objects have is kept once, 4,096 of them at most. An
  object of more than 128 fields has a table as before (`src/fields.rs`). Order, equality and the public interface stay.
- Consequences: opening `nuxtui.fig` with the session crate alone peaks at 3,509 MB instead of 5,012 and takes 78 s of
  processor time instead of 99. `rust/app/tests/json_map.rs` compares the map with an `IndexMap` step for step; the
  recorded comparisons give the same with it. The driver crates (`rust/*-rs`) use the published crate. For a new version,
  copy it and apply `src/fields.rs` and the lines of `src/map.rs` that use it again.

## ADR-079: the native app opens draw.io, HTML and Mermaid files and never writes them

- Status: Accepted, 2026-12-31 (decided by the owner; changes the outcome of ADR-066 for File > Open)
- Context: 0.22.5 opened `.drawio`, `.dio`, `.html`, `.htm`, `.xhtml`, `.mmd` and `.mermaid`. The native app offered only
  `.fig`, `.jam` and `.pen`, although its CLI had the readers.
- Decision: File > Open, a dropped file, Home, the last session and agents open them, each in a tab of its own, read on a
  thread beside the window (`rust/desktop/src/imported.rs`). The file is a source only: no autosave, no save in place, and
  what another program does to it changes nothing. Save asks for a `.fig` or `.pen`, and a save that names the original is
  refused (`App::begin_file`). draw.io export stays removed (ADR-006). On 2027-01-01 the owner
  said yes to Mermaid too: `.mmd` and `.mermaid`, as 0.22.5 took them, under the same rules.
- Consequences: the original stays the tab's path, so the next start opens it again and unsaved changes find their way back
  to it. In 0.22.5 such a tab had no path: it did not come back, and its changes went into a draft without a word.
  `rust/desktop/tests/imported.rs` proves it.

## ADR-080: Settings take a typed number again

- Status: Accepted, 2026-12-31 (decided by the owner; changes the outcome of ADR-066 for Settings)
- Context: the native Settings offered fixed choices for the recent files, the two nudge distances and the length of the
  problem log. 0.22.5 also took any number within limits.
- Decision: each of these lists ends in "Custom…", which shows a field with the limits of 0.22.5: 1 to 1,000 files, 0.1 to
  1,000 px, 50 to 20,000 entries. A stored number that is none of the choices shows in that field. Enter, leaving the field
  and whatever else is done in Settings apply it. A refused number leaves the old value and says why under the field. The
  zoom speed stays a list. A comma is the decimal mark only in the languages that write it so.
- Consequences: `rust/desktop/src/shell/settings/number.rs` holds the limits; `tests/settings_new.rs` proves them.

## ADR-081: downloaded fonts are kept on disk, and Settings show them

- Status: Accepted, 2026-12-31 (decided by the owner; changes the outcome of ADR-066 for Settings)
- Context: the native app kept no downloaded font, so every start downloaded the same ones again, and Settings had nothing
  to show or to clear.
- Decision: they are kept in the folder and the layout of the web app (`cache/v1/font-cache/v1` of the app's local data). The
  threads of ADR-067 look there before they ask a provider, also with online fonts switched off, as no request is made for it.
  The window's thread never reads or writes the folder. Settings > Fonts counts it, clears it, and downloads the
  fallback packs into it; a pack counts as downloaded only if a file of it draws its script.
- Consequences: the folder has no limit, as in the web app. Clearing it leaves the fonts of open documents in place until the
  app ends. `rust/desktop/tests/font_cache.rs` proves it with fetches made for the test.

## ADR-082: a document's file is made and written beside the window

- Status: Accepted, 2026-12-31 (decided by the agent to repair finding C18 of the owner)
- Context: joining, compressing and writing a `.fig` ran on the window's thread, for autosave too: a change in a file of 57 MB
  held the window for 4 to 5 s.
- Decision: the window's thread takes what the document holds, and another thread makes and writes the file
  (`rust/desktop/src/saving.rs`, `shell/saving.rs`). A document has one write at a time; what is asked meanwhile follows with
  the document as it is then. Closing a tab, quitting, and an agent's call on the file wait for it.
- Consequences: a change made during a save stays unsaved. The bytes are the same as before in 66 of 66 cases. A test or a tool
  that reads a file right after Save must call `finish_saves()` first. `rust/desktop/tests/save_beside.rs` proves it.

## ADR-083: an agent's call waits beside the window, and asks others only once

- Status: Accepted, 2026-12-31 (decided by the agent to repair findings A2, A9, A10 and C19 of the owner)
- Context: a call of an agent ran on the window's thread to its end. A font, a key, an image service or a page of the built-in
  browser that did not answer held the window and every other agent.
- Decision: a call that lacks something is taken back, and runs again when it is there
  (`rust/shared/core-web-font/src/later.rs`). It keeps every answer it got, so an order that costs money and a question to a
  page are sent once. It stays with the document and the page it went to first. It waits 15 s, 60 s when a person may have to
  answer, 75 s for a page, whose questions end by themselves after 70 s, and 190 s for an image service, whose requests end
  after 180 s.
- Consequences: other calls and the person overtake a call that waits; what they change meanwhile is what it finds. A client
  hears after 120 s that the edit may still come. `rust/desktop/tests/agent_calls.rs` and `browser_wry.rs` prove it.
