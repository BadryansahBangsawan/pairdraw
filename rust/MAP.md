# Pairdraw → Rust: map

Read this file first, then `HANDOFF.md`. This is the plan and the claims. The measured state is
`PORT_MAP.md`, generated with `rust-anything map --write` at each checkpoint; check this file against it.

## Goal

A native Rust Pairdraw for macOS, Windows and Linux: the same documents, CLI and agent tools as
the TypeScript app at `003ed1ce49`, minus the features the owner dropped. Behaviour is proven
case by case with `rust-anything`. The owner decides the cutover; until then the TS app stays the
product.

## Where things are

| File | What it holds |
|---|---|
| `DECISIONS.md` | The owner's decisions (ADR-001 to ADR-069) |
| `plan.md` | `rust-anything analyze --whole-app` output: every unit, its risks, waves |
| `research/*.md` | Evidence behind each decision, with sources |
| `GLOSSARY.md` | Pairdraw terms and their Rust names |
| `RULES.md` | Behaviour rules every port follows (`rust-anything rules`) |
| `HANDOFF.md` | Where the last session stopped and what comes next |
| `app-cases/` | Recorded TS CLI behaviour (trycmd cases, fixtures snapshot) |
| `parity/core-engine/`, `shared/core-editor` | Core engine drivers and the Rust editor (row 2.1) |
| `parity/` | Fixtures, the TS CLI wrapper, recording inputs, interaction flows, render references, SceneGraph drivers and traces (`parity/scene-graph/`) |
| `shared/` | Plain crates several ports use: mirrored npm libraries (fflate, svgpath, culori, xmldom, valibot, jsdiff, destr), JS facts (`js-object`, `js-json`, `js-value`), emit builders, the Rust scene graph with typed nodes, scene-graph leaf ports (`sg-color`, `sg-font-style`, `sg-gradient`, `sg-vector-network`, `sg-shaders`), the Kiwi decoder (`kiwi`); checked by `tools/check-shared.sh` (ADR-021, ADR-026) |
| `tools/` | `check-shared.sh`, `recordings.sh` (gzipped recordings; `check` finds inputs and functions a recording lost), `build-slot.sh` (three builds at once), `cargo-dev.sh` (the same with the desktop crates unoptimized), `ui-shot.sh` (a picture of changed markup), `wire-patch.py` |
| `../docs/specs/rust-scene-graph.md` | The SceneGraph port spec (approved 2026-12-10) |
| `../docs/specs/rust-rewrite.md` | The short spec the owner approved |
| `../docs/specs/rust-native-ui.md` | Milestone 4 slices U0-U20 and their proofs |

## Decisions (index)

