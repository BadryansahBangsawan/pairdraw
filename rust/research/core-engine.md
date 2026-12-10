# Core engine (row 2.1): slicing measurement and slice-lane recipe

Measured by lane E on 2026-12-11 at `003ed1ce49`; recipe written by lane E1b after E1 landed. ADR-032.

## Slicing plan

### How it was measured

- `rust/target/lanes/lane-E-scratch/imports.ts` (scratch, not for commit) parses every
  `packages/core/src/**/*.ts` file with the TypeScript compiler and keeps runtime imports only
  (`import type`, all-`type` specifier lists and `export type` dropped; `#core/*` and relative paths
  resolved to files; dynamic `import()` counted). Lines are physical lines per file at `003ed1ce49`.
- 909 source files, 140,000 lines in `packages/core/src` (canvas 25,295 included).
- **No runtime import cycle** among core files (Tarjan SCC: 0 components larger than one file),
  the same finding as scene-graph. So any slice order that follows the import edges works.
- `createEditor` (`editor/create.ts`) reaches 525 files / 86,841 lines (7,133 + 13,000 of them in
  `canvas/`): it is the aggregator that imports every domain, so it is ported last as the assembled
  editor, not first. Every domain module takes the `EditorContext` (`editor/types.ts:..`) and does not
  import `create.ts`; layout reaches them through `ctx.runLayoutFor*`, not through imports.
- Headless TS editor for drivers: `createEditor({ graph })` runs under Node 26 with the tsx loader,
  the `?raw` loader and `--conditions=bun` (probe: group, undo, redo of two rectangles, 1.2 s); the
  renderer is null, so `groupFitOptions` is `{}` and no CanvasKit path is reached for E1.

### Out of the plan (dropped or later, by ADR/MAP): 30,999 lines

`canvas/` (renderer, row 3.2), `ai/` (ADR-002), `io/formats/{pptx,video,mermaid}` (ADR-006/007),
`editor/shaders` (shader editor, ADR-007), `io/formats/{raster,pdf}` (row 3.3), `canvaskit.ts`,
`tools/{video-host,ai-adapter}.ts`, `io/formats/offscreen-resolver.ts`.

### Slices (lines are the TS still to port, measured per file; Rust lines are estimates)

Lines include the plain-value helpers the 46 `core-*` crates already ported (those files stay in
the count because their graph-taking exports are still TS), so each figure is an upper bound.

| # | Slice (core folders) | TS lines | Files | Needs first | Driver ops it adds | Rust lines (estimate) |
|---|---|---:|---:|---|---|---:|
| E1 | Editor core: `editor/{types,state,selection*,structure*,capabilities,components/slots/index,read-only,bridges/{structure,undo},undo,graph-events,graph-reads,render-requests,preferences,views,tool-registry,history/{position,subtree,edit,capture,diff,sources},document-settings,color-space}`, `editor/text/name` | 6,050 (of which `create.ts` 618 and `index.ts` 141 move to the end) | 53 | S1-S7 | `editorCreate`, selection (`select`, `clearSelection`, `selectAll`, `selectInverse`), structure (reparent, group/frame wrap, ungroup, mask, reorder, child order, z-order, visibility, lock, rename, move to page), undo/redo, editor events, editor state readout | 7,000-9,000 |
| E2 | Layout on taffy: `layout/`, `layout.ts`-free parts, `editor/{layout-mode,node-preview,nudge,nodes,variable-bindings}` | 5,313 | 26 | E1 | `runLayoutFor*`, auto-layout wrap, `updateNode*` with layout, nudges, previews; the Yoga-vs-taffy list for the owner (ADR-012) | 6,000-8,000 |
| E3 | History snapshots, pages, clipboard, delete and duplicate: `editor/{history,clipboard*,pages*,page-viewports,fig-compression,viewport,bridges/{clipboard,frames}}`, `clipboard/` | 5,660 | 35 | E1, E2, E9 (paste of `.fig`/HTML) | delete, duplicate, copy/paste of Pairdraw snapshots, page create/switch/delete, document changes | 6,000-8,000 |
| E4 | Components, instances, variants, variations, statuses, play: `editor/{components,component-sync,variations,statuses,play,bridges/components}` | 4,175 | 31 | E1, E2 | create component, combine as variants, swap, detach, slots editing, variations, statuses | 5,000-6,500 |
| E5 | Shapes, vector, geometry, connectors, alignment, scale: `editor/{shapes*,connectors,line-ends,alignment*,scale,guides,stickies,image-edit,gradient-edit,eyedropper,vectorize,issues,document-colors,selection/colors}`, `vector/`, `geometry/`, `io/formats/{boolean-path,stroke-outline}` | 10,069 | 69 | E1, E2; boolean/flatten/outline also need path ops (PathKit, row 3.2 or a Rust path-ops crate) | shape tools, pen/pencil, align/distribute/flip, scale, connectors, boolean, flatten | 11,000-14,000 |
| E6 | Text engine and editing: `text/`, `editor/{text*,fonts}` | 9,288 | 58 | E1, E2; shaping needs FreeType (ADR-013) | text edit, ranges, styles, fonts, measurement | 11,000-14,000 |
| E7 | Variables, styles, tokens, design memory, icons, lint, library, prototype: `editor/{variables,styles,design-tokens,design-memory,icons,bridges/lint}`, `design-memory/`, `icons/`, `lint/`, `library/`, `prototype/` | 11,347 | 95 | E1, E2, E9 (token files) | variable/style/token actions, lint rules, library publish, prototype flows | 12,000-15,000 |
| E8 | Figma plugin API: `figma-api/` | 12,034 | 61 | E1, E2, E4, E5, E6 | `figma.*` proxy reads/writes as data ops | 13,000-16,000 |
| E9 | Document IO: `io/` (fig, pen, svg, html, design tokens, code, draw.io read), `kiwi/`, `design-jsx/` | 18,174 | 97 | E2, E5, E6 (svg text, fonts) | read/write per format into the Rust graph | 18,000-24,000 |
| E10 | Tool layer (MCP/CLI tools): `tools/`, `pairdraw-api/`, `node/`, `xpath.ts`, `layout.ts` | 17,393 | 143 | E8, E9 (29 + 20 import edges) | each tool as a driver op | 17,000-22,000 |
| E11 | `rpc/`, `profiler/`, `cache/`, `constants.ts`, `clipboard.ts`, the assembled `createEditor` | 2,540 (+759) | 21 | all | `createEditor` end to end | 3,000 |

