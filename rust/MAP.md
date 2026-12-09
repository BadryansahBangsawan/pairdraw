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
| `DECISIONS.md` | The owner's decisions (ADR-001 to ADR-020) |
| `plan.md` | `rust-anything analyze --whole-app` output: every unit, its risks, waves |
| `research/*.md` | Evidence behind each decision, with sources |
| `GLOSSARY.md` | Pairdraw terms and their Rust names |
| `RULES.md` | Behaviour rules every port follows (`rust-anything rules`) |
| `HANDOFF.md` | Where the last session stopped and what comes next |
| `app-cases/` | Recorded TS CLI behaviour (trycmd cases, fixtures snapshot) |
| `parity/` | Fixtures, the TS CLI wrapper, recording inputs, interaction flows, render references |
| `../docs/specs/rust-rewrite.md` | The short spec the owner approved |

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
| 012 | taffy with Yoga defaults set explicitly; remaining layout differences approved per unit |
| 013 | skia-safe at git `c3c2677c` with FreeType alongside native |
| 014 | File compatibility = identical content |
| 015 | No migration of recovery, drafts or settings |
| 016 | Native app built in stages; napi scaffold bridges |
| 017 | Slint 1.19, royalty-free with AboutSlint; FemtoVG-wgpu chrome, Skia canvas in a wgpu texture |
| 018 | Browser = wry child webview; Linux on XWayland |
| 019 | One internal sandboxed QuickJS for render, Tailwind and ELK |
| 020 | Render tolerance set by the owner after calibration |

## Work, by milestone

A session claims one row (`claimed by <session> <date>`), ports its units in `plan.md` wave order,
and marks it `done` with the gate and replay results. Units inside a row are the `plan.md` units of
those folders; a tangled piece in `plan.md` is ported as one unit.

### Milestone 1: leaf libraries (checkpoint 1)

| Row | Source | Units | Lines | State |
|---|---|---:|---:|---|
| 1.1 Kiwi codec | `packages/kiwi` | 2 | 2,320 | in progress: `schema-runtime-rs` parser, encoder, lookups gated (1209/1209); decoder open; `fig-rs` waits on the owner (gate `runtime`) |
| 1.2 `.fig` | `packages/fig` | 31 | 15,585 | in progress: classification, source metadata, thumbnail, path, component, fonts, vector, style, text gated; font node changes wait on the owner (`literals`); paint, annotations, variable, plugin data, archive, generated, derived text gated; images waits on a size decision; zip not bridgeable; document fragment and variables, override source index and bindings, export slots/context/claims, record-patch slot content and pages, clipboard import gated; the rest takes SceneGraph/SceneNode |
| 1.3 `.pen` | `packages/pen` | 25 | 4,185 | in progress: 10 units' pure helpers gated (incl. annotations); `assets-rs` waits on the owner; SceneGraph exports stay TS |
| 1.4 draw.io reader | `packages/drawio` (reader only) | 8 | 498 | in progress: `style`, `embedded` gated (and `write`, outside this row); `inflate` waits on the owner (size); `read` open |
| 1.5 emit | `packages/emit` | 4 | 373 | in progress: ESTree builders and Vue helpers gated; `emit-jsx-rs` passes but its 161 MB recording waits on the owner; printers stay TS (esrap) |
| 1.6 scene graph | `packages/scene-graph` | 79 | 23,723 | in progress: 10 leaf units gated (order keys, font style, variant names, export format/scale, asset keys, ancestor turn, shared style kinds, arrow caps, vector network); `ids` blocked; gradient, effects, clipping gated; parse-path waits on a size decision; color/ (culori) open; css, layout, connectors, variables, comments, icons, shaders, instance overrides, transfer, shape-with-text, behaviours, stickies, FigJam, plugin data gated; mutation impact, images, coordinates, node defaults, snap, resize, geometry gated; text held; components blocked like ids; the rest needs the SceneGraph itself |
| 1.7 DOM/CSS | `packages/dom-css` (minus Storybook export) | 18 | 12,737 | in progress: runtime CSS, behaviour states, behaviours, tokens gated; React export waits on the owner (`literals`); css-tree parsing stays TS |
| 1.8 design JSX | `packages/design-jsx` (render on QuickJS, ADR-019) | 39 | 7,905 | in progress: definitions, effects, paints, tree, variables, overrides helpers gated; color/CSS/SceneNode parts wait on scene-graph |