| ADR | Decision |
|---|---|
| 001 | Worktree in `Repo Orang/pd-wt-durable/rust-rewrite`, branch `rust/rewrite`, push to `mine` only |
| 002 | In-app AI chat dropped |
| 003 | Cloud, web/PWA, embed, WebMCP, extensions, P2P dropped |
| 004 | No user-facing JavaScript (eval, plugins; script layers later) |
| 005 | MCP tools consolidated; new tools defined as old TS tool calls; spec before the MCP milestone |
| 006 | Built-in browser and image AI kept; PPTX/draw.io export, plugins, tiled renderer, mobile HUD, Goodies, S3 dropped |
| 007 | Later: Mermaid import, Storybook export, video export, Slides, shader editor, script layers, statuses UI |
| 008 | Code panel static view; comments and design memory kept; MCP installer kept |
| 009 | macOS, Windows, Linux built and tested from the start |
| 010 | Checkpoints at the four milestones below |
| 011 | TS reference frozen at `003ed1ce49` |
| 012 | taffy with Yoga defaults set explicitly (superseded by 035) |
| 013 | skia-safe at git `c3c2677c` with FreeType alongside native |
| 014 | File compatibility = identical content |
| 015 | No migration of recovery, drafts or settings |
| 016 | Native app built in stages; napi scaffold bridges |
| 017 | Slint 1.19, royalty-free with AboutSlint; FemtoVG-wgpu chrome, Skia canvas in a wgpu texture |
| 018 | Browser = wry child webview; Linux on XWayland |
| 019 | One internal sandboxed QuickJS for render, Tailwind and ELK |
| 020 | Render tolerance set by the owner after calibration |
| 021 | npm libraries no crate reproduces are mirrored once in `rust/shared/` |
| 022 | JS runtime facts and builder names come from shared crates, not literals |
| 023 | Recordings over 50 MB are committed as `cases.jsonl.gz` |
| 024 | Random ids are verified through the SceneGraph |
| 025 | `formatListNumber` stays TS for now; draw.io writer removed; `--keep` list, new deps and gitleaks allowlist approved |
| 026 | Shared crates are plain libraries checked by `rust/tools/check-shared.sh` |
| 027 | The SceneGraph is verified through parity drivers, slice by slice |
| 028 | The Rust graph owns all state; commands in, an event journal out |
| 029 | Typed nodes, driver scripts checked against the TS types |
| 030 | SceneGraph drivers refuse cloning a layer into its own subtree |
| 031 | Out-of-scope CLI cases move aside; noisy CLI cases compare content |
| 032 | The Core engine is verified through parity drivers, slice by slice |
| 033 | MCP surface spec approved; Yoga-vs-taffy list (superseded by 035) |
| 034 | HTML parsed with html5ever (superseded by 036) |
| 035 | Layout: the pinned Yoga fork ported to Rust, no accepted layout differences |
| 036 | HTML: parse5 8.0.1 ported to Rust, no accepted parser differences |
| 037 | CLI shell: rustyline for Tab completion and Ctrl+C/Ctrl+D, proven in a PTY against the TS shell |
| 038 | A consolidated write is judged on the real app through the one core tool the shim sends |
| 039 | `.fig` `meta.json` Deflated; an unknown enum value decodes as absent, as in TS |
| 040 | Render parity tolerance: each channel within 2 on every pixel, all classes |
| 041 | Slint's Skia renderer crate replaced by an empty stand-in (one linked Skia) |
| 042 | Renderer verified by exact pixels against the TS picture played on the same Skia; slices R1-R10 |
| 043 | TS oracle recorded offline on every font manager; web fonts ported behind a stubbed fetch |
| 044 | Recorded image payloads compared by decoded pixels under ADR-040; encoded bytes are not compared |
| 045 | PDF export runs jsPDF 4.2.1 and svg2pdf.js 2.8.1 in the sandbox; glue in Rust; exact bytes with a fixed clock |
| 046 | WebP encoded with libwebp 1.6.0 (CanvasKit 0.41.1's), not Skia m158's bundled libwebp |
| 047 | Exported pixels unpremultiplied with CanvasKit's scalar (WASM) pipeline rule |
| 048 | Variable font instances cut by a vendored HarfBuzz 15.0.0 subsetter (harfbuzzjs 1.6.4's bytes) |
| 049 | Platform emoji drawn by the native app's OS emoji font, proven in milestone 4; headless uses Noto |
| 050 | Colour emoji differences are proven COLRv1 engine raster (probe), never tolerated |
| 051 | Headless Rust loads web fonts as headless TS does, through one fetch seam |
| 052 | Recorders run TS unmodified, one fresh session per recorded case |
| 053 | The PDF oracle runs one fresh process per fixture |
| 054 | The `.pen` font demand race is ported as TS runs it, and noted as a TS bug |
| 055 | One edit scope wraps every core tool call, as TS's `editDocument` does |
| 056 | Estimates read one process-wide face source; JS error class and message travel apart |
| 057 | The Rust tree owns copies of the fonts it embeds |
| 058 | Export fixtures with adjusted image paints use values whose raster is byte-identical |
| 059 | The font host's native code lives in a `-sys` crate |
| 060 | The native app is one Slint crate (`rust/desktop`) over the Rust editor; menus, shortcuts, tokens in plain crates |
| 061 | UI parity by flows on both apps, the Vue UI's accessible names, side-by-side screens |
| 062 | One window registry and one store for all editor windows; one canvas texture per window |
| 063 | Running programs make random ids; drivers and tests count them |
| 064 | The canvas forgets what it kept for a layer when a graph event names it |
| 065 | Every `.fig` writer shapes new text through `core_export::fig_write_runtime` |
| 066 | The native app's menus, Settings and shortcuts follow the owner, not the web app |
| 067 | The window downloads fonts on a thread of its own and sends no text |
| 068 | The native app gets its own look: the approved drawings rule, not the web app |
| 069 | The interface Slint generates is a crate of its own (`rust/desktop-ui`) |
| 070 | The website's file viewer draws SVG with the shared crates; its WebAssembly is committed |
| 071 | A connector's route is saved whole, on purpose different from the web app |
| 072 | Agents get their notes with a tool of their own, and undo takes back their answers |
| 073 | What may differ from the recordings on Windows and Linux |
| 074 | The generated interface is compiled in nine crates |

## Work, by milestone

A session claims one row (`claimed by <session> <date>`), ports its units in `plan.md` wave order,
and marks it `done` with the gate and replay results. Units inside a row are the `plan.md` units of
those folders; a tangled piece in `plan.md` is ported as one unit.

### Milestone 1: leaf libraries (checkpoint 1)

| Row | Source | Units | Lines | State |
|---|---|---:|---:|---|
| 1.1 Kiwi codec | `packages/kiwi` | 2 | 2,320 | in progress: `schema-runtime-rs` parser, encoder, lookups and `validateSchema`/`expectFieldNumber`/`expectEnumValue` gated (1918/1918, port in `shared/kiwi-text-schema`); decoder, compiled schema tables and `extractFigPageManifest` gated through a data-only driver (`kiwi-decode-rs` 5409/5409, on `shared/kiwi`); `fig-rs` (`.fig` archive codec) gated; the WASM codec loaders (`loadFigData*`, `initCodec`) have no native counterpart (fflate is native) |
| 1.2 `.fig` | `packages/fig` | 31 | 15,585 | in progress: classification, source metadata, thumbnail, path, component, fonts, vector, style, text gated; font node changes gated; paint, annotations, variable, plugin data, archive, generated, derived text gated; images waits on S1's shared value model and S5's shader schema (size); zip not bridgeable; document fragment and variables, override source index and bindings, export slots/context/claims, record-patch slot content and pages, clipboard import gated; `forEachImageReference`, `figmaStyleName`, `convertFills`/`convertStrokes` with the color resolver, and the style and vector override fills in Rust through own-root drivers (`fig-image-refs-rs`, `fig-style-name-rs`, `fig-convert-paints-rs`, `fig-style-fills-rs`, `fig-vector-fills-rs`); `importStyleRuns` and `textRunVariableBindings` through `fig-style-runs-rs` (1191/1191, on `shared/fig-style-runs` and `shared/fig-font`); graph-taking exports as ops in `fig-graph-rs` (1793/1793, on `shared/fig-graph` and `shared/fig-import`): `sceneNodeToKiwi`, `nodeChangeToProps`, `materializeInstance`, variable resources, occurrence structure, component checkpoints; left: the occurrence interpreter and `materializeComponentClosure` (lane F4, 2026-12-11). Closing 2026-12-14: every fig-* `js_only` list is empty; `fig-graph-rs` 3004 and `fig-patch-rs` 503 record from inputs in the repo; `.fig` write and patch handle behaviours, annotation categories, guides, page backgrounds and images; only text shaping waits (milestone 3) |
| 1.3 `.pen` | `packages/pen` | 25 | 4,185 | in progress: 10 units' pure helpers gated (incl. annotations); `assets` gated; `write` warning text gated; `.pen` parsing, `readPen` into the Rust graph and `writePen` in Rust (`shared/pen`, `pen-graph-rs` 1703/1703, gate passed); `fonts`/`imports` options and library roots now in `readPen`; every other pen export as ops in `pen-ops-rs` (392/392, 280 hand scripts); `readPenFile`'s native form reads a path (`pen::read_pen_file`, Node's error text); its browser `File` wrapper has no native counterpart |
| 1.4 draw.io reader | `packages/drawio` (reader only) | 8 | 498 | in progress: `style`, `embedded`, `inflate`, `read` gated (on shared fflate and xmldom); every pure export in Rust; `drawioRoot` and `readDrawIORoot` in Rust through `drawio-root-rs` (224/224, on `shared/drawio-read`); `parseXML` is `shared/xmldom`'s `parse_from_string` internally (its DOM `Element` result cannot cross a bridge); the model stays TS |
| 1.5 emit | `packages/emit` | 4 | 373 | in progress: ESTree builders and Vue helpers gated; JSX builders gated (recording gzipped, ADR-023); builders shared in `rust/shared/emit`; `fill` and the printers in Rust on `rust/shared/esrap` (esrap 2.3.13, ts/tsx, the options the package passes): `emit-jsx-rs` 2850/2850, `emit-vue-rs` 2363/2363; the parsers `parseModule`, `parseExpression`, `parseType` on `rust/shared/acorn` (acorn 8.18.0 + `@sveltejs/acorn-typescript` 1.0.13; every repo `.ts` source, 3956 files, parses to the same AST), `estree-rs` 3699/3699; acorn's RegExp pattern validator is being ported (lane M1-D) |
| 1.6 scene graph | `packages/scene-graph` | 79 | 23,723 | in progress: 10 leaf units gated (order keys with `siblingOrderKeys` through `sg-sibling-keys-rs`, ancestor turn with `ancestorTurnOf` through `sg-ancestor-turn-of-rs`, font style, variant names, export format/scale, asset keys, shared style kinds, arrow caps, vector network); `ids` verified through the SceneGraph (ADR-024); gradient, effects, clipping, parse-path, color (on shared culori) gated; css, layout, connectors, variables, comments, icons, shaders, instance overrides, transfer, shape-with-text, behaviours, stickies, FigJam, plugin data gated; mutation impact, images, coordinates, node defaults, snap, resize, geometry gated; text: `formatListNumber` is ported with E6 (ADR-025); components with ids; the rest needs the SceneGraph itself: slices S1-S7 below, S0 driver spike gated; formula tokenizer gated; color, font style, gradient and vector network ports moved into shared crates |
| 1.7 DOM/CSS | `packages/dom-css` (minus Storybook export) | 18 | 12,737 | in progress: runtime CSS, behaviour states, behaviours, tokens gated; React export helpers gated (on shared emit); 30 graph-taking exports as ops in `dom-css-graph-rs` (1759/1759, on `shared/dom-css-graph`); HTML import on `shared/parse5` (ADR-036; `dom-css-graph-async-rs` 777/777: `htmlToSceneGraph`, `tailwindHTMLToSceneGraph`, `designDocumentToSceneGraph`), the static JSX source reader (`dom-css-jsx-source-rs` 367/367) and the Tailwind v4 compile in the sandbox (`tailwind-compile-rs` 229/229, third-party code only, ADR-019); export projection, components and the React and Vue emitters are ported (`dom-css-components-rs` 541, `dom-css-react-session-rs` 360, `dom-css-vue-session-rs` 120, `dom-css-graph-rs` 4986; every dom-css `js_only` list empty, 2026-12-14); the browser runtime needs the milestone 4 webview |
| 1.8 design JSX | `packages/design-jsx` (render on QuickJS, ADR-019) | 39 | 7,905 | in progress: definitions, effects, paints, tree, variables, overrides, connectors, elements, behaviours, text content, streaming literal helpers gated; `transform.ts` runs sucrase/acorn in the sandbox with the rest in Rust (`design-jsx-transform-rs` 654/654), the render path and helpers are Rust (`design-jsx-render-rs` 335/335, `design-jsx-extra-ops-rs` 791/791: renderer, cooperative render, helpers, `emitPadding`, `isVariableInput`, variable definitions); 21 graph-taking exports as ops in `design-jsx-graph-rs` (666/666, on `shared/design-jsx`) and the renderer in `design-jsx-render-graph-rs` (236/236); `elementProps`/`elementPropsByName`/`elementSchema`/`elementOwnLayer` from generated tables (`design-jsx-elements-rs` 1344/1344; `parity/design-jsx/build/element-data.ts` regenerates `src/data.rs`); `parseJSXAttributes` runs the pinned `@lezer/javascript` 1.5.4 in the sandbox (`design-jsx-attributes-rs` 244/244, 6000-source fuzz 0 differences; `shared/design-jsx/refresh-lezer.sh`); the streaming parser and `projectPreview` have no consumer once the AI chat is dropped (ADR-002); parked with that ADR |

#### Row 1.6, SceneGraph slices (spec `../docs/specs/rust-scene-graph.md`, evidence `research/scene-graph.md`)

Approved 2026-12-10 (ADR-027 to ADR-029). Each slice adds ops to a parity driver in
`parity/scene-graph/`, its own driver crate, and code to `shared/scene-graph`. Rust lines are
estimates.

| Slice | TS lines left | Needs | Rust lines (estimate) | Lanes | State |
|---|---:|---|---:|---|---|
| S1 graph core (no variables): typed nodes, tree, updates, restore, previews, scopes, events, source marks | 4,862 | S0 | 7,000-9,000 | 1 | done 2026-12-10: `sg-core-rs` 930/930, gate passed (the known difference is gone since ADR-030; recount 2026-12-14) |
| S2 hit test, snap, group bounds, guides, comments | 1,067 | S1 | ~1,500 | 1 | done 2026-12-10: `sg-spatial-rs` 661/661, gate passed (`listCommentThreads` takes no graph) |
| S3 variables, bound paints, token sources; S1 scripts rerun with variables | 2,564 | S1 | ~4,000 | 1 | done 2026-12-10: `sg-variables-graph-rs` 1256/1256 with shader uniform bindings, gate passed twice |
| S5 feature modules (color, behaviours, resize, connectors, figjam, scaling, layout, css, polygon, statuses, design memory, shared styles, icons) | 2,873 | S1 | ~4,500 | 2 | done 2026-12-10, `iconGlyph`/`isIconModified` included (regions keep their key order, ADR-029): `sg-features-rs` 846/846, gate passed |
| S4 instances, components, slots | 2,560 | S1, S3 | ~4,000 | 1-2 | done 2026-12-10 with the slot claim undo snapshots and `slots/owners.ts`: `sg-instances-graph-rs` 1039/1039 with S6, gate passed twice; ops in `shared/sg-instance-ops` |
| S6 variations and scaling on instances | 345 | S4 | ~600 | with S4 | done 2026-12-10 in `sg-instances-graph-rs` (1039/1039, gate passed twice) |
| S7 checkpoint, transfer, undo, mutation impact | 1,233 | S3, S4 | ~2,000 | 1 | done 2026-12-11: `sg-history-graph-rs` 1258/1258 with checkpoints, transfer and `collectSceneMutation`, gate passed three times; Graph gains a preview-capture hook, `documentKind` and the `.fig` schema fields |
| Other packages' graph-taking exports as `fn` ops: fig 29, pen 12, dom-css 32, design-jsx 51 | — | per slice | — | 2-3 | in progress 2026-12-11: pen done; fig 23/29; dom-css 30 (rest needs parse5/DOM/css-tree); design-jsx 21 |

### Milestone 2: engine, CLI and MCP (checkpoint 2)

| Row | Source | Units | Lines | State |
|---|---|---:|---:|---|
| 2.1 Core engine | `packages/core` minus `canvas/` (editor, layout on `shared/yoga`, text, vector, io, tools, figma-api, design memory, lint) | ~120 | ~85,000 | in progress 2026-12-13: plain-value helpers in 69 `core-*` crates gated (`core-*` crates, plus overlaps, token stylesheet, font readiness, document diff, token export, library revisions); the editor is ported in slices E1-E11 (table below, ADR-032), all on the headless path; left: the milestone 3 parts (CanvasKit text shaping and measurement, raster, the font host) and the `Unported` items each slice row names |
| 2.2 CLI | `packages/cli` minus `agent`, `models`, `eval` | 20 | 7,320 | done on the headless path 2026-12-13: Rust CLI in `rust/app` (every flag and help text; the commands it still lacks are in `HANDOFF.md`, state on 2026-12-26); 704 cases (692 + 3 library + 5 `.mmd` + 4 `export fig` page/node scopes); Rust-only replay 708/708 (2026-12-15, milestone 3: text measured by the font host, `.fig` writes shape text through `renderer/src/text/shape.rs` with decorations and font digests, previews and `check` render PNGs; 3 cases added for emoji clusters and decorations). The interactive `shell` reads lines with rustyline (ADR-037), proven against the TS shell in a PTY (`parity/cli/pty-shell.py`). `analyze-overlaps-gold` passes since the CLI path computes overlaps with the platform libm, as Bun's JavaScriptCore does (`compute_overlaps_for_cli`). Prepared by ADR-031 (39 cases out of scope, `.fig` cases compare a decoded dump). 2026-12-19 (milestone 3 closed): Rust-only replay 809/809 (web fonts on the product paths, adjusted-image SVG/PDF export, connector labels and text tools measured with loaded fonts); `convert-pen-font-settle` re-recorded without wildcards |
| 2.3 MCP spec | consolidated surface, approved by the owner (ADR-005) | — | — | done 2026-12-11: `../docs/specs/rust-mcp-surface.md` approved (ADR-033) |
| 2.4 MCP server | `packages/mcp` minus agents, as a Rust stdio bridge + in-app server | 17 | 5,415 | done on the headless path 2026-12-13: Rust stdio bridge, in-app server and editor `ToolHost` (`rust/mcp/`); the 959 recorded transcripts replay through the host and end to end over stdio: 729 match, 30 differ only in text height (E6 metrics, milestone 3), 200 unported: export/raster/fonts/`set_text`/`diff_visual` (milestone 3), `document`/`browser`/image AI (milestone 4); `history` runs the app's `undo`/`redo` RPC with a checkpoint stack, recorded against the real app (`parity/mcp/app-record.ts`). 2026-12-14: design memory get/check/record and the edit guard run in the host, also as the app's core tools `get_design_memory`/`record_design_decision`; `switch_page` and `list_documents` run; the real-app recording now runs in the agent session (single-process Chromium, HANDOFF) and adds the editor-step and vector-edit refusals and the `set_fill`/`record_design_decision` undo labels; `list_documents` without an app is recorded through the product's stdio bridge; the consolidated `set_appearance` fill and `design_memory` record are judged on the real app through the core step the shim sends (ADR-038, `history` 47 cases). 2026-12-15 (milestone 3): 977 transcripts replay 890 match, 2 differ, 85 unported (2026-12-16: the 3 SVG import cases lane REC3 recorded match, `run_import` loads `svgImportFonts` faces first and measures with `measureTextWithFont`); export, `export_image`, `export_pdf`, `diff_visual`, fonts and `set_text` run on `core-export`/`core-font-host`; the 2 left are lossy encodes (`export_image/rand_5` WebP, `rand_10` JPEG) of pixels within ADR-040 that compression grows past 2 (TS's own picture played on Skia m158 gives Rust's bytes); the 85 unported are `browser`/`document`/image AI (milestone 4). The recorder stores `useMcpRoot`, written files and fresh font state per case. 2026-12-19 (milestone 3 closed): 1029 transcripts replay 942 match, 2 differ (the same lossy encodes), 85 unported; every core tool call runs in one edit scope as TS's `editDocument` (ADR-055); `set_text_range_style` is not in the 38-tool manifest, so it is covered by CLI cases only |

#### Row 2.1, Core engine slices (ADR-032; measurement and recipe in `research/core-engine.md`)

Drivers in `parity/core-engine/` run scripts on a real headless TS `createEditor`; the Rust editor
is `shared/core-editor`. Slices chain E1's ops (recipe in HANDOFF). TS lines are upper bounds.

| Slice | TS lines | Needs | State |
|---|---:|---|---|
| E1 editor core: state, selection, structure, undo, views, read-only, document settings, overlays | 6,050 | S1-S7 | done 2026-12-11: `core-editor-e1-rs` 651/651, `core-editor-e1b-rs` 601/601 (rename by pattern with JS `RegExp` semantics and colour-space convert included), gates passed |
| E2 layout (Yoga), nudge, previews, layout mode, variable bindings | 5,313 | E1 | done 2026-12-13 (ADR-035): `core-editor-e2-rs` 1040/1040, gates passed twice, no accepted differences; layout runs on `shared/yoga`, the pinned Yoga fork (`d96884e`) ported line by line and proven by `yoga-rs` (3456/3456: 3000 flex trees, 400 grid trees, hand cases); previews, layout modes and saved `.fig` geometry included |
| E3 history snapshots, pages, clipboard, delete/duplicate | 5,660 | E1, E2, E9 | done 2026-12-13: `core-editor-e3-rs` 765/765, gates passed; history snapshots, pages, clipboard, delete/duplicate, paste of Pairdraw snapshots, Figma clipboard HTML, styled HTML and plain text; a clipboard record with an unknown node key is refused at output like TS (ADR-029); 2026-12-19: a held-out draw can paste a corrupted Pairdraw clipboard node with an out-of-type enum (`blendMode: "PTSS_THROUGH"`): TS keeps the string, the typed Rust node refuses the paste (ADR-029, out of scope) |
| E4 components, instances, variants, variations, statuses, play | 4,175 | E1, E2 | done 2026-12-13: `core-editor-e4-rs` 1009/1009, gates passed; wired to E2 (slot wrap) and E6 (text properties); `resolvePlayState`, `focus.ts`; authoring text edits stay open: TS reaches them only through the CanvasKit text editor (`createEditor` has no headless one), milestone 3 |
| E5 shapes, vector, geometry, connectors, alignment, scale | 10,069 | E1, E2; path ops | done 2026-12-13: `core-editor-e5-rs` 1959/1959, gates passed, fuzz 9598/9598; connectors, pen/pencil (on `shared/core-vector`), image and gradient edit, stickies, shape-with-text, arrange through ELK in the sandbox (`shared/core-arrange`, own undo step like TS), the vector frame vectorize places beside an image; tracing the image's pixels decodes it with CanvasKit (`vector/vectorize/preprocess.ts`), and real path booleans are the renderer's (milestone 3) |
| E6 text engine and editing | 9,288 | E1, E2; FreeType | done 2026-12-11 on the headless path: `core-editor-e6-rs` 821/821, gates passed twice; `formatListNumber` ported (ordinals capped at 100000, ADR-025); `shared/core-text`; shaping, font loading and path text are the renderer's (milestone 3) |
| E7 variables, styles, tokens, design memory, icons, lint, library, prototype | 11,347 | E1, E2, E9 | done 2026-12-13: `core-editor-e7-rs` 1065/1065, gates passed; design memory describe/check and the edit guard (refusal, rollback, warnings, permitted memory changes; it also runs on the MCP and CLI tool paths); styles, token rules, lint fixes, contrast, lint with design memory, bound icons (`placeIcon`/`swapIcon` and `loadBoundIcons` redraw from the `icons` table given to `editorCreate`, which is also the editor's icon provider) |
| E8 Figma plugin API | 12,034 | E1, E2, E4-E6 | done 2026-12-13: `core-editor-e8-rs` 876/876, gates passed; instance sync through a live recorder accessor on sg-script, `createShapeWithText`, text style runs, range getters and setters, styled segments, paragraph methods, a `textStyleId` of any JS value (ADR-029 raw field), variant name sync, variable-bound paints, noise and texture effects, image and video paints, sticky and shape-with-text text, text character bindings; 2026-12-18/19: 897/897, gates passed; the driver loads fonts through TS `loadFontAsync` and calls every text node and range method, so the style and range setters' success paths and the `fontStyle` binding (`faceForStyle` on the font host) are recorded; values TS stores raw on typed text fields (`fontSize = "12"`, `textCase = "BOGUS"`, `fontWeight = "bold"`, ...) are refused by both drivers as out of type (ADR-029) |
| E9 document IO (fig, pen, svg, html, tokens, code, draw.io read), kiwi, design JSX | 18,174 | E2, E5, E6 | done on the headless path 2026-12-13: `core-editor-e9-rs` 5588/5588, gates passed; registry, `.pen` read/write, `.fig` open and save (page backgrounds, canvas guides, annotation categories, component behaviours and images included), design-token plan, `extractExportGraph`, SVG import, HTML parse and styles (`shared/html-dom`, ADR-034/036), HTML to layers, Tailwind in `readHTMLDocument`, `readCodeDocument`, Mermaid `.mmd` read (`shared/core-mermaid-layers`), fresh reads settled after the script like TS's `deferHtml`; `.fig` write of shaped text, pdf, pptx, raster, video and SVG/HTML text export need the renderer (milestone 3) |
| E10 tool layer (MCP/CLI tools) | 17,393 | E8, E9 | done on the headless path 2026-12-13: `core-editor-e10-rs` 1845/1845 (text, font and `render` tools added 2026-12-16), gates passed; read, structure, describe, calc, CSS, update/set_*, create_*, components, instances, booleans, variations, slots, connectors, vectors and paths, styles, variables, token-bound fills, get_jsx/diff_jsx, query_nodes (the XPath 3.1 surface fontoxpath 3.34 registers, `fontoxpath:evaluate` as XQuery, xspattern for `fn:matches`, every error text), arrange, token drift and sync, lint fix, `set_image_fill` from a URL through the host fetch; tool reads lay out pending edits first; 47 other TS tools unported (list in the E10R lane result); AI tools are dropped (ADR-002); 2026-12-19: gate passes again after the bundled fonts moved to `shared/bundled-fonts` (ADR-057) and the font host's native code to `shared/font-host-sys` (ADR-059); a held-out draw can still hit the 47 unported tools (`toolTable` lists 157 TS tools, 106 Rust) or the open XPath static-error messages, so a gate pass depends on the seed |
| E11 rpc, profiler, cache, assembled `createEditor` | 2,540 | all | done 2026-12-13: rpc (14 commands, `query`, `tokens --format dtcg` and `info` reader diagnostics included), resource cache, phase timer, capture session, assembled editor with a cross-slice pool of 1100 mixed scripts; `core-editor-e11-rs` 1654/1654 (2026-12-19: malformed reader diagnostics throw as TS does), gates passed; clipboard import and Pairdraw clipboard parse are E3's; the Figma clipboard HTML of text needs the shaper (milestone 3) |

### Milestone 3: renderer (checkpoint 3)

| Row | Source | Units | Lines | State |
|---|---|---:|---:|---|
| 3.1 Calibration | m149 vs m158 drift per fixture class; owner sets tolerances (ADR-020) | — | — | measured 2026-12-14 on macOS (`research/render-calibration.md`, tools in `parity/render/calib/`): 30 fixtures, Skia m158 within 2 of CanvasKit on every pixel (text, images, documents within 1); done: the owner set one bound, each channel within 2 on every pixel (ADR-040); rerun the players on Windows and Linux before their render parity counts |
| 3.2 Renderer | `packages/core/src/canvas` minus `renderer/tiles`, `issues` | ~25 | ~24,000 | done on the headless path 2026-12-19 (started 2026-12-15): `rust/renderer` slices R0-R10 played exact against the TS picture (ADR-042: scene 55/55, overlays 35/35), text through `core-font-host` (shaping, outlines, paragraphs, path text); coverage ledger `research/render-coverage.md` (1,236 TS functions: 972 ported, 947 proven, 239 out of scope with their caller, mostly the interactive GPU pipeline for milestone 4); the 25 not ported at first (color emoji, section statuses, flashes, path-text caret, region hatch, placeholders) are ported and proven by the `gap1` (3) and `gap2` (8) parity sets, the platform-emoji branch waits for the native app (ADR-049); colour emoji: the opt-in `gap1c` set records Noto Color Emoji and differs only by the proven COLRv1 engine raster (ADR-050, 2026-12-16); the CLI and MCP product paths load web fonts as headless TS does (ADR-051, Google and Fontsource through one fetch seam, replayed from recorded responses: `web_font_replay` 20/20), with one process-wide face source for estimates (ADR-056) and the bundled fonts owned by `shared/bundled-fonts` (ADR-057); the 25 ported but unreached (SVG import, grain, metadata) are reached by recorded cases (lane REC3); `docs/specs/rust-renderer.md` |
| 3.3 Raster, SVG and PDF export | `packages/core/src/io/formats/{raster,svg,pdf}` | — | 5,709 | done on the headless path 2026-12-19 (started 2026-12-15): raster on `core-raster-export`/`core-export` (PNG, JPEG, WebP with libwebp 1.6.0 ADR-046, unpremul ADR-047, `prepareForExport` font settling), SVG on `core-svg-export`/`core-svg-layout`, PDF on `core-pdf-export` (ADR-045, jsPDF and svg2pdf.js in the sandbox): `withPDFTextLayout` text, `fonts.ts` embedding and variable instances (ADR-048), `pdf-parity` 24/24 exact (text, embedded, variable and refused fonts, adjusted images), MCP `export_pdf` all match; image paints with adjustments are baked as TS `bakeAdjustedImages` does for SVG and PDF (`core-raster-export/src/adjusted_images.rs`, `renderer/src/adjusted_images.rs`; fixtures limited by ADR-058); the only `Unported` left in these crates is the platform-emoji raster (milestone 4, ADR-049), which no headless path reaches |

### Milestone 4: native UI (checkpoint 4)

| Row | Source | State |
|---|---|---|
| 4.1 Slint canvas spike | Skia canvas in a wgpu texture on Metal, D3D12, Vulkan (ADR-017) | Metal done 2026-12-14 (`spikes/slint-canvas`, `research/ui-framework.md` "Spike result"; ADR-041); D3D12 and Vulkan open, they need Windows and Linux machines |
| 4.2 App shell | windows, tabs, home, menus from `src/app/shell/menu/schema.ts`, shortcuts, themes, i18n | built 2026-12-23: state and proof in `docs/specs/rust-native-ui.md`; differences and open items in `HANDOFF.md` "State on 2026-12-24" |
| 4.3 Editor UI | canvas interaction, toolbar, layers, properties, components, variables, prototype, comments | built 2026-12-23: state and proof in `docs/specs/rust-native-ui.md`; differences and open items in `HANDOFF.md` "State on 2026-12-24" |
| 4.4 Desktop services | files and atomic save, autosave, recovery as files, fonts, keychain, MCP installer, browser (wry) | built 2026-12-23, without the update check and "Open with" (packaging): state and proof in `docs/specs/rust-native-ui.md`; differences and open items in `HANDOFF.md` "State on 2026-12-24" |
| 4.5 Image AI, stock, vectorize | HTTP clients and UI | built 2026-12-23: state and proof in `docs/specs/rust-native-ui.md`; differences and open items in `HANDOFF.md` "State on 2026-12-24" |

The UI is rewritten, not ported unit by unit (`src/`, `packages/vue`: 602 units, mostly `keep` in
`plan.md`). It is proven by `parity/flows.md` and render parity, not by `diff`.

### Redesign of the app and the website

Milestones R1 to R5 with a check per item: `../docs/specs/pairdraw-redesign.md`, drawings next to it (ADR-068). Approved
2026-12-25; being built.

### After the milestones

`rust-anything app lift`, `obligations --check` empty, then the owner decides the cutover.

## Open questions

| Question | Who decides | When |
|---|---|---|
| Render tolerance on Windows and Linux, if their calibration drifts past 2 (ADR-040) | owner | rows 3.2, 3.3 |

## Out of scope

- Dropped by ADR-002, 003, 004, 006: in-app AI chat and providers, `packages/harness`, Cloud
  (`packages/cloud` and app cloud code), web/PWA, embed, WebMCP, `packages/web-capture`,
  `extensions/*`, P2P rooms and voice, plugins, PPTX and draw.io export, tiled renderer, mobile HUD,
  Goodies and demo, S3 sync, Storybook stories.
- Later by ADR-007: `packages/mermaid`, Storybook export, video export, Slides, shader editor,
  script layers, statuses and variations UI (their data still loads, saves and renders).
- Never ported: `tools/`, `vite/`, `packages/docs` (stays VitePress; its file viewer reads with `rust/site-viewer`), the TS test suites themselves.