Cross-slice runtime import edges (file level, from slice to slice) confirm the order: E4 has 30
edges into E1; E8 has 23 into E6, 10 into E1, 8 into E4; E10 has 29 into E8 and 20 into E9; E2 has
5 into E1 (and none into E3-E5 except 4 into E6 for text measurement).

### Parallel lanes

- E1 first and alone: it owns `rust/shared/core-editor` (the Rust `Editor`/`EditorContext`, state,
  selection, structure, undo actions) and the driver `rust/parity/core-engine/editor.ts`.
- After E1: E2, E5, E6 and E7 in parallel. Each gets its own module folder
  (`rust/shared/core-editor/src/<slice>/`) and its own driver file
  (`rust/parity/core-engine/<slice>.ts`) chaining E1's ops, as S3/S4 chain S1; only the E1 lane
  edits `core-editor/src/lib.rs` and `context.rs` (one `mod` line per new slice, like
  `scene/mod.rs`). E5's boolean, flatten and outline-stroke wait for path ops; E6's shaping waits
  for the FreeType text stack.
- E4 after E2 (component sync relayouts); E3 after E2 and the parts of E9 its paste reaches.
- E8 after E4, E5, E6; E9 after E2, E5, E6; E10 and E11 last.

### What each slice unblocks in HANDOFF's `--keep` / "not bridgeable" lists