### Milestone 2: engine, CLI and MCP (checkpoint 2)

| Row | Source | Units | Lines | State |
|---|---|---:|---:|---|
| 2.1 Core engine | `packages/core` minus `canvas/` (editor, layout on taffy, text, vector, io, tools, figma-api, design memory, lint) | ~120 | ~85,000 | open |
| 2.2 CLI | `packages/cli` minus `agent`, `models`, `eval` | 20 | 7,320 | open |
| 2.3 MCP spec | consolidated surface, approved by the owner (ADR-005) | — | — | open |
| 2.4 MCP server | `packages/mcp` minus agents, as a Rust stdio bridge + in-app server | 17 | 5,415 | open |

### Milestone 3: renderer (checkpoint 3)

| Row | Source | Units | Lines | State |
|---|---|---:|---:|---|
| 3.1 Calibration | m149 vs m158 drift per fixture class; owner sets tolerances (ADR-020) | — | — | open |
| 3.2 Renderer | `packages/core/src/canvas` minus `renderer/tiles`, `issues` | ~25 | ~24,000 | open |
| 3.3 Raster, SVG and PDF export | `packages/core/src/io/formats/{raster,svg,pdf}` | — | 5,709 | open |

### Milestone 4: native UI (checkpoint 4)

| Row | Source | State |
|---|---|---|
| 4.1 Slint canvas spike | Skia canvas in a wgpu texture on Metal, D3D12, Vulkan (ADR-017) | open |
| 4.2 App shell | windows, tabs, home, menus from `src/app/shell/menu/schema.ts`, shortcuts, themes, i18n | open |
| 4.3 Editor UI | canvas interaction, toolbar, layers, properties, components, variables, prototype, comments | open |
| 4.4 Desktop services | files and atomic save, autosave, recovery as files, fonts, keychain, MCP installer, browser (wry) | open |
| 4.5 Image AI, stock, vectorize | HTTP clients and UI | open |

The UI is rewritten, not ported unit by unit (`src/`, `packages/vue`: 602 units, mostly `keep` in
`plan.md`). It is proven by `parity/flows.md` and render parity, not by `diff`.

### After the milestones

`rust-anything app lift`, `obligations --check` empty, then the owner decides the cutover.

## Open questions

| Question | Who decides | When |
|---|---|---|
| MCP surface details: old names as aliases, chained-tool failure (roll back or partial), `export_image` vs `export`, how `pairdraw-mcp` reaches PATH, settings over MCP, read/write marking | owner | row 2.3 |
| `.fig`: how to store `meta.json`; unknown enum values | owner | row 1.2 |
| Layout differences list | owner | row 2.1 (layout unit) |
| Render tolerance per fixture class | owner | row 3.1 |
| The 6 CLI cases the TS original itself does not repeat (`.fig` clock and ids, SVG font runs; `HANDOFF.md`) and the 39 recorded cases of dropped or later features | owner | before row 2.2 |

## Out of scope

- Dropped by ADR-002, 003, 004, 006: in-app AI chat and providers, `packages/harness`, Cloud
  (`packages/cloud` and app cloud code), web/PWA, embed, WebMCP, `packages/web-capture`,
  `extensions/*`, P2P rooms and voice, plugins, PPTX and draw.io export, tiled renderer, mobile HUD,
  Goodies and demo, S3 sync, Storybook stories.
- Later by ADR-007: `packages/mermaid`, Storybook export, video export, Slides, shader editor,
  script layers, statuses and variations UI (their data still loads, saves and renders).
- Never ported: `tools/`, `vite/`, `packages/docs` (stays VitePress), the TS test suites themselves.