| Slice | Unblocks |
|---|---|
| E1 | core `editor/structure/`, `editor/selection/`, `editor/state/`, `editor/bridges/` (structure, undo), `editor/read-only/`; `core-editor-rs`'s editor exports for selection/structure/undo; `core-alignment-rs` none yet |
| E2 | `liveYogaNodeCount`/`yogaNodeCreationCount` (`--keep`), `core-layout-rs`'s Yoga layout and auto-layout changes, `layout.ts`, `core-responsive-rs` `layoutFrameAtWidth`; `layout/arrange/` stays (ELK, QuickJS per ADR-019) |
| E3 | `editor/history/snapshot/`, `editor/clipboard/paste/`, `core-clipboard-rs` paste/import, `core-history-rs` document change capture and replay |
| E4 | `editor/components/` (and `variants/`, `authoring/`), `editor/components/slots/`, `editor/variations/` |
| E5 | `editor/shapes/`, `vector/vectorize/`, `core-vector-rs`/`core-geometry-rs`/`core-geometry-handles-rs` `SceneNode` helpers, `core-scale-rs` rescale, `core-connectors-rs` connector actions, `core-alignment-rs` arrange/flip actions |
| E6 | `editor/text/`, `text/requirements/`, `io/formats/svg/text/`, `sampleTextPath` (`--keep`, typed array: a driver op can carry it), `fontFallbackEntry` (`--keep`); `canDrawPlatformEmoji` stays (`OffscreenCanvas`) |
| E7 | `asInstanceEdit` (`--keep`, the id counter becomes the driver's id source), `icons/material-symbols/`, `core-lint-rs` `createLinter`, `core-library-rs` publishing, `core-design-memory-rs`, `core-prototype-rs` flows, `core-token-sync-rs` |
| E8 | `figma-api/accessors/`, `core-figma-api-rs`'s 88 graph-taking exports, `core-figma-text-rs`, `core-figma-variables-rs`, `core-figma-accessors-text-rs` accessors |
| E9 | `kiwi/fig/session/archive/`, `kiwi/fig/population/`, `kiwi/fig/parse/`, `io/formats/fig/`, `io/formats/pen/`, `io/formats/design-tokens/plan/`, `io/`, `core-svg-rs`/`core-html-rs`/`core-code-rs`/`core-drawio-rs` readers, `core-fig-export-rs` |
| E10 | `tools/describe/`, `tools/modify/`, `tools/create/`, `xpath.ts`, `node/`, `lengthShorthandInput`/`nodeTraversalInput`/`nodeIdsField` (Valibot schemas move with the tool layer), `getStockPhotoProviders`, `pairdraw-api/`, `core-tools-read-rs` `findEmptySpace` |
| E11 | `CaptureStack` (`--keep`, `performance.now()`), `profiler/` |


## Recipe for slice lanes (E2, E5, E6, E7)

TS (own driver, chains E1 like S3/S4 chain S1):
1. `rust/parity/core-engine/<slice>.ts`:
   ```ts
   import { encode } from '../scene-graph/core/codec.ts' // plus the arg readers from '../scene-graph/core.ts'
   import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'
   const sliceOps: SliceOps = (name, op, run) => {
     switch (name) {
       case '<op>': { const e = editorOf(run.graph).editor; /* parse args, call e.<method>() */ return encode(undefined) }
       default: return undefined
     }
   }
   export function runEditor<Slice>Script(script: string): string { return runEditorScriptWith(script, sliceOps) }
   ```
   `editorCreate`, every E1 op, `editorView`/`editorState`/`editorEvents`/`editorEventLog` and the
   S1/S3/S4/S6 ops stay available; slice ops are tried after E1's and before S4/S6/S3.
2. `rust/parity/core-engine/<slice>/build-inputs.ts` writing `<slice>/inputs.jsonl`
   (`{"fn":"runEditor<Slice>Script","args":[script]}`), copied from `e1b/build-inputs.ts`.

Rust:
1. `rust/shared/core-editor/src/<slice>/mod.rs` (more files beside it as needed): `impl Editor`
   methods and `pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>>`
   that parses args with `sg_script::read::*`, calls `e.guard("<editorMethod>")?` after parsing
   (the TS read-only guard runs after argument evaluation), and reaches the editor through
   `core_editor::driver::with_editor(script, |e| ...)`.
2. `rust/shared/core-editor/src/lib.rs`: one line `pub mod <slice>;` next to the other `mod`
   lines. State: add one field `pub <slice>: <slice>::State,` to `Editor` and one line
   `<slice>: Default::default(),` in `Editor::new`. Undo steps: one variant
   `<Slice>(<slice>::Act),` in `enum Act` and one arm `Act::<Slice>(a) => self.run_<slice>_act(g, a),`
   in `Editor::run_act`; keep the slice's own `Act` enum in its module so parallel lanes touch
   only these lines. There is no `context.rs`: `Editor` in `lib.rs` is the context.
3. E2 only: replace the `Unported("auto layout (slice E2)")` branch in `Editor::run_layout_for_parents`
   (`lib.rs`) with the layout run.
4. Driver crate: `sh rust/ra.sh bridge rust/parity/core-engine <slice>.ts --kind napi --end-state scaffold --name core-editor-<slice>-rs --out rust/core-editor-<slice>-rs`,
   set `root` in `rust-anything.json` to `../parity/core-engine`, add
   `core-editor`, `sg-script`, `pairdraw-scene-graph` to its `[dependencies]`, and write `port.rs`:
   ```rust
   fn ops(script: &mut sg_script::Script, g: &mut scene_graph::scene::Graph, name: &str, op: sg_script::Op<'_>) -> Option<Result<String, String>> {
       core_editor::driver::editor_ops(script, g, name, op, Some(core_editor::<slice>::ops))
   }
   pub fn run_editor_<slice>_script(script: String) -> Result<String, String> {
       sg_script::run_graph_script_with(&script, ops)
   }
   ```
   `driver::tests::chains_a_slice_after_e1` shows the chaining working.
5. Record/diff/gate with `TSX_TSCONFIG_PATH="$PWD/tsconfig.json"` and
   `--node-arg="--import=$(sh rust/parity/node-tools.sh)" --node-arg="--import=$PWD/rust/parity/raw/load.mjs" --node-arg=--conditions=bun`;
   pack `cases.jsonl` over 50 MB. A slice's change to `rust/shared/core-editor` must re-diff
   `core-editor-e1-rs` and `core-editor-e1b-rs`.
6. Render requests: call `self.request_render()` / `request_repaint()` exactly where the TS calls
   them; graph events are counted by the driver automatically.

