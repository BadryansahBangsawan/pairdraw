# Rust migration plan: rust-rewrite (TypeScript/JavaScript)

50 packages, 4083 source files (401848 lines), 3334 test files, 701 UI files, grouped into 1213 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 447 | 345 | 8 | 413 |

> 3 files had parse errors: units that hold one have partial results, and are marked caution unless they were already blocked or kept.

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `packages/scene-graph/src/group-bounds.ts` | 142 | 85 | 89 | 1 | wasm-bindgen | String offsets and slicing (3); Insertion-ordered maps and object keys (3); State outside the arguments (globals, environment) (2) |
| 2 | `tools/checks/type-shapes/src/files.ts` | 26 | 84 | 100 | 1 | napi-rs | Insertion-ordered maps and object keys (2); Async and promises (1) |
| 3 | `packages/scene-graph/src/snap.ts` | 286 | 83 | 100 | 3 | wasm-bindgen | - |
| 4 | `packages/scene-graph/src/clipping.ts` | 72 | 82 | 100 | 1 | wasm-bindgen | - |
| 5 | `packages/core/src/editor/alignment/` | 191 | 82 | 87 | 1 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (6); Async and promises (2) |
| 6 | `tools/checks/test-homes/src/homes.ts` | 66 | 81 | 97 | 1 | napi-rs | Insertion-ordered maps and object keys (5); Async and promises (4) |
| 7 | `tools/generate/emoji-metrics/src/cmap.ts` | 94 | 80 | 95 | 0 | napi-rs | Insertion-ordered maps and object keys (2); Number semantics (3); Exceptions (1) |
| 8 | `tools/checks/docs/src/guides.ts` | 48 | 80 | 93 | 1 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (6) |
| 9 | `packages/core/src/canvas/overlays/ai/` | 140 | 79 | 100 | 1 | napi-rs | Callback-shaped APIs (1); Clock and random numbers (1) |
| 10 | `packages/scene-graph/src/gradient.ts` | 202 | 79 | 100 | 4 | wasm-bindgen | Insertion-ordered maps and object keys (1) |

### `packages/scene-graph/src/group-bounds.ts`

142 lines in 1 file, wave 3, priority 85, readiness 89, bridge **wasm-bindgen**.

- Imports `packages/scene-graph/src/coordinate.ts`, `packages/scene-graph/src/graph.ts`, `packages/scene-graph/src/node-defaults.ts`, `packages/scene-graph/src/primitives/`, `packages/scene-graph/src/types.ts`: port them first, or port them together.
- 1 test file imports it directly.
- Portable code: wasm-bindgen keeps it running in browsers and Node. It needs the wasm32-unknown-unknown target and wasm-bindgen; `bridge --kind napi` runs with what Node already has.
- String offsets and slicing x3: `packages/scene-graph/src/group-bounds.ts:75`, `packages/scene-graph/src/group-bounds.ts:138`
- Insertion-ordered maps and object keys x3: `packages/scene-graph/src/group-bounds.ts:49`, `packages/scene-graph/src/group-bounds.ts:166`
- State outside the arguments (globals, environment) x2: `packages/scene-graph/src/group-bounds.ts:152`, `packages/scene-graph/src/group-bounds.ts:168`
- Callback-shaped APIs x1: `packages/scene-graph/src/group-bounds.ts:24`

### `tools/checks/type-shapes/src/files.ts`

26 lines in 1 file, wave 0, priority 84, readiness 100, bridge **napi-rs**.

- Leaf: imports no other unit.
- 1 test file imports it directly.
- Insertion-ordered maps and object keys x2: `tools/checks/type-shapes/src/files.ts:11`, `tools/checks/type-shapes/src/files.ts:28`
- Async and promises x1: `tools/checks/type-shapes/src/files.ts:18`

### `packages/scene-graph/src/snap.ts`

286 lines in 1 file, wave 3, priority 83, readiness 100, bridge **wasm-bindgen**.

- Imports `packages/scene-graph/src/coordinate.ts`, `packages/scene-graph/src/primitives/`, `packages/scene-graph/src/types.ts`: port them first, or port them together.
- 3 test files import it directly.
- Portable code: wasm-bindgen keeps it running in browsers and Node. It needs the wasm32-unknown-unknown target and wasm-bindgen; `bridge --kind napi` runs with what Node already has.

### `packages/scene-graph/src/clipping.ts`

72 lines in 1 file, wave 3, priority 82, readiness 100, bridge **wasm-bindgen**.

- Imports `packages/scene-graph/src/geometry.ts`, `packages/scene-graph/src/primitives/`: port them first, or port them together.
- 1 test file imports it directly.
- Portable code: wasm-bindgen keeps it running in browsers and Node. It needs the wasm32-unknown-unknown target and wasm-bindgen; `bridge --kind napi` runs with what Node already has.

### `packages/core/src/editor/alignment/`

191 lines in 3 files, wave 2, priority 82, readiness 87, bridge **napi-rs**.

- Import cycle with packages/core/src/canvas/text/emoji/, packages/core/src/canvas/shadows/, packages/core/src/canvas/renderer/chunks/, packages/core/src/canvas/renderer/tiles/, packages/core/src/canvas/node-edit/, packages/core/src/canvas/text/preparation/, packages/core/src/editor/state/, packages/core/src/editor/selection/, packages/core/src/editor/pages/, packages/core/src/editor/connectors/, packages/core/src/editor/components/behaviours/, packages/core/src/editor/shaders/, packages/core/src/lint/rules/, packages/core/src/tools/variables/, packages/core/src/tools/styles/archetypes/, packages/core/src/tools/styles/, packages/core/src/tools/structure/, packages/core/src/tools/stock-photo/, packages/core/src/tools/describe/, packages/core/src/tools/registry/, packages/core/src/tools/css/, packages/core/src/editor/scale/, packages/core/src/tools/modify/, packages/core/src/tools/image-ai/, packages/core/src/tools/script/, packages/core/src/io/formats/code/, packages/core/src/tools/create/, packages/core/src/tools/analyze/responsive/, packages/core/src/tools/analyze/eval/, packages/core/src/tools/vector/, packages/core/src/tools/codegen/, packages/core/src/tools/analyze/overlaps/, packages/core/src/tools/analyze/, packages/core/src/io/formats/design-tokens/sync/, packages/core/src/io/formats/design-tokens/plan/, packages/core/src/io/formats/design-tokens/css/, packages/core/src/io/formats/design-tokens/, packages/core/src/rpc/, packages/core/src/editor/history/snapshot/, packages/core/src/design-jsx/preview/, packages/core/src/design-jsx/, packages/core/src/tools/analyze/diff/, packages/core/src/tools/read/, packages/core/src/editor/variations/, packages/core/src/pairdraw-api/, packages/core/src/library/builtin/, packages/core/src/library/, packages/core/src/io/formats/video/, packages/core/src/tools/, packages/core/src/design-memory/, packages/core/src/lint/, packages/core/src/prototype/smart-animate/, packages/core/src/vector/vectorize/svg/, packages/core/src/io/formats/svg/text/, packages/core/src/io/formats/pptx/, packages/core/src/io/formats/pen/, packages/core/src/io/formats/pdf/, packages/core/src/io/formats/mermaid/, packages/core/src/io/formats/html/, packages/core/src/kiwi/fig/node-change/font/, packages/core/src/kiwi/fig/node-change/, packages/core/src/kiwi/fig/population/, packages/core/src/kiwi/fig/session/, packages/core/src/kiwi/fig/session/archive/, packages/core/src/kiwi/fig/parse/, packages/core/src/io/formats/fig/export/patch/, packages/core/src/io/formats/fig/export/, packages/core/src/io/formats/fig/, packages/core/src/io/formats/drawio/, packages/core/src/io/, packages/core/src/editor/play/, packages/core/src/prototype/, packages/core/src/figma-api/variables/, packages/core/src/figma-api/text/, packages/core/src/figma-api/fonts/, packages/core/src/figma-api/accessors/text/, packages/core/src/layout.ts, packages/core/src/layout/, packages/core/src/editor/text/, packages/core/src/figma-api/accessors/, packages/core/src/editor/structure/group/, packages/core/src/figma-api/, packages/core/src/canvaskit.ts, packages/core/src/io/formats/raster/, packages/core/src/io/formats/, packages/core/src/io/formats/svg/, packages/core/src/icons/svg/, packages/core/src/icons/sf-symbols/, packages/core/src/text/web-font/, packages/core/src/text/resolver/, packages/core/src/text/requirements/, packages/core/src/text/, packages/core/src/text/font/, packages/core/src/icons/material-symbols/, packages/core/src/icons/, packages/core/src/vector/vectorize/, packages/core/src/text/path/, packages/core/src/geometry/handles/, packages/core/src/geometry/, packages/core/src/vector/, packages/core/src/editor/shapes/, packages/core/src/editor/components/, packages/core/src/editor/components/variants/, packages/core/src/editor/components/authoring/, packages/core/src/editor/structure/, packages/core/src/editor/bridges/, packages/core/src/editor/views/, packages/core/src/editor/read-only/, packages/core/src/editor/history/, packages/core/src/editor/components/slots/, packages/core/src/editor/clipboard/paste/, packages/core/src/editor/clipboard/, packages/core/src/clipboard/, packages/core/src/clipboard.ts, packages/core/src/editor/, packages/core/src/canvas/strokes/, packages/core/src/canvas/shaders/, packages/core/src/canvas/renderer/retained-backing/, packages/core/src/canvas/overlays/ai/, packages/core/src/canvas/noise/, packages/core/src/canvas/renderer/, packages/core/src/constants.ts, packages/core/src/canvas/text/paragraph/, packages/core/src/canvas/text/layout/, packages/core/src/canvas/text/, packages/core/src/canvas/labels/, packages/core/src/canvas/overlays/, packages/core/src/canvas/issues/, packages/core/src/canvas/images/, packages/core/src/canvas/guides/, packages/core/src/canvas/gradients/, packages/core/src/canvas/: port them together.
- Imports `packages/core/src/editor/`, `packages/core/src/editor/history/`, `packages/core/src/layout/arrange/`: port them first, or port them together.
- 1 test file imports it directly.
- String offsets and slicing x2: `packages/core/src/editor/alignment/tidy.ts:59`, `packages/core/src/editor/alignment/tidy.ts:69`
- Insertion-ordered maps and object keys x6: `packages/core/src/editor/alignment/flip-rotate.ts:7`, `packages/core/src/editor/alignment/flip-rotate.ts:16`, `packages/core/src/editor/alignment/flip-rotate.ts:38`
- Async and promises x2: `packages/core/src/editor/alignment/arrange.ts:18`, `packages/core/src/editor/alignment/arrange.ts:24`
- Exceptions x2: `packages/core/src/editor/alignment/arrange.ts:23`, `packages/core/src/editor/alignment/arrange.ts:27`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. @pairdraw/chrome-extension (`extensions/chrome`, portable, 4 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `extensions/chrome/src/i18n.ts` | caution | 23 | 100 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 0 | `extensions/chrome/src/notice.ts` | caution | 27 | 100 | wasm-bindgen | Callback-shaped APIs (1) |
| 0 | `extensions/chrome/src/picker.ts` | caution | 118 | 100 | wasm-bindgen | Callback-shaped APIs (2); Number semantics (2) |
| 0 | `extensions/chrome/src/schema.ts` | ready | 17 | 100 | wasm-bindgen | - |
| 0 | `extensions/chrome/build.ts` | ready | 41 | 97 | napi-rs | Async and promises (5); Exceptions (2) |
| 1 | `extensions/chrome/src/messages.ts` | ready | 5 | 99 | wasm-bindgen | - |
| 7 | `extensions/chrome/src/payload.ts` | ready | 24 | 99 | wasm-bindgen | Async and promises (3); Callback-shaped APIs (1) |
| 7 | `extensions/chrome/src/worker.ts` | ready | 26 | 92 | wasm-bindgen | Async and promises (3); URL and encoding APIs (1) |
| 7 | `extensions/chrome/src/popup.ts` | ready | 94 | 91 | wasm-bindgen | Async and promises (16); Exceptions (7) |
| 8 | `extensions/chrome/src/content.ts` | ready | 81 | 84 | wasm-bindgen | String offsets and slicing (1); Async and promises (4) |

### 2. pairdraw (`extensions/vscode`, node, 10 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `extensions/vscode/src/host.ts` | keep | 15 | 98 | keep | Callback-shaped APIs (10) |
| 0 | `extensions/vscode/build.ts` | ready | 38 | 95 | napi-rs | Async and promises (8); Exceptions (3) |
| 0 | `extensions/vscode/src/embed/` | caution | 224 | 80 | napi-rs | Async and promises (11); Callback-shaped APIs (11) |
| 1 | `extensions/vscode/src/vscode-host.ts` | keep | 19 | 100 | keep | - |
| 1 | `extensions/vscode/src/webview/` | ready | 216 | 81 | napi-rs | Async and promises (7); Callback-shaped APIs (6) |
| 2 | `extensions/vscode/src/fig/` | keep | 296 | 71 | keep | String offsets and slicing (2); Async and promises (17) |
| 3 | `extensions/vscode/src/commands/` | keep | 46 | 93 | keep | String offsets and slicing (3); Async and promises (4) |
| 4 | `extensions/vscode/src/sidebar/` | keep | 60 | 100 | keep | Insertion-ordered maps and object keys (1) |
| 5 | `extensions/vscode/src/extension.ts` | keep | 74 | 93 | keep | Async and promises (9); Callback-shaped APIs (1) |

### 3. @pairdraw/drawio (`packages/drawio`, portable, 4 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/drawio/src/model.ts` | ready | 49 | 97 | wasm-bindgen | - |
| 0 | `packages/drawio/src/xml.ts` | caution | 32 | 95 | wasm-bindgen | Exceptions (2) |
| 0 | `packages/drawio/src/inflate.ts` | ready | 46 | 89 | wasm-bindgen | Regex features the `regex` crate lacks (1); Exceptions (3) |
| 1 | `packages/drawio/src/style.ts` | ready | 25 | 88 | wasm-bindgen | String offsets and slicing (3); Insertion-ordered maps and object keys (1) |
| 1 | `packages/drawio/src/embedded.ts` | ready | 77 | 84 | wasm-bindgen | String offsets and slicing (1); URL and encoding APIs (2) |
| 2 | `packages/drawio/src/write.ts` | ready | 91 | 91 | wasm-bindgen | Insertion-ordered maps and object keys (3); Exceptions (2) |
| 2 | `packages/drawio/src/read.ts` | ready | 155 | 86 | wasm-bindgen | Insertion-ordered maps and object keys (2); Dynamic typing (1) |
| 3 | `packages/drawio/src/index.ts` | ready | 23 | 100 | wasm-bindgen | - |

### 4. @pairdraw/emit (`packages/emit`, portable, 4 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/emit/src/estree.ts` | ready | 154 | 72 | wasm-bindgen | Regex features the `regex` crate lacks (2); Insertion-ordered maps and object keys (2) |
| 1 | `packages/emit/src/vue.ts` | ready | 115 | 91 | wasm-bindgen | Regex features the `regex` crate lacks (1); Exceptions (1) |
| 1 | `packages/emit/src/jsx.ts` | ready | 100 | 86 | wasm-bindgen | String offsets and slicing (3); Insertion-ordered maps and object keys (1) |
| 2 | `packages/emit/src/index.ts` | ready | 4 | 100 | wasm-bindgen | - |

### 5. @pairdraw/kiwi (`packages/kiwi`, portable, 320 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/kiwi/src/schema-runtime/` | caution | 1094 | 25 | wasm-bindgen | String offsets and slicing (6); Regex features the `regex` crate lacks (3) |
| 1 | `packages/kiwi/src/fig/` | caution | 1226 | 18 | wasm-bindgen | String offsets and slicing (5); Regex features the `regex` crate lacks (2) |

### 6. @pairdraw/mermaid (`packages/mermaid`, portable, 3 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/mermaid/src/upstream/` | caution | 1095 | 14 | wasm-bindgen | Regex features the `regex` crate lacks (71); String offsets and slicing (24) |
| 1 | `packages/mermaid/src/source.ts` | ready | 37 | 93 | wasm-bindgen | String offsets and slicing (2); Exceptions (1) |
| 2 | `packages/mermaid/src/detect.ts` | ready | 6 | 98 | wasm-bindgen | Regex features the `regex` crate lacks (1) |
| 2 | `packages/mermaid/src/label.ts` | ready | 26 | 86 | wasm-bindgen | String offsets and slicing (1); Dynamic typing (2) |
| 2 | `packages/mermaid/src/flowchart/` | caution | 494 | 61 | wasm-bindgen | String offsets and slicing (5); Regex features the `regex` crate lacks (3) |
| 3 | `packages/mermaid/src/index.ts` | ready | 13 | 100 | wasm-bindgen | - |

### 7. @pairdraw/scene-graph (`packages/scene-graph`, portable, 999 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/scene-graph/src/export-format.ts` | ready | 21 | 100 | wasm-bindgen | Number semantics (1) |
| 0 | `packages/scene-graph/src/export-scale.ts` | ready | 8 | 100 | wasm-bindgen | - |
| 0 | `packages/scene-graph/src/fig-compression.ts` | ready | 3 | 100 | wasm-bindgen | - |
| 0 | `packages/scene-graph/src/naming.ts` | caution | 7 | 100 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 0 | `packages/scene-graph/src/yield.ts` | caution | 16 | 100 | wasm-bindgen | Async and promises (2) |
| 0 | `packages/scene-graph/src/asset-keys.ts` | ready | 10 | 99 | wasm-bindgen | Number semantics (2) |
| 0 | `packages/scene-graph/src/primitives/` | ready | 48 | 94 | wasm-bindgen | - |
| 0 | `packages/scene-graph/src/font-style.ts` | ready | 117 | 93 | wasm-bindgen | Regex features the `regex` crate lacks (2); Regexes built at runtime (1) |
| 0 | `packages/scene-graph/src/variant-name.ts` | ready | 14 | 90 | wasm-bindgen | String offsets and slicing (3); Insertion-ordered maps and object keys (1) |
| 0 | `packages/scene-graph/src/random.ts` | ready | 24 | 87 | wasm-bindgen | String offsets and slicing (1); Clock and random numbers (3) |
| 0 | `packages/scene-graph/src/order-keys.ts` | ready | 114 | 84 | wasm-bindgen | String offsets and slicing (7); Insertion-ordered maps and object keys (2) |
| 0 | `packages/scene-graph/src/undo.ts` | caution | 265 | 80 | wasm-bindgen | String offsets and slicing (1); Callback-shaped APIs (15) |
| 1 | `packages/scene-graph/src/ids.ts` | ready | 19 | 97 | wasm-bindgen | State outside the arguments (globals, environment) (2); Exceptions (1) |
| 1 | `packages/scene-graph/src/script/` | ready | 44 | 95 | wasm-bindgen | Dynamic typing (1); Insertion-ordered maps and object keys (1) |
| 1 | `packages/scene-graph/src/matrix.ts` | ready | 92 | 87 | wasm-bindgen | String offsets and slicing (2); Number semantics (2) |
| 2 | `packages/scene-graph/src/agent-notes/` | ready | 52 | 100 | wasm-bindgen | String offsets and slicing (1) |
| 2 | `packages/scene-graph/src/ancestor-turn.ts` | ready | 130 | 100 | wasm-bindgen | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 2 | `packages/scene-graph/src/grid-values.ts` | caution | 35 | 100 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 2 | `packages/scene-graph/src/guides.ts` | caution | 38 | 100 | wasm-bindgen | Dynamic typing (1); Insertion-ordered maps and object keys (1) |
| 2 | `packages/scene-graph/src/bindings.ts` | caution | 18 | 99 | wasm-bindgen | Insertion-ordered maps and object keys (1); Number semantics (1) |
| 2 | `packages/scene-graph/src/events.ts` | caution | 18 | 99 | wasm-bindgen | Callback-shaped APIs (2) |
| 2 | `packages/scene-graph/src/source-metadata.ts` | caution | 18 | 97 | wasm-bindgen | Insertion-ordered maps and object keys (2); Callback-shaped APIs (1) |
| 2 | `packages/scene-graph/src/arrow-caps.ts` | ready | 283 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (1); Number semantics (9) |
| 2 | `packages/scene-graph/src/canvas-layout.ts` | caution | 57 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (1); Class inheritance (1) |
| 2 | `packages/scene-graph/src/fields/` | ready | 169 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 2 | `packages/scene-graph/src/polygon.ts` | caution | 178 | 96 | wasm-bindgen | Callback-shaped APIs (1); Number semantics (16) |
| 2 | `packages/scene-graph/src/statuses/` | caution | 186 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (4) |
| 2 | `packages/scene-graph/src/strokes.ts` | caution | 87 | 96 | wasm-bindgen | Reflection and prototypes (4); Dynamic typing (1) |
| 2 | `packages/scene-graph/src/index.ts` | ready | 4 | 95 | wasm-bindgen | - |
| 2 | `packages/scene-graph/src/parse-path.ts` | ready | 198 | 94 | wasm-bindgen | Insertion-ordered maps and object keys (2); Dynamic typing (1) |
| 2 | `packages/scene-graph/src/constants.ts` | ready | 81 | 93 | wasm-bindgen | - |
| 2 | `packages/scene-graph/src/hit-test.ts` | caution | 379 | 92 | wasm-bindgen | Insertion-ordered maps and object keys (11) |
| 2 | `packages/scene-graph/src/token-sources/` | caution | 114 | 92 | wasm-bindgen | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (12) |
| 2 | `packages/scene-graph/src/preview.ts` | caution | 82 | 91 | wasm-bindgen | Insertion-ordered maps and object keys (6); Callback-shaped APIs (2) |
| 2 | `packages/scene-graph/src/shared-styles.ts` | ready | 109 | 91 | wasm-bindgen | Intl and locale-aware strings (1); Dynamic typing (4) |
| 2 | `packages/scene-graph/src/browser-node/` | ready | 64 | 90 | wasm-bindgen | Date parsing (2); Regex features the `regex` crate lacks (1) |
| 2 | `packages/scene-graph/src/design-memory/` | caution | 171 | 90 | wasm-bindgen | String offsets and slicing (1) |
| 2 | `packages/scene-graph/src/scaling/` | caution | 265 | 89 | wasm-bindgen | Dynamic typing (7); Insertion-ordered maps and object keys (2) |
| 2 | `packages/scene-graph/src/buffered-events.ts` | caution | 53 | 88 | wasm-bindgen | Callback-shaped APIs (3); Class inheritance (1) |
| 2 | `packages/scene-graph/src/resize.ts` | ready | 424 | 88 | wasm-bindgen | Insertion-ordered maps and object keys (4); Callback-shaped APIs (2) |
| 2 | `packages/scene-graph/src/coordinate.ts` | ready | 229 | 86 | wasm-bindgen | Insertion-ordered maps and object keys (1); Number semantics (3) |
| 2 | `packages/scene-graph/src/empty-values.ts` | caution | 83 | 86 | wasm-bindgen | Reflection and prototypes (7); Insertion-ordered maps and object keys (2) |
| 2 | `packages/scene-graph/src/figjam/` | ready | 319 | 86 | wasm-bindgen | String offsets and slicing (1); Insertion-ordered maps and object keys (3) |
| 2 | `packages/scene-graph/src/hit-test/` | caution | 290 | 86 | wasm-bindgen | Insertion-ordered maps and object keys (6); Callback-shaped APIs (1) |
| 2 | `packages/scene-graph/src/effects.ts` | ready | 81 | 84 | wasm-bindgen | String offsets and slicing (1); Reflection and prototypes (3) |
| 2 | `packages/scene-graph/src/components/` | ready | 356 | 83 | wasm-bindgen | Intl and locale-aware strings (1); Insertion-ordered maps and object keys (4) |
| 2 | `packages/scene-graph/src/vector-network.ts` | ready | 416 | 81 | wasm-bindgen | Insertion-ordered maps and object keys (4); Number semantics (1) |
| 2 | `packages/scene-graph/src/generated/` | ready | 352 | 79 | wasm-bindgen | Callback-shaped APIs (3); Insertion-ordered maps and object keys (2) |
| 2 | `packages/scene-graph/src/layout/` | ready | 395 | 79 | wasm-bindgen | Insertion-ordered maps and object keys (9); Generators (2) |
| 2 | `packages/scene-graph/src/comments/` | ready | 314 | 77 | wasm-bindgen | Intl and locale-aware strings (3); Insertion-ordered maps and object keys (5) |
| 2 | `packages/scene-graph/src/copy.ts` | ready | 296 | 77 | wasm-bindgen | String offsets and slicing (2); Dynamic typing (1) |
| 2 | `packages/scene-graph/src/node-defaults.ts` | ready | 268 | 72 | wasm-bindgen | String offsets and slicing (4); Insertion-ordered maps and object keys (4) |
| 2 | `packages/scene-graph/src/slots/` | caution | 562 | 71 | wasm-bindgen | Insertion-ordered maps and object keys (9); Class inheritance (1) |
| 2 | `packages/scene-graph/src/variations/` | caution | 481 | 71 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (10) |
| 2 | `packages/scene-graph/src/icons/` | ready | 142 | 70 | wasm-bindgen | String offsets and slicing (4); Intl and locale-aware strings (1) |
| 2 | `packages/scene-graph/src/shape-with-text/` | ready | 658 | 70 | wasm-bindgen | String offsets and slicing (2); Callback-shaped APIs (3) |
| 2 | `packages/scene-graph/src/behaviours/` | ready | 627 | 69 | wasm-bindgen | String offsets and slicing (4); Insertion-ordered maps and object keys (14) |
| 2 | `packages/scene-graph/src/geometry.ts` | ready | 572 | 67 | wasm-bindgen | Callback-shaped APIs (6); Insertion-ordered maps and object keys (4) |
| 2 | `packages/scene-graph/src/color/` | ready | 629 | 65 | wasm-bindgen | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 2 | `packages/scene-graph/src/plugin-data/` | ready | 382 | 64 | wasm-bindgen | Intl and locale-aware strings (2); Regex features the `regex` crate lacks (1) |
| 2 | `packages/scene-graph/src/text/` | ready | 488 | 52 | wasm-bindgen | String offsets and slicing (10); Insertion-ordered maps and object keys (6) |
| 2 | `packages/scene-graph/src/types.ts` | caution | 1085 | 49 | wasm-bindgen | Regex features the `regex` crate lacks (1); Callback-shaped APIs (17) |
| 2 | `packages/scene-graph/src/graph.ts` | caution | 894 | 43 | wasm-bindgen | Insertion-ordered maps and object keys (21); Callback-shaped APIs (18) |
| 2 | `packages/scene-graph/src/connectors/` | caution | 1402 | 40 | wasm-bindgen | String offsets and slicing (13); Insertion-ordered maps and object keys (7) |
| 2 | `packages/scene-graph/src/variables/formula/` | caution | 897 | 37 | wasm-bindgen | String offsets and slicing (5); Regex features the `regex` crate lacks (5) |
| 2 | `packages/scene-graph/src/shaders/` | caution | 511 | 32 | wasm-bindgen | String offsets and slicing (9); Regex features the `regex` crate lacks (8) |
| 2 | `packages/scene-graph/src/instances/` | caution | 2279 | 0 | wasm-bindgen | String offsets and slicing (5); Insertion-ordered maps and object keys (71) |
| 2 | `packages/scene-graph/src/variables/` | caution | 1983 | 0 | wasm-bindgen | String offsets and slicing (9); Regex features the `regex` crate lacks (5) |
| 3 | `packages/scene-graph/src/clipping.ts` | ready | 72 | 100 | wasm-bindgen | - |
| 3 | `packages/scene-graph/src/gradient.ts` | ready | 202 | 100 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 3 | `packages/scene-graph/src/snap.ts` | ready | 286 | 100 | wasm-bindgen | - |
| 3 | `packages/scene-graph/src/paints/` | ready | 57 | 99 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 3 | `packages/scene-graph/src/mutation-impact.ts` | ready | 75 | 92 | wasm-bindgen | Insertion-ordered maps and object keys (5); Callback-shaped APIs (4) |
| 3 | `packages/scene-graph/src/group-bounds.ts` | ready | 142 | 89 | wasm-bindgen | String offsets and slicing (3); Insertion-ordered maps and object keys (3) |
| 3 | `packages/scene-graph/src/checkpoint.ts` | caution | 271 | 86 | wasm-bindgen | Insertion-ordered maps and object keys (20); Dynamic typing (2) |
| 3 | `packages/scene-graph/src/variant-properties.ts` | caution | 111 | 85 | wasm-bindgen | String offsets and slicing (1); Insertion-ordered maps and object keys (11) |
| 3 | `packages/scene-graph/src/images.ts` | ready | 127 | 80 | wasm-bindgen | Insertion-ordered maps and object keys (1); Number semantics (9) |
| 3 | `packages/scene-graph/src/transfer/` | ready | 641 | 65 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (52) |
| 4 | `packages/scene-graph/src/css/` | ready | 733 | 55 | wasm-bindgen | String offsets and slicing (11); Regex features the `regex` crate lacks (3) |

### 8. @pairdraw/cloud (`packages/cloud`, node, 117 test files, uses @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/cloud/src/contract/admin/` | ready | 158 | 99 | napi-rs | - |
| 0 | `packages/cloud/src/server/worker/` | caution | 56 | 93 | napi-rs | Async and promises (8); Callback-shaped APIs (4) |
| 0 | `packages/cloud/src/email/templates/` | keep | 181 | 91 | keep | URL and encoding APIs (2) |
| 0 | `packages/cloud/src/server/objects/` | ready | 84 | 88 | napi-rs | Callback-shaped APIs (7) |
| 0 | `packages/cloud/src/contract/` | caution | 1644 | 0 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 1 | `packages/cloud/src/email/` | caution | 415 | 77 | napi-rs | Date parsing (3); Async and promises (3) |
| 2 | `packages/cloud/src/server/internal/` | ready | 86 | 95 | napi-rs | Async and promises (5) |
| 2 | `packages/cloud/src/admin/operations/` | caution | 67 | 94 | napi-rs | Async and promises (5) |
| 2 | `packages/cloud/src/server/api/` | caution | 146 | 93 | napi-rs | Async and promises (2); Exceptions (2) |
| 2 | `packages/cloud/src/server/sharing/grants/` | caution | 76 | 90 | napi-rs | Async and promises (12); Clock and random numbers (4) |
| 2 | `packages/cloud/src/admin/audit/` | caution | 126 | 89 | napi-rs | Async and promises (5); Insertion-ordered maps and object keys (2) |
| 2 | `packages/cloud/src/admin/email/` | caution | 133 | 86 | napi-rs | Async and promises (10); URL and encoding APIs (1) |
| 2 | `packages/cloud/src/admin/` | ready | 98 | 84 | napi-rs | Async and promises (2); Class inheritance (1) |
| 2 | `packages/cloud/src/server/ai/` | caution | 135 | 81 | napi-rs | Date parsing (1); Async and promises (14) |
| 2 | `packages/cloud/src/admin/api/` | ready | 220 | 78 | napi-rs | Async and promises (33); Callback-shaped APIs (1) |
| 2 | `packages/cloud/src/server/quota/` | caution | 215 | 78 | napi-rs | Async and promises (25); Class inheritance (1) |
| 2 | `packages/cloud/src/admin/users/` | caution | 339 | 76 | napi-rs | Async and promises (46); Insertion-ordered maps and object keys (1) |
| 2 | `packages/cloud/src/server/invitations/` | caution | 82 | 73 | napi-rs | Date parsing (1); Async and promises (9) |
| 2 | `packages/cloud/src/server/sharing/invitations/` | caution | 298 | 73 | napi-rs | Date parsing (1); Async and promises (31) |
| 2 | `packages/cloud/src/server/sharing/capabilities/` | caution | 305 | 71 | napi-rs | Date parsing (3); Async and promises (42) |
| 2 | `packages/cloud/src/server/collaboration/` | caution | 284 | 68 | napi-rs | Date parsing (1); Async and promises (22) |
| 2 | `packages/cloud/src/server/profiles/` | caution | 335 | 67 | napi-rs | Date parsing (1); Async and promises (43) |
| 2 | `packages/cloud/src/server/account/` | caution | 354 | 66 | napi-rs | Async and promises (57); Callback-shaped APIs (3) |
| 2 | `packages/cloud/src/server/pictures/` | ready | 248 | 62 | napi-rs | String offsets and slicing (1); Async and promises (30) |
| 2 | `packages/cloud/src/admin/enrollment/` | ready | 361 | 61 | napi-rs | Date parsing (1); Async and promises (37) |
| 2 | `packages/cloud/src/server/config/` | caution | 737 | 59 | napi-rs | URL and encoding APIs (6); Class inheritance (1) |
| 2 | `packages/cloud/src/server/` | ready | 748 | 56 | napi-rs | Async and promises (8); Callback-shaped APIs (7) |
| 2 | `packages/cloud/src/server/db/migrations/` | caution | 1147 | 55 | napi-rs | Async and promises (223); Insertion-ordered maps and object keys (1) |
| 2 | `packages/cloud/src/server/db/` | caution | 572 | 54 | napi-rs | Async and promises (15); Insertion-ordered maps and object keys (3) |
| 2 | `packages/cloud/src/server/policy/` | ready | 538 | 54 | napi-rs | Async and promises (29); Callback-shaped APIs (4) |
| 2 | `packages/cloud/src/server/rate-limit/` | ready | 317 | 53 | napi-rs | Date parsing (5); Async and promises (13) |
| 2 | `packages/cloud/src/server/email/` | caution | 411 | 48 | napi-rs | Date parsing (3); Async and promises (17) |
| 2 | `packages/cloud/src/server/cleanup/` | caution | 704 | 46 | napi-rs | Date parsing (7); Async and promises (60) |
| 2 | `packages/cloud/src/server/documents/versions/` | caution | 582 | 46 | napi-rs | Date parsing (3); String offsets and slicing (1) |
| 2 | `packages/cloud/src/server/collaboration/relay/` | caution | 797 | 41 | napi-rs | Async and promises (38); Callback-shaped APIs (10) |
| 2 | `packages/cloud/src/server/sharing/` | caution | 757 | 32 | napi-rs | Date parsing (3); String offsets and slicing (1) |
| 2 | `packages/cloud/src/server/workspaces/` | caution | 836 | 30 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 2 | `packages/cloud/src/server/documents/` | caution | 1493 | 10 | napi-rs | Date parsing (5); Async and promises (161) |
| 2 | `packages/cloud/src/server/auth/` | caution | 1213 | 0 | napi-rs | Date parsing (3); Async and promises (132) |
| 3 | `packages/cloud/src/runtime/postgres/` | caution | 24 | 100 | napi-rs | - |
| 3 | `packages/cloud/src/ai-relay/db/migrations/` | caution | 23 | 96 | napi-rs | Async and promises (6) |
| 3 | `packages/cloud/src/runtime/site/` | caution | 73 | 95 | napi-rs | Async and promises (8); Callback-shaped APIs (2) |
| 3 | `packages/cloud/src/runtime/node/email/` | caution | 143 | 86 | napi-rs | Async and promises (5); Callback-shaped APIs (1) |
| 3 | `packages/cloud/src/client/portal/` | caution | 412 | 77 | napi-rs | Async and promises (3); Callback-shaped APIs (2) |
| 3 | `packages/cloud/src/runtime/s3/` | caution | 229 | 67 | napi-rs | Async and promises (22); Dynamic typing (2) |
| 3 | `packages/cloud/src/client/auth/` | ready | 247 | 60 | napi-rs | Async and promises (10); Callback-shaped APIs (7) |
| 3 | `packages/cloud/src/client/` | caution | 1163 | 29 | napi-rs | Async and promises (136); Callback-shaped APIs (6) |
| 4 | `packages/cloud/src/ai-relay/db/` | caution | 48 | 93 | napi-rs | Async and promises (3) |
| 4 | `packages/cloud/src/runtime/cloudflare/` | ready | 368 | 72 | napi-rs | Async and promises (17); Callback-shaped APIs (4) |
| 5 | `packages/cloud/deploy/cloudflare/` | ready | 5 | 100 | napi-rs | - |
| 5 | `packages/cloud/src/ai-relay/` | caution | 486 | 39 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 6 | `packages/cloud/src/runtime/node/ai-relay/` | caution | 86 | 76 | napi-rs | Async and promises (12); State outside the arguments (globals, environment) (2) |
| 6 | `packages/cloud/src/runtime/node/` | caution | 500 | 51 | napi-rs | String offsets and slicing (1); Async and promises (53) |
| 7 | `packages/cloud/src/runtime/node/entitlements/` | caution | 47 | 93 | napi-rs | String offsets and slicing (2); Async and promises (6) |

### 9. @pairdraw/design-jsx (`packages/design-jsx`, portable, 43 test files, uses @pairdraw/emit, @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/design-jsx/src/mini-react.ts` | caution | 20 | 97 | wasm-bindgen | Callback-shaped APIs (1) |
| 0 | `packages/design-jsx/src/reference/` | ready | 46 | 97 | wasm-bindgen | - |
| 0 | `packages/design-jsx/src/transform.ts` | ready | 56 | 90 | wasm-bindgen | String offsets and slicing (1); Exceptions (4) |
| 0 | `packages/design-jsx/src/cooperative.ts` | caution | 33 | 87 | wasm-bindgen | Callback-shaped APIs (6); Async and promises (2) |
| 0 | `packages/design-jsx/src/refs.ts` | caution | 33 | 87 | wasm-bindgen | Reflection and prototypes (2); Dynamic typing (1) |
| 0 | `packages/design-jsx/src/enums.ts` | caution | 153 | 84 | wasm-bindgen | Insertion-ordered maps and object keys (5); Callback-shaped APIs (2) |
| 0 | `packages/design-jsx/src/reconcile.ts` | caution | 108 | 83 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (8) |
| 0 | `packages/design-jsx/src/definitions.ts` | ready | 249 | 82 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 1 | `packages/design-jsx/src/figjam-text.ts` | caution | 29 | 100 | wasm-bindgen | - |
| 1 | `packages/design-jsx/src/effects.ts` | ready | 129 | 98 | wasm-bindgen | - |
| 1 | `packages/design-jsx/src/paints.ts` | ready | 188 | 89 | wasm-bindgen | Dynamic typing (2); URL and encoding APIs (1) |
| 1 | `packages/design-jsx/src/props-overrides.ts` | ready | 430 | 89 | wasm-bindgen | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (1) |
| 1 | `packages/design-jsx/src/schema.ts` | caution | 205 | 82 | wasm-bindgen | Insertion-ordered maps and object keys (3); Dynamic typing (1) |
| 1 | `packages/design-jsx/src/tree.ts` | ready | 225 | 80 | wasm-bindgen | Dynamic typing (9); Callback-shaped APIs (1) |
| 1 | `packages/design-jsx/src/component-properties.ts` | caution | 356 | 69 | wasm-bindgen | Insertion-ordered maps and object keys (14); Reflection and prototypes (2) |
| 1 | `packages/design-jsx/src/overrides/` | ready | 484 | 69 | wasm-bindgen | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 1 | `packages/design-jsx/src/variables/` | ready | 371 | 64 | wasm-bindgen | Insertion-ordered maps and object keys (8); Reflection and prototypes (6) |
| 2 | `packages/design-jsx/src/components.ts` | caution | 90 | 100 | wasm-bindgen | - |
| 2 | `packages/design-jsx/src/jsx-runtime.ts` | ready | 44 | 99 | wasm-bindgen | Callback-shaped APIs (1) |
| 2 | `packages/design-jsx/src/stickies.ts` | caution | 60 | 97 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 2 | `packages/design-jsx/src/types.ts` | ready | 13 | 97 | wasm-bindgen | Callback-shaped APIs (1) |
| 2 | `packages/design-jsx/src/scalar-bindings.ts` | caution | 31 | 95 | wasm-bindgen | Insertion-ordered maps and object keys (2); Callback-shaped APIs (1) |
| 2 | `packages/design-jsx/src/services.ts` | ready | 21 | 94 | wasm-bindgen | Callback-shaped APIs (5) |
| 2 | `packages/design-jsx/src/text-content.ts` | ready | 192 | 91 | wasm-bindgen | Callback-shaped APIs (1); Exceptions (3) |
| 2 | `packages/design-jsx/src/helpers.ts` | ready | 134 | 87 | wasm-bindgen | Insertion-ordered maps and object keys (3); Callback-shaped APIs (2) |
| 2 | `packages/design-jsx/src/behaviours/` | ready | 361 | 58 | wasm-bindgen | String offsets and slicing (6); Insertion-ordered maps and object keys (12) |
| 3 | `packages/design-jsx/src/jsx-dev-runtime.ts` | ready | 1 | 100 | wasm-bindgen | - |
| 3 | `packages/design-jsx/src/shapes-with-text.ts` | caution | 59 | 99 | wasm-bindgen | Number semantics (1) |
| 3 | `packages/design-jsx/src/connectors.ts` | ready | 256 | 83 | wasm-bindgen | Insertion-ordered maps and object keys (6); Dynamic typing (2) |
| 3 | `packages/design-jsx/src/elements.ts` | ready | 263 | 82 | wasm-bindgen | Insertion-ordered maps and object keys (10); Callback-shaped APIs (2) |
| 3 | `packages/design-jsx/src/export/` | caution | 1812 | 2 | wasm-bindgen | String offsets and slicing (10); Regex features the `regex` crate lacks (2) |
| 4 | `packages/design-jsx/src/reference.ts` | ready | 15 | 100 | wasm-bindgen | - |
| 4 | `packages/design-jsx/src/order.ts` | ready | 84 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (4) |
| 4 | `packages/design-jsx/src/attributes.ts` | ready | 23 | 90 | wasm-bindgen | String offsets and slicing (2); Exceptions (2) |
| 4 | `packages/design-jsx/src/streaming/` | ready | 281 | 56 | wasm-bindgen | String offsets and slicing (5); Regex features the `regex` crate lacks (3) |
| 5 | `packages/design-jsx/src/renderer.ts` | caution | 646 | 49 | wasm-bindgen | String offsets and slicing (3); Async and promises (18) |
| 6 | `packages/design-jsx/src/render.ts` | blocked | 223 | 57 | wasm-bindgen | String offsets and slicing (11); Regex features the `regex` crate lacks (2) |
| 7 | `packages/design-jsx/src/fields.ts` | caution | 28 | 100 | wasm-bindgen | Exceptions (1) |
| 8 | `packages/design-jsx/src/index.ts` | ready | 153 | 91 | wasm-bindgen | - |

### 10. @pairdraw/dom-css (`packages/dom-css`, node, 63 test files, uses @pairdraw/emit, @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/dom-css/src/cssom/` | caution | 51 | 95 | napi-rs | Dynamic typing (2); Callback-shaped APIs (2) |
| 0 | `packages/dom-css/src/runtime/css/` | ready | 96 | 73 | napi-rs | Regex features the `regex` crate lacks (7); String offsets and slicing (5) |
| 1 | `packages/dom-css/src/types.ts` | ready | 45 | 90 | napi-rs | Callback-shaped APIs (3) |
| 1 | `packages/dom-css/src/behaviours/` | ready | 325 | 80 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (13) |
| 1 | `packages/dom-css/src/export/components/react/` | ready | 674 | 67 | napi-rs | Insertion-ordered maps and object keys (6); Async and promises (3) |
| 1 | `packages/dom-css/src/behaviours/states/` | caution | 658 | 42 | napi-rs | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |
| 1 | `packages/dom-css/src/export/storybook/` | caution | 1147 | 40 | napi-rs | String offsets and slicing (5); Insertion-ordered maps and object keys (17) |
| 1 | `packages/dom-css/src/export/components/` | caution | 1964 | 13 | napi-rs | String offsets and slicing (5); Intl and locale-aware strings (1) |
| 1 | `packages/dom-css/src/export/` | caution | 2041 | 0 | napi-rs | String offsets and slicing (8); Regex features the `regex` crate lacks (6) |
| 1 | `packages/dom-css/src/tokens/` | caution | 1209 | 0 | napi-rs | String offsets and slicing (17); Regex features the `regex` crate lacks (3) |
| 2 | `packages/dom-css/src/runtime/browser/` | caution | 437 | 59 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (4) |
| 2 | `packages/dom-css/src/import/jsx/source/` | caution | 1103 | 28 | napi-rs | String offsets and slicing (9); Regex features the `regex` crate lacks (1) |
| 3 | `packages/dom-css/src/runtime/` | caution | 9 | 99 | napi-rs | - |
| 3 | `packages/dom-css/src/runtime/headless/` | caution | 476 | 46 | napi-rs | String offsets and slicing (12); Regex features the `regex` crate lacks (5) |
| 3 | `packages/dom-css/src/import/` | caution | 2116 | 0 | napi-rs | String offsets and slicing (26); Regex features the `regex` crate lacks (21) |
| 4 | `packages/dom-css/src/import/jsx/` | caution | 201 | 75 | napi-rs | String offsets and slicing (5); Async and promises (10) |
| 5 | `packages/dom-css/src/index.ts` | ready | 60 | 100 | napi-rs | - |
| 5 | `packages/dom-css/src/browser.ts` | caution | 125 | 94 | napi-rs | Async and promises (16); Exceptions (2) |

### 11. @pairdraw/fig (`packages/fig`, portable, 285 test files, uses @pairdraw/kiwi, @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/fig/src/node-change/instance/linkage/` | caution | 76 | 97 | wasm-bindgen | Insertion-ordered maps and object keys (2) |
| 0 | `packages/fig/src/node-classification.ts` | ready | 28 | 97 | wasm-bindgen | Insertion-ordered maps and object keys (2) |
| 0 | `packages/fig/src/schema.ts` | ready | 30 | 95 | wasm-bindgen | Regex features the `regex` crate lacks (1) |
| 0 | `packages/fig/src/node-change/path/` | ready | 185 | 94 | wasm-bindgen | Number semantics (2) |
| 0 | `packages/fig/src/source-metadata.ts` | ready | 129 | 92 | wasm-bindgen | Insertion-ordered maps and object keys (5) |
| 0 | `packages/fig/src/node-change/instance/` | caution | 92 | 91 | wasm-bindgen | Insertion-ordered maps and object keys (3); Callback-shaped APIs (2) |
| 0 | `packages/fig/src/document/component/` | ready | 187 | 84 | wasm-bindgen | Insertion-ordered maps and object keys (8); Callback-shaped APIs (2) |
| 0 | `packages/fig/src/thumbnail.ts` | ready | 131 | 83 | wasm-bindgen | Async and promises (6); Callback-shaped APIs (1) |
| 0 | `packages/fig/src/zip.ts` | caution | 190 | 82 | wasm-bindgen | String offsets and slicing (1); URL and encoding APIs (1) |
| 0 | `packages/fig/src/node-change/font/` | ready | 195 | 73 | wasm-bindgen | String offsets and slicing (4); Insertion-ordered maps and object keys (3) |
| 1 | `packages/fig/src/fonts.ts` | ready | 65 | 90 | wasm-bindgen | String offsets and slicing (2); Number semantics (6) |
| 1 | `packages/fig/src/node-change/vector/` | ready | 317 | 88 | wasm-bindgen | Insertion-ordered maps and object keys (3); Number semantics (4) |
| 1 | `packages/fig/src/node-change/export/assignments/` | caution | 218 | 87 | wasm-bindgen | Insertion-ordered maps and object keys (13); Dynamic typing (1) |
| 1 | `packages/fig/src/node-change/style/` | ready | 275 | 84 | wasm-bindgen | Insertion-ordered maps and object keys (4); Dynamic typing (1) |
| 1 | `packages/fig/src/node-change/derived-text/` | ready | 334 | 80 | wasm-bindgen | String offsets and slicing (1); Insertion-ordered maps and object keys (3) |
| 1 | `packages/fig/src/node-change/text/` | ready | 283 | 77 | wasm-bindgen | Insertion-ordered maps and object keys (5); Callback-shaped APIs (3) |
| 1 | `packages/fig/src/node-change/generated/` | ready | 718 | 69 | wasm-bindgen | Insertion-ordered maps and object keys (7); Callback-shaped APIs (6) |
| 1 | `packages/fig/src/node-change/variable/` | ready | 679 | 62 | wasm-bindgen | Insertion-ordered maps and object keys (14); Callback-shaped APIs (6) |
| 1 | `packages/fig/src/archive.ts` | ready | 269 | 58 | wasm-bindgen | String offsets and slicing (6); Insertion-ordered maps and object keys (10) |
| 1 | `packages/fig/src/node-change/export/` | caution | 1786 | 12 | wasm-bindgen | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (22) |
| 1 | `packages/fig/src/node-change/` | caution | 3873 | 0 | wasm-bindgen | String offsets and slicing (6); Regex features the `regex` crate lacks (2) |
| 2 | `packages/fig/src/instance-overrides/scale/` | ready | 135 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (1); Exceptions (1) |
| 2 | `packages/fig/src/instance-overrides/bindings/` | ready | 189 | 93 | wasm-bindgen | Callback-shaped APIs (1) |
| 2 | `packages/fig/src/document/bindings/` | ready | 176 | 89 | wasm-bindgen | Insertion-ordered maps and object keys (5); Callback-shaped APIs (2) |
| 2 | `packages/fig/src/instance-overrides/style/` | ready | 159 | 85 | wasm-bindgen | Dynamic typing (5); Insertion-ordered maps and object keys (3) |
| 2 | `packages/fig/src/clipboard/` | ready | 156 | 76 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (4) |
| 2 | `packages/fig/src/instance-overrides/occurrence/` | ready | 268 | 69 | wasm-bindgen | String offsets and slicing (1); Callback-shaped APIs (5) |
| 2 | `packages/fig/src/record-patch/` | caution | 798 | 50 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (27) |
| 2 | `packages/fig/src/instance-overrides/` | caution | 1584 | 18 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (34) |
| 2 | `packages/fig/src/document/` | caution | 1936 | 0 | wasm-bindgen | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 3 | `packages/fig/src/index.ts` | ready | 124 | 100 | wasm-bindgen | Exceptions (1) |

### 12. @pairdraw/pen (`packages/pen`, portable, 41 test files, uses @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/pen/src/written-nodes.ts` | caution | 12 | 100 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 0 | `packages/pen/src/placement.ts` | ready | 64 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (2) |
| 0 | `packages/pen/src/jsonc.ts` | ready | 65 | 84 | wasm-bindgen | String offsets and slicing (8); Regex features the `regex` crate lacks (1) |
| 1 | `packages/pen/src/schema.ts` | ready | 311 | 81 | wasm-bindgen | - |
| 2 | `packages/pen/src/document-libraries.ts` | caution | 36 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (3) |
| 2 | `packages/pen/src/plugin-data.ts` | ready | 78 | 90 | wasm-bindgen | Insertion-ordered maps and object keys (1); JSON round-trips (2) |
| 2 | `packages/pen/src/images.ts` | ready | 95 | 89 | wasm-bindgen | Insertion-ordered maps and object keys (2); Callback-shaped APIs (1) |
| 2 | `packages/pen/src/variables.ts` | ready | 306 | 55 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (21) |
| 3 | `packages/pen/src/text.ts` | caution | 89 | 100 | wasm-bindgen | - |
| 3 | `packages/pen/src/placeholders.ts` | ready | 61 | 99 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 3 | `packages/pen/src/layout.ts` | ready | 110 | 94 | wasm-bindgen | String offsets and slicing (1) |
| 3 | `packages/pen/src/geometry.ts` | ready | 139 | 92 | wasm-bindgen | Insertion-ordered maps and object keys (3) |
| 3 | `packages/pen/src/paints.ts` | ready | 354 | 87 | wasm-bindgen | Dynamic typing (2); Number semantics (4) |
| 3 | `packages/pen/src/assets.ts` | ready | 159 | 77 | wasm-bindgen | String offsets and slicing (4); Insertion-ordered maps and object keys (8) |
| 4 | `packages/pen/src/effects.ts` | caution | 57 | 100 | wasm-bindgen | - |
| 4 | `packages/pen/src/imports.ts` | caution | 127 | 80 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (8) |
| 5 | `packages/pen/src/slots.ts` | caution | 29 | 100 | wasm-bindgen | - |
| 5 | `packages/pen/src/annotations.ts` | ready | 99 | 98 | wasm-bindgen | Insertion-ordered maps and object keys (1) |
| 5 | `packages/pen/src/icons.ts` | caution | 134 | 97 | wasm-bindgen | JSON round-trips (1) |
| 5 | `packages/pen/src/nodes.ts` | caution | 355 | 78 | wasm-bindgen | Insertion-ordered maps and object keys (3); Callback-shaped APIs (3) |
| 6 | `packages/pen/src/instances.ts` | caution | 215 | 81 | wasm-bindgen | String offsets and slicing (1); Insertion-ordered maps and object keys (3) |
| 6 | `packages/pen/src/library.ts` | caution | 128 | 81 | wasm-bindgen | String offsets and slicing (2); Insertion-ordered maps and object keys (6) |
| 7 | `packages/pen/src/read.ts` | caution | 129 | 84 | wasm-bindgen | Insertion-ordered maps and object keys (9); Callback-shaped APIs (3) |
| 7 | `packages/pen/src/write.ts` | ready | 1003 | 55 | wasm-bindgen | Intl and locale-aware strings (2); Insertion-ordered maps and object keys (22) |
| 8 | `packages/pen/src/index.ts` | ready | 30 | 100 | wasm-bindgen | - |

### 13. @pairdraw/core (`packages/core`, node, 867 test files, uses @pairdraw/design-jsx, @pairdraw/dom-css, @pairdraw/drawio, @pairdraw/fig, @pairdraw/kiwi, @pairdraw/mermaid, @pairdraw/pen, @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/core/src/tools/prompts/` | ready | 3 | 100 | napi-rs | - |
| 0 | `packages/core/src/profiler/frame/` | ready | 225 | 93 | napi-rs | Insertion-ordered maps and object keys (1); Clock and random numbers (3) |
| 0 | `packages/core/src/tools/calc/` | caution | 113 | 88 | napi-rs | Insertion-ordered maps and object keys (3); Callback-shaped APIs (3) |
| 0 | `packages/core/src/ai/` | ready | 671 | 86 | napi-rs | - |
| 0 | `packages/core/src/cache/` | caution | 181 | 75 | napi-rs | Generators (4); Callback-shaped APIs (3) |
| 0 | `packages/core/src/xpath.ts` | caution | 286 | 74 | napi-rs | String offsets and slicing (1); Async and promises (6) |
| 0 | `packages/core/src/layout/arrange/` | caution | 866 | 38 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (29) |
| 1 | `packages/core/src/canvas/paths/` | caution | 456 | 85 | napi-rs | Callback-shaped APIs (6); Insertion-ordered maps and object keys (1) |
| 1 | `packages/core/src/profiler/` | ready | 671 | 68 | napi-rs | Insertion-ordered maps and object keys (4); Callback-shaped APIs (4) |
| 2 | `packages/core/src/canvas/gradients/` | caution | 36 | 100 | napi-rs | Exceptions (2) |
| 2 | `packages/core/src/canvas/node-edit/` | caution | 53 | 100 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 2 | `packages/core/src/canvas/overlays/ai/` | ready | 140 | 100 | napi-rs | Callback-shaped APIs (1); Clock and random numbers (1) |
| 2 | `packages/core/src/editor/pages/` | caution | 39 | 100 | napi-rs | Insertion-ordered maps and object keys (1) |
| 2 | `packages/core/src/kiwi/fig/node-change/` | ready | 1 | 100 | napi-rs | - |
| 2 | `packages/core/src/tools/variables/` | ready | 279 | 99 | napi-rs | Insertion-ordered maps and object keys (1); Exceptions (1) |
| 2 | `packages/core/src/canvas/issues/` | caution | 57 | 98 | napi-rs | - |
| 2 | `packages/core/src/canvas/renderer/retained-backing/` | ready | 91 | 98 | napi-rs | Clock and random numbers (1) |
| 2 | `packages/core/src/library/builtin/` | caution | 129 | 97 | napi-rs | Async and promises (1) |
| 2 | `packages/core/src/canvas/text/emoji/` | caution | 177 | 96 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (1) |
| 2 | `packages/core/src/tools/script/` | caution | 48 | 95 | napi-rs | Callback-shaped APIs (4) |
| 2 | `packages/core/src/canvas/guides/` | ready | 314 | 94 | napi-rs | Number semantics (1) |
| 2 | `packages/core/src/editor/state/` | caution | 101 | 94 | napi-rs | Insertion-ordered maps and object keys (3); Reflection and prototypes (1) |
| 2 | `packages/core/src/tools/registry/` | ready | 333 | 94 | napi-rs | - |
| 2 | `packages/core/src/tools/styles/` | caution | 209 | 94 | napi-rs | Insertion-ordered maps and object keys (1) |
| 2 | `packages/core/src/editor/play/` | caution | 109 | 93 | napi-rs | Insertion-ordered maps and object keys (3) |
| 2 | `packages/core/src/editor/variations/` | caution | 215 | 93 | napi-rs | Exceptions (8) |
| 2 | `packages/core/src/kiwi/fig/node-change/font/` | caution | 58 | 93 | napi-rs | Async and promises (10); Insertion-ordered maps and object keys (5) |
| 2 | `packages/core/src/canvas/noise/` | ready | 340 | 92 | napi-rs | Callback-shaped APIs (2); Number semantics (9) |
| 2 | `packages/core/src/geometry/handles/` | ready | 336 | 89 | napi-rs | Insertion-ordered maps and object keys (1); Number semantics (21) |
| 2 | `packages/core/src/io/formats/` | caution | 117 | 89 | napi-rs | Callback-shaped APIs (6); Async and promises (1) |
| 2 | `packages/core/src/text/path/` | ready | 491 | 89 | napi-rs | Number semantics (19) |
| 2 | `packages/core/src/tools/analyze/eval/` | ready | 54 | 89 | napi-rs | String offsets and slicing (2); Async and promises (3) |
| 2 | `packages/core/src/canvas/renderer/chunks/` | caution | 370 | 88 | napi-rs | Insertion-ordered maps and object keys (9) |
| 2 | `packages/core/src/canvas/text/preparation/` | caution | 240 | 88 | napi-rs | Callback-shaped APIs (7); Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/editor/components/behaviours/` | caution | 250 | 88 | napi-rs | Insertion-ordered maps and object keys (3); Callback-shaped APIs (3) |
| 2 | `packages/core/src/canvas/shadows/` | ready | 560 | 87 | napi-rs | Insertion-ordered maps and object keys (2); Callback-shaped APIs (1) |
| 2 | `packages/core/src/constants.ts` | ready | 220 | 87 | napi-rs | Dynamic typing (1) |
| 2 | `packages/core/src/editor/alignment/` | ready | 191 | 87 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (6) |
| 2 | `packages/core/src/editor/read-only/` | caution | 227 | 87 | napi-rs | Reflection and prototypes (3); Callback-shaped APIs (3) |
| 2 | `packages/core/src/editor/history/snapshot/` | caution | 142 | 86 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/editor/structure/group/` | caution | 88 | 86 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (2) |
| 2 | `packages/core/src/tools/styles/archetypes/` | ready | 679 | 86 | napi-rs | - |
| 2 | `packages/core/src/canvas/text/paragraph/` | caution | 381 | 85 | napi-rs | Insertion-ordered maps and object keys (2); Callback-shaped APIs (2) |
| 2 | `packages/core/src/kiwi/fig/parse/` | caution | 121 | 85 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (19) |
| 2 | `packages/core/src/editor/bridges/` | caution | 280 | 84 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 2 | `packages/core/src/clipboard.ts` | caution | 246 | 83 | napi-rs | Insertion-ordered maps and object keys (12); Async and promises (4) |
| 2 | `packages/core/src/design-jsx/` | caution | 134 | 83 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/canvas/images/` | ready | 381 | 82 | napi-rs | Callback-shaped APIs (4); Insertion-ordered maps and object keys (2) |
| 2 | `packages/core/src/canvaskit.ts` | caution | 21 | 82 | napi-rs | State outside the arguments (globals, environment) (3); Callback-shaped APIs (1) |
| 2 | `packages/core/src/design-jsx/preview/` | caution | 181 | 82 | napi-rs | Async and promises (11); Callback-shaped APIs (3) |
| 2 | `packages/core/src/text/requirements/` | caution | 99 | 82 | napi-rs | Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/tools/analyze/responsive/` | ready | 269 | 82 | napi-rs | String offsets and slicing (3); Async and promises (2) |
| 2 | `packages/core/src/prototype/smart-animate/` | caution | 262 | 80 | napi-rs | String offsets and slicing (3); Insertion-ordered maps and object keys (6) |
| 2 | `packages/core/src/icons/sf-symbols/` | caution | 193 | 79 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/canvas/strokes/` | ready | 618 | 78 | napi-rs | Callback-shaped APIs (3); Insertion-ordered maps and object keys (1) |
| 2 | `packages/core/src/editor/scale/` | ready | 247 | 78 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/icons/svg/` | ready | 288 | 78 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/editor/selection/` | caution | 380 | 76 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (6) |
| 2 | `packages/core/src/editor/views/` | ready | 478 | 76 | napi-rs | Insertion-ordered maps and object keys (4); Callback-shaped APIs (2) |
| 2 | `packages/core/src/tools/css/` | ready | 173 | 76 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (5) |
| 2 | `packages/core/src/tools/structure/` | ready | 620 | 76 | napi-rs | String offsets and slicing (1); Async and promises (5) |
| 2 | `packages/core/src/figma-api/fonts/` | ready | 254 | 75 | napi-rs | Async and promises (13); Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/io/formats/svg/text/` | caution | 559 | 74 | napi-rs | Async and promises (7); Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/tools/codegen/` | caution | 378 | 74 | napi-rs | String offsets and slicing (3); Async and promises (19) |
| 2 | `packages/core/src/vector/vectorize/` | caution | 473 | 74 | napi-rs | String offsets and slicing (2); Callback-shaped APIs (1) |
| 2 | `packages/core/src/canvas/renderer/tiles/` | ready | 985 | 73 | napi-rs | Callback-shaped APIs (4); Insertion-ordered maps and object keys (3) |
| 2 | `packages/core/src/editor/components/slots/` | caution | 236 | 72 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (7) |
| 2 | `packages/core/src/editor/components/authoring/` | caution | 603 | 70 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (8) |
| 2 | `packages/core/src/tools/stock-photo/` | ready | 359 | 70 | napi-rs | Async and promises (26); Callback-shaped APIs (4) |
| 2 | `packages/core/src/editor/shaders/` | caution | 362 | 69 | napi-rs | Async and promises (15); Callback-shaped APIs (6) |
| 2 | `packages/core/src/editor/clipboard/paste/` | caution | 418 | 68 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (22) |
| 2 | `packages/core/src/kiwi/fig/session/archive/` | caution | 334 | 68 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (15) |
| 2 | `packages/core/src/clipboard/` | caution | 308 | 67 | napi-rs | String offsets and slicing (3); Insertion-ordered maps and object keys (6) |
| 2 | `packages/core/src/tools/analyze/` | ready | 476 | 66 | napi-rs | String offsets and slicing (6); Insertion-ordered maps and object keys (12) |
| 2 | `packages/core/src/editor/connectors/` | ready | 769 | 65 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (13) |
| 2 | `packages/core/src/tools/analyze/overlaps/` | ready | 915 | 65 | napi-rs | String offsets and slicing (3); Insertion-ordered maps and object keys (2) |
| 2 | `packages/core/src/tools/image-ai/` | ready | 359 | 65 | napi-rs | Regex features the `regex` crate lacks (3); String offsets and slicing (1) |
| 2 | `packages/core/src/io/formats/design-tokens/plan/` | caution | 723 | 64 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (10) |
| 2 | `packages/core/src/pairdraw-api/` | caution | 794 | 64 | napi-rs | Insertion-ordered maps and object keys (3); Reflection and prototypes (2) |
| 2 | `packages/core/src/editor/components/` | caution | 657 | 63 | napi-rs | Insertion-ordered maps and object keys (16); Async and promises (4) |
| 2 | `packages/core/src/layout.ts` | caution | 599 | 63 | napi-rs | Dynamic typing (4); Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/editor/text/` | caution | 687 | 61 | napi-rs | String offsets and slicing (2); Callback-shaped APIs (12) |
| 2 | `packages/core/src/io/formats/mermaid/` | ready | 402 | 61 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (3) |
| 2 | `packages/core/src/icons/material-symbols/` | caution | 309 | 59 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 2 | `packages/core/src/editor/components/variants/` | caution | 1069 | 58 | napi-rs | Insertion-ordered maps and object keys (25); Callback-shaped APIs (1) |
| 2 | `packages/core/src/io/formats/fig/` | caution | 275 | 58 | napi-rs | String offsets and slicing (2); Intl and locale-aware strings (1) |
| 2 | `packages/core/src/io/formats/pen/` | caution | 332 | 58 | napi-rs | String offsets and slicing (2); Async and promises (39) |
| 2 | `packages/core/src/vector/vectorize/svg/` | ready | 504 | 58 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/io/formats/design-tokens/sync/` | ready | 625 | 57 | napi-rs | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (19) |
| 2 | `packages/core/src/io/formats/fig/export/patch/` | caution | 588 | 57 | napi-rs | String offsets and slicing (3); Insertion-ordered maps and object keys (31) |
| 2 | `packages/core/src/lint/rules/` | ready | 916 | 57 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (3) |
| 2 | `packages/core/src/editor/shapes/` | caution | 784 | 55 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (9) |
| 2 | `packages/core/src/io/formats/code/` | ready | 346 | 55 | napi-rs | Regex features the `regex` crate lacks (13); String offsets and slicing (3) |
| 2 | `packages/core/src/kiwi/fig/population/` | caution | 704 | 55 | napi-rs | Insertion-ordered maps and object keys (23); Callback-shaped APIs (22) |
| 2 | `packages/core/src/figma-api/text/` | ready | 650 | 54 | napi-rs | String offsets and slicing (5); Insertion-ordered maps and object keys (9) |
| 2 | `packages/core/src/geometry/` | ready | 1184 | 54 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (2) |
| 2 | `packages/core/src/io/formats/html/` | ready | 219 | 54 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (3) |
| 2 | `packages/core/src/canvas/text/layout/` | ready | 1030 | 53 | napi-rs | String offsets and slicing (4); Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/rpc/` | caution | 796 | 53 | napi-rs | String offsets and slicing (4); Insertion-ordered maps and object keys (11) |
| 2 | `packages/core/src/tools/vector/` | ready | 924 | 53 | napi-rs | Async and promises (19); Dynamic typing (4) |
| 2 | `packages/core/src/canvas/labels/` | ready | 1413 | 52 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (6) |
| 2 | `packages/core/src/figma-api/accessors/text/` | caution | 880 | 50 | napi-rs | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (19) |
| 2 | `packages/core/src/text/resolver/` | caution | 376 | 50 | napi-rs | Intl and locale-aware strings (6); String offsets and slicing (1) |
| 2 | `packages/core/src/io/formats/pptx/` | caution | 773 | 49 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/canvas/shaders/` | caution | 567 | 48 | napi-rs | String offsets and slicing (12); Regex features the `regex` crate lacks (9) |
| 2 | `packages/core/src/figma-api/variables/` | caution | 717 | 48 | napi-rs | Insertion-ordered maps and object keys (15); Dynamic typing (8) |
| 2 | `packages/core/src/io/formats/video/` | caution | 609 | 48 | napi-rs | Async and promises (43); Callback-shaped APIs (9) |
| 2 | `packages/core/src/tools/create/` | caution | 1164 | 46 | napi-rs | String offsets and slicing (1); Async and promises (29) |
| 2 | `packages/core/src/io/formats/raster/` | caution | 767 | 39 | napi-rs | Async and promises (21); Insertion-ordered maps and object keys (6) |
| 2 | `packages/core/src/kiwi/fig/session/` | caution | 677 | 38 | napi-rs | String offsets and slicing (3); Intl and locale-aware strings (2) |
| 2 | `packages/core/src/tools/describe/` | caution | 1145 | 38 | napi-rs | Regex features the `regex` crate lacks (27); String offsets and slicing (8) |
| 2 | `packages/core/src/design-memory/` | caution | 1021 | 35 | napi-rs | String offsets and slicing (5); Insertion-ordered maps and object keys (16) |
| 2 | `packages/core/src/text/web-font/` | caution | 624 | 35 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/editor/history/` | caution | 938 | 34 | napi-rs | Insertion-ordered maps and object keys (36); Callback-shaped APIs (14) |
| 2 | `packages/core/src/io/formats/design-tokens/css/` | caution | 802 | 33 | napi-rs | String offsets and slicing (13); Regex features the `regex` crate lacks (9) |
| 2 | `packages/core/src/lint/` | caution | 780 | 33 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (1) |
| 2 | `packages/core/src/tools/read/` | caution | 1224 | 32 | napi-rs | String offsets and slicing (4); Intl and locale-aware strings (4) |
| 2 | `packages/core/src/editor/structure/` | caution | 1052 | 30 | napi-rs | String offsets and slicing (15); Regexes built at runtime (2) |
| 2 | `packages/core/src/editor/clipboard/` | caution | 1462 | 29 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (56) |
| 2 | `packages/core/src/io/` | caution | 1173 | 27 | napi-rs | String offsets and slicing (2); Async and promises (52) |
| 2 | `packages/core/src/canvas/overlays/` | caution | 2454 | 26 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (4) |
| 2 | `packages/core/src/tools/analyze/diff/` | caution | 982 | 23 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (3) |
| 2 | `packages/core/src/figma-api/accessors/` | caution | 1797 | 22 | napi-rs | Reflection and prototypes (30); Insertion-ordered maps and object keys (11) |
| 2 | `packages/core/src/io/formats/fig/export/` | caution | 1179 | 21 | napi-rs | String offsets and slicing (2); Async and promises (26) |
| 2 | `packages/core/src/io/formats/pdf/` | blocked | 747 | 20 | napi-rs | String offsets and slicing (4); Dynamic code (eval, code built at runtime, computed import) (1) |
| 2 | `packages/core/src/io/formats/drawio/` | caution | 1622 | 14 | napi-rs | String offsets and slicing (8); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/tools/` | caution | 1234 | 14 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/vector/` | caution | 2207 | 11 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (34) |
| 2 | `packages/core/src/prototype/` | caution | 1847 | 10 | napi-rs | String offsets and slicing (6); Callback-shaped APIs (21) |
| 2 | `packages/core/src/icons/` | caution | 1045 | 7 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (3) |
| 2 | `packages/core/src/tools/modify/` | caution | 1925 | 7 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (3) |
| 2 | `packages/core/src/io/formats/design-tokens/` | caution | 1688 | 5 | napi-rs | Regex features the `regex` crate lacks (4); String offsets and slicing (3) |
| 2 | `packages/core/src/canvas/renderer/` | caution | 2582 | 1 | napi-rs | Insertion-ordered maps and object keys (10); Async and promises (8) |
| 2 | `packages/core/src/canvas/` | caution | 6023 | 0 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/canvas/text/` | caution | 1843 | 0 | napi-rs | String offsets and slicing (9); Regex features the `regex` crate lacks (2) |
| 2 | `packages/core/src/editor/` | caution | 7018 | 0 | napi-rs | String offsets and slicing (16); Intl and locale-aware strings (3) |
| 2 | `packages/core/src/figma-api/` | caution | 5780 | 0 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/io/formats/svg/` | caution | 2598 | 0 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (3) |
| 2 | `packages/core/src/layout/` | caution | 2015 | 0 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (26) |
| 2 | `packages/core/src/library/` | caution | 1457 | 0 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (1) |
| 2 | `packages/core/src/text/` | caution | 2356 | 0 | napi-rs | String offsets and slicing (14); Intl and locale-aware strings (11) |
| 2 | `packages/core/src/text/font/` | caution | 2519 | 0 | napi-rs | String offsets and slicing (20); Intl and locale-aware strings (4) |
| 3 | `packages/core/src/kiwi/fig/` | ready | 1 | 100 | napi-rs | - |
| 3 | `packages/core/src/index.ts` | ready | 1 | 95 | napi-rs | - |
| 3 | `packages/core/src/node/` | caution | 398 | 67 | napi-rs | String offsets and slicing (3); Async and promises (58) |

### 14. @pairdraw/harness (`packages/harness`, node, 6 test files, uses @pairdraw/core)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/harness/src/output.ts` | caution | 9 | 98 | napi-rs | State outside the arguments (globals, environment) (3) |
| 0 | `packages/harness/src/typescript-dependencies.ts` | caution | 21 | 98 | napi-rs | - |
| 0 | `packages/harness/src/protocol.ts` | caution | 176 | 96 | napi-rs | Exceptions (18); JSON round-trips (2) |
| 1 | `packages/harness/src/backends/` | caution | 188 | 71 | napi-rs | Async and promises (8); Callback-shaped APIs (4) |
| 2 | `packages/harness/src/session-store.ts` | caution | 63 | 85 | napi-rs | Async and promises (7); Dynamic typing (5) |
| 3 | `packages/harness/src/service.ts` | caution | 109 | 86 | napi-rs | Async and promises (19); Insertion-ordered maps and object keys (3) |
| 4 | `packages/harness/src/index.ts` | ready | 24 | 100 | napi-rs | - |
| 4 | `packages/harness/src/stdio.ts` | ready | 140 | 80 | napi-rs | Async and promises (26); State outside the arguments (globals, environment) (5) |

### 15. @pairdraw/mcp (`packages/mcp`, node, 28 test files, uses @pairdraw/core)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/mcp/src/json.ts` | ready | 1 | 100 | napi-rs | - |
| 0 | `packages/mcp/src/result.ts` | ready | 45 | 100 | napi-rs | Number semantics (2); JSON round-trips (2) |
| 0 | `packages/mcp/src/root.ts` | caution | 4 | 100 | napi-rs | State outside the arguments (globals, environment) (1) |
| 0 | `packages/mcp/src/auth.ts` | ready | 17 | 99 | napi-rs | String offsets and slicing (1) |
| 0 | `packages/mcp/src/rpc-types.ts` | ready | 5 | 99 | napi-rs | Callback-shaped APIs (2) |
| 1 | `packages/mcp/src/skill/` | caution | 157 | 90 | napi-rs | Callback-shaped APIs (3); Insertion-ordered maps and object keys (1) |
| 1 | `packages/mcp/src/browser-rpc.ts` | ready | 404 | 75 | napi-rs | Callback-shaped APIs (9); Insertion-ordered maps and object keys (7) |
| 1 | `packages/mcp/src/tool/` | caution | 1257 | 12 | napi-rs | String offsets and slicing (2); Async and promises (88) |
| 2 | `packages/mcp/src/http-options.ts` | ready | 17 | 100 | napi-rs | - |
| 2 | `packages/mcp/src/transport/` | ready | 324 | 57 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 3 | `packages/mcp/src/stdio/` | caution | 315 | 85 | napi-rs | Async and promises (15); Callback-shaped APIs (2) |
| 3 | `packages/mcp/src/agents/` | caution | 1147 | 5 | napi-rs | String offsets and slicing (7); Regex features the `regex` crate lacks (4) |
| 4 | `packages/mcp/src/server/` | caution | 916 | 27 | napi-rs | String offsets and slicing (1); Async and promises (93) |
| 5 | `packages/mcp/src/server.ts` | caution | 396 | 72 | napi-rs | Async and promises (14); Callback-shaped APIs (5) |
| 6 | `packages/mcp/src/stdio.ts` | ready | 109 | 89 | napi-rs | State outside the arguments (globals, environment) (6); Async and promises (1) |
| 6 | `packages/mcp/src/connect.ts` | ready | 144 | 80 | napi-rs | Regex features the `regex` crate lacks (1); State outside the arguments (globals, environment) (7) |
| 6 | `packages/mcp/src/index.ts` | ready | 157 | 76 | napi-rs | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |

### 16. @pairdraw/cli (`packages/cli`, node, 56 test files, uses @pairdraw/core, @pairdraw/dom-css, @pairdraw/fig, @pairdraw/mcp, @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/cli/bin/` | ready | 2 | 100 | napi-rs | - |
| 0 | `packages/cli/src/input.ts` | ready | 7 | 97 | napi-rs | Async and promises (1) |
| 0 | `packages/cli/src/format.ts` | ready | 84 | 76 | napi-rs | Async and promises (3); Callback-shaped APIs (1) |
| 0 | `packages/cli/src/library/` | caution | 136 | 73 | napi-rs | Intl and locale-aware strings (1); Async and promises (24) |
| 1 | `packages/cli/src/options.ts` | ready | 34 | 94 | napi-rs | Async and promises (2); Exceptions (2) |
| 1 | `packages/cli/src/app/` | ready | 295 | 61 | napi-rs | Async and promises (19); State outside the arguments (globals, environment) (3) |
| 2 | `packages/cli/src/commands/documents/` | ready | 150 | 94 | napi-rs | Async and promises (3); Exceptions (1) |
| 2 | `packages/cli/src/headless.ts` | caution | 243 | 67 | napi-rs | Async and promises (31); Dynamic typing (3) |
| 3 | `packages/cli/src/rpc-data.ts` | caution | 32 | 94 | napi-rs | Async and promises (3); Dynamic typing (1) |
| 3 | `packages/cli/src/tool-data.ts` | caution | 121 | 86 | napi-rs | Async and promises (15); State outside the arguments (globals, environment) (1) |
| 4 | `packages/cli/src/commands/diff/` | ready | 334 | 79 | napi-rs | Async and promises (28); Number semantics (1) |
| 4 | `packages/cli/src/session/` | ready | 206 | 74 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (18) |
| 4 | `packages/cli/src/commands/export/storybook/` | ready | 404 | 68 | napi-rs | Async and promises (38); Insertion-ordered maps and object keys (10) |
| 4 | `packages/cli/src/commands/export/` | ready | 579 | 58 | napi-rs | String offsets and slicing (5); Async and promises (37) |
| 4 | `packages/cli/src/commands/analyze/` | ready | 614 | 56 | napi-rs | String offsets and slicing (12); Async and promises (17) |
| 5 | `packages/cli/src/shell/` | ready | 199 | 75 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 5 | `packages/cli/src/agent/` | caution | 469 | 44 | napi-rs | Regex features the `regex` crate lacks (3); String offsets and slicing (1) |
| 5 | `packages/cli/src/check/` | caution | 796 | 42 | napi-rs | String offsets and slicing (5); Intl and locale-aware strings (1) |
| 6 | `packages/cli/src/commands/` | caution | 2462 | 0 | napi-rs | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |
| 7 | `packages/cli/src/index.ts` | ready | 153 | 64 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (2) |

### 17. @pairdraw/vue (`packages/vue`, node, 84 test files, uses @pairdraw/core, @pairdraw/dom-css, @pairdraw/scene-graph)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/vue/src/i18n/locales/de/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/es/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/fr/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/id/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/it/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/ja/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/pl/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/ru/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/i18n/locales/zh-cn/` | ready | 81 | 100 | napi-rs | - |
| 0 | `packages/vue/src/shared/search/` | caution | 12 | 100 | napi-rs | Insertion-ordered maps and object keys (1) |
| 0 | `packages/vue/src/primitives/PropertyGrid/` | keep | 25 | 99 | keep | Callback-shaped APIs (2) |
| 0 | `packages/vue/src/internal/` | keep | 19 | 96 | keep | Reflection and prototypes (1); Exceptions (1) |
| 0 | `packages/vue/src/canvas/context/` | keep | 19 | 94 | keep | Callback-shaped APIs (4); Reflection and prototypes (1) |
| 0 | `packages/vue/src/controls/undo-batch/` | keep | 45 | 91 | keep | Callback-shaped APIs (3); Exceptions (1) |
| 0 | `packages/vue/src/primitives/ChannelSlider/` | keep | 135 | 88 | keep | Callback-shaped APIs (3); Reflection and prototypes (1) |
| 0 | `packages/vue/src/controls/number-expression/` | ready | 135 | 86 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 0 | `packages/vue/src/editor/viewport-kind/` | keep | 14 | 85 | keep | - |
| 0 | `packages/vue/src/lifecycle/retention/` | keep | 71 | 83 | keep | Reflection and prototypes (2); Callback-shaped APIs (1) |
| 0 | `packages/vue/src/testing/` | keep | 106 | 83 | keep | String offsets and slicing (2); Callback-shaped APIs (1) |
| 0 | `packages/vue/src/shared/` | keep | 94 | 82 | keep | Async and promises (7) |
| 0 | `packages/vue/src/controls/color-model/` | keep | 373 | 76 | keep | Callback-shaped APIs (5); Insertion-ordered maps and object keys (1) |
| 0 | `packages/vue/src/shared/drag/` | keep | 179 | 76 | keep | Callback-shaped APIs (7); Insertion-ordered maps and object keys (1) |
| 1 | `packages/vue/src/i18n/messages/variables/` | ready | 194 | 94 | napi-rs | - |
| 1 | `packages/vue/src/primitives/SegmentedControl/` | keep | 125 | 91 | keep | Callback-shaped APIs (4) |
| 1 | `packages/vue/src/primitives/GradientEditor/` | keep | 307 | 85 | keep | Callback-shaped APIs (7); Number semantics (2) |
| 1 | `packages/vue/src/editor/inline-rename/` | keep | 69 | 83 | keep | Callback-shaped APIs (7); Async and promises (2) |
| 1 | `packages/vue/src/i18n/messages/cloud/` | ready | 843 | 77 | napi-rs | - |
| 1 | `packages/vue/src/primitives/ColorPicker/` | keep | 215 | 76 | keep | Callback-shaped APIs (9); State outside the arguments (globals, environment) (2) |
| 1 | `packages/vue/src/primitives/PropertyList/` | keep | 308 | 76 | keep | Callback-shaped APIs (17); Reflection and prototypes (1) |
| 1 | `packages/vue/src/primitives/PropertySection/` | keep | 190 | 76 | keep | Async and promises (16); Callback-shaped APIs (4) |
| 1 | `packages/vue/src/primitives/CommandPalette/` | keep | 245 | 66 | keep | String offsets and slicing (1); Async and promises (13) |
| 1 | `packages/vue/src/i18n/` | keep | 424 | 59 | keep | Intl and locale-aware strings (1); Insertion-ordered maps and object keys (2) |
| 1 | `packages/vue/src/i18n/messages/` | caution | 3568 | 6 | napi-rs | - |
| 3 | `packages/vue/src/shared/font-status/` | keep | 19 | 98 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 3 | `packages/vue/src/primitives/FontPicker/` | keep | 187 | 80 | keep | Async and promises (9); Callback-shaped APIs (6) |
| 3 | `packages/vue/src/document/workspace/` | keep | 320 | 67 | keep | Insertion-ordered maps and object keys (15); Callback-shaped APIs (9) |
| 4 | `packages/vue/src/canvas/labels/` | keep | 43 | 100 | keep | Callback-shaped APIs (4) |
| 4 | `packages/vue/src/canvas/overlays/` | keep | 29 | 100 | keep | Callback-shaped APIs (1) |
| 4 | `packages/vue/src/editor/tool-cursor/` | ready | 42 | 100 | napi-rs | - |
| 4 | `packages/vue/src/controls/node-preview/` | keep | 58 | 98 | keep | Callback-shaped APIs (1); Exceptions (4) |
| 4 | `packages/vue/src/canvas/viewport/` | ready | 101 | 97 | napi-rs | Callback-shaped APIs (4); Clock and random numbers (1) |
| 4 | `packages/vue/src/shared/input/line/` | caution | 37 | 97 | napi-rs | Callback-shaped APIs (1); Number semantics (2) |
| 4 | `packages/vue/src/shared/input/resize/` | ready | 256 | 97 | napi-rs | Insertion-ordered maps and object keys (1) |
| 4 | `packages/vue/src/shared/input/select/` | caution | 270 | 96 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 4 | `packages/vue/src/canvas/links/` | keep | 65 | 95 | keep | Callback-shaped APIs (1) |
| 4 | `packages/vue/src/canvas/statuses/` | keep | 43 | 94 | keep | Callback-shaped APIs (2) |
| 4 | `packages/vue/src/editor/context/` | keep | 17 | 92 | keep | Reflection and prototypes (1); Exceptions (1) |
| 4 | `packages/vue/src/shared/input/connector/` | caution | 170 | 91 | napi-rs | Callback-shaped APIs (3); Insertion-ordered maps and object keys (1) |
| 4 | `packages/vue/src/canvas/eyedropper/` | keep | 133 | 90 | keep | Async and promises (2); Callback-shaped APIs (2) |
| 4 | `packages/vue/src/shared/input/sticky/` | keep | 206 | 89 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 4 | `packages/vue/src/shared/input/auto-layout/` | caution | 457 | 84 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 4 | `packages/vue/src/shared/input/vector/` | ready | 799 | 60 | napi-rs | Insertion-ordered maps and object keys (46); Callback-shaped APIs (20) |
| 4 | `packages/vue/src/canvas/surface/shader/` | keep | 888 | 36 | keep | Callback-shaped APIs (34); Async and promises (28) |
| 4 | `packages/vue/src/shared/input/` | keep | 2502 | 0 | keep | String offsets and slicing (5); Callback-shaped APIs (64) |
| 5 | `packages/vue/src/canvas/pencil/` | caution | 23 | 100 | napi-rs | Callback-shaped APIs (1) |
| 5 | `packages/vue/src/canvas/scale/` | ready | 130 | 100 | napi-rs | Callback-shaped APIs (2); Number semantics (1) |
| 5 | `packages/vue/src/canvas/zoom/` | ready | 59 | 100 | napi-rs | - |
| 5 | `packages/vue/src/controls/prop-scrub/` | caution | 40 | 100 | napi-rs | Callback-shaped APIs (1) |
| 5 | `packages/vue/src/canvas/auto-layout/` | keep | 73 | 99 | keep | Callback-shaped APIs (1) |
| 5 | `packages/vue/src/controls/document-colors/` | keep | 22 | 99 | keep | - |
| 5 | `packages/vue/src/canvas/transform/` | caution | 184 | 98 | napi-rs | Callback-shaped APIs (2); Number semantics (3) |
| 5 | `packages/vue/src/editor/events/` | keep | 10 | 98 | keep | - |
| 5 | `packages/vue/src/canvas/pen/` | keep | 207 | 97 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 5 | `packages/vue/src/canvas/guides/` | keep | 205 | 95 | keep | Callback-shaped APIs (3); Dynamic typing (1) |
| 5 | `packages/vue/src/primitives/Toolbar/` | keep | 130 | 95 | keep | Callback-shaped APIs (3); Insertion-ordered maps and object keys (1) |
| 5 | `packages/vue/src/canvas/drop/` | keep | 94 | 93 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 5 | `packages/vue/src/internal/scene-computed/` | keep | 12 | 93 | keep | Callback-shaped APIs (1) |
| 5 | `packages/vue/src/canvas/vector-input/` | keep | 259 | 90 | keep | Callback-shaped APIs (9); Number semantics (5) |
| 5 | `packages/vue/src/controls/okhcl/` | keep | 150 | 90 | keep | Callback-shaped APIs (2); Insertion-ordered maps and object keys (1) |
| 5 | `packages/vue/src/shared/input/move/` | caution | 419 | 90 | napi-rs | Insertion-ordered maps and object keys (5); Number semantics (3) |
| 5 | `packages/vue/src/index.ts` | ready | 1 | 89 | napi-rs | - |
| 5 | `packages/vue/src/shared/input/pan/` | keep | 153 | 87 | keep | Callback-shaped APIs (6); Number semantics (1) |
| 5 | `packages/vue/src/canvas/islands/controls/` | keep | 352 | 84 | keep | Callback-shaped APIs (4); Exceptions (1) |
| 5 | `packages/vue/src/canvas/islands/` | keep | 321 | 78 | keep | Insertion-ordered maps and object keys (11); Async and promises (2) |
| 5 | `packages/vue/src/controls/shader/` | caution | 894 | 45 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 5 | `packages/vue/src/primitives/LayerTree/` | keep | 732 | 35 | keep | String offsets and slicing (5); Insertion-ordered maps and object keys (16) |
| 5 | `packages/vue/src/canvas/surface/` | keep | 1050 | 30 | keep | String offsets and slicing (1); Callback-shaped APIs (50) |
| 6 | `packages/vue/src/controls/selection-colors/` | keep | 44 | 100 | keep | - |
| 6 | `packages/vue/src/document/export/` | keep | 240 | 100 | keep | Callback-shaped APIs (1) |
| 6 | `packages/vue/src/variables/` | keep | 172 | 100 | keep | Callback-shaped APIs (1) |
| 6 | `packages/vue/src/canvas/tools/` | keep | 134 | 99 | keep | Callback-shaped APIs (7) |
| 6 | `packages/vue/src/controls/variants/` | keep | 124 | 96 | keep | Insertion-ordered maps and object keys (1) |
| 6 | `packages/vue/src/controls/slots/` | ready | 235 | 94 | napi-rs | Intl and locale-aware strings (1); Insertion-ordered maps and object keys (2) |
| 6 | `packages/vue/src/canvas/pointer/` | keep | 176 | 93 | keep | Callback-shaped APIs (4) |
| 6 | `packages/vue/src/primitives/PageList/` | keep | 75 | 93 | keep | Regex features the `regex` crate lacks (1) |
| 6 | `packages/vue/src/controls/variable-binding/` | keep | 58 | 91 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 6 | `packages/vue/src/editor/selection-state/` | keep | 132 | 84 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 6 | `packages/vue/src/controls/binding-provider/` | keep | 435 | 54 | keep | String offsets and slicing (1); Callback-shaped APIs (24) |
| 6 | `packages/vue/src/canvas/text-edit/` | keep | 953 | 46 | keep | String offsets and slicing (2); Callback-shaped APIs (39) |
| 7 | `packages/vue/src/controls/connector/` | keep | 72 | 100 | keep | - |
| 7 | `packages/vue/src/controls/mask/` | keep | 17 | 100 | keep | - |
| 7 | `packages/vue/src/controls/number-variable-binding/` | ready | 72 | 100 | napi-rs | - |
| 7 | `packages/vue/src/controls/sticky/` | keep | 63 | 100 | keep | - |
| 7 | `packages/vue/src/editor/selection-capabilities/` | keep | 120 | 100 | keep | Dynamic typing (2) |
| 7 | `packages/vue/src/controls/color-variable-binding/` | ready | 59 | 99 | napi-rs | Insertion-ordered maps and object keys (1) |
| 7 | `packages/vue/src/controls/shape-with-text/` | keep | 103 | 98 | keep | - |
| 7 | `packages/vue/src/controls/behaviour/` | ready | 236 | 90 | napi-rs | Insertion-ordered maps and object keys (3); Callback-shaped APIs (1) |
| 7 | `packages/vue/src/controls/layout/` | keep | 503 | 90 | keep | Dynamic typing (1); Insertion-ordered maps and object keys (1) |
| 7 | `packages/vue/src/controls/node-props/` | keep | 223 | 78 | keep | Dynamic typing (5); Insertion-ordered maps and object keys (3) |
| 7 | `packages/vue/src/canvas/` | keep | 576 | 65 | keep | Callback-shaped APIs (9); Insertion-ordered maps and object keys (3) |
| 7 | `packages/vue/src/controls/icon/` | keep | 241 | 64 | keep | String offsets and slicing (5); Async and promises (16) |
| 7 | `packages/vue/src/primitives/BindableValue/` | keep | 415 | 36 | keep | Async and promises (18); Callback-shaped APIs (13) |
| 8 | `packages/vue/src/controls/constraints/` | keep | 105 | 100 | keep | Insertion-ordered maps and object keys (1) |
| 8 | `packages/vue/src/controls/fill/` | ready | 10 | 100 | napi-rs | - |
| 8 | `packages/vue/src/controls/position/` | keep | 117 | 100 | keep | - |
| 8 | `packages/vue/src/controls/selection-layout/` | keep | 110 | 100 | keep | Insertion-ordered maps and object keys (1) |
| 8 | `packages/vue/src/controls/shared-style/` | keep | 110 | 100 | keep | Callback-shaped APIs (1) |
| 8 | `packages/vue/src/controls/variable-modes/` | ready | 106 | 100 | napi-rs | - |
| 8 | `packages/vue/example/src/` | keep | 29 | 99 | keep | - |
| 8 | `packages/vue/src/controls/property-list/` | keep | 186 | 98 | keep | - |
| 8 | `packages/vue/src/controls/stroke/` | keep | 316 | 93 | keep | Callback-shaped APIs (6); Insertion-ordered maps and object keys (1) |
| 8 | `packages/vue/src/primitives/LayoutControls/` | keep | 91 | 89 | keep | Reflection and prototypes (1); Callback-shaped APIs (1) |
| 8 | `packages/vue/src/controls/effects/` | keep | 240 | 87 | keep | Callback-shaped APIs (4); Insertion-ordered maps and object keys (2) |
| 8 | `packages/vue/src/controls/appearance/` | keep | 436 | 84 | keep | Insertion-ordered maps and object keys (7); Dynamic typing (1) |
| 8 | `packages/vue/src/controls/component-props/` | keep | 474 | 81 | keep | Intl and locale-aware strings (1); Insertion-ordered maps and object keys (7) |
| 8 | `packages/vue/src/primitives/Fill/` | keep | 266 | 79 | keep | Async and promises (10); Callback-shaped APIs (7) |
| 8 | `packages/vue/src/controls/typography/` | keep | 768 | 46 | keep | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 8 | `packages/vue/src/editor/commands/` | keep | 1070 | 40 | keep | String offsets and slicing (2); Callback-shaped APIs (7) |
| 8 | `packages/vue/src/primitives/NumberField/` | keep | 617 | 38 | keep | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 9 | `packages/vue/src/primitives/PositionControls/` | keep | 34 | 100 | keep | - |
| 9 | `packages/vue/src/primitives/TypographyControls/` | keep | 40 | 100 | keep | - |
| 9 | `packages/vue/src/primitives/ConstraintsControl/` | keep | 42 | 96 | keep | Callback-shaped APIs (5) |
| 9 | `packages/vue/src/primitives/AppearanceControls/` | keep | 60 | 94 | keep | Callback-shaped APIs (10) |
| 9 | `packages/vue/src/editor/menu-model/` | keep | 282 | 87 | keep | Callback-shaped APIs (2) |

### 18. @pairdraw/web-capture (`packages/web-capture`, portable, 9 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/web-capture/src/record.ts` | ready | 6 | 99 | wasm-bindgen | - |
| 0 | `packages/web-capture/src/types.ts` | ready | 19 | 96 | wasm-bindgen | - |
| 0 | `packages/web-capture/src/limits.ts` | ready | 8 | 95 | wasm-bindgen | - |
| 0 | `packages/web-capture/src/urls.ts` | ready | 21 | 89 | wasm-bindgen | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (2) |
| 1 | `packages/web-capture/src/schema.ts` | ready | 57 | 98 | wasm-bindgen | - |
| 1 | `packages/web-capture/src/sanitize.ts` | caution | 98 | 96 | wasm-bindgen | Insertion-ordered maps and object keys (3) |
| 1 | `packages/web-capture/src/styles.ts` | ready | 157 | 90 | wasm-bindgen | Insertion-ordered maps and object keys (5) |
| 2 | `packages/web-capture/src/format.ts` | ready | 9 | 95 | wasm-bindgen | - |
| 3 | `packages/web-capture/src/design-document.ts` | caution | 298 | 89 | wasm-bindgen | Insertion-ordered maps and object keys (2); Number semantics (2) |
| 3 | `packages/web-capture/src/parse.ts` | caution | 179 | 77 | wasm-bindgen | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 4 | `packages/web-capture/src/html.ts` | caution | 81 | 90 | wasm-bindgen | Insertion-ordered maps and object keys (4) |
| 5 | `packages/web-capture/src/clipboard.ts` | ready | 61 | 80 | wasm-bindgen | String offsets and slicing (3); URL and encoding APIs (1) |
| 6 | `packages/web-capture/src/index.ts` | ready | 41 | 100 | wasm-bindgen | - |
| 6 | `packages/web-capture/src/capturer/` | caution | 729 | 32 | wasm-bindgen | String offsets and slicing (4); Regex features the `regex` crate lacks (2) |

### 19. @pairdraw/i18n-tools (`tools/checks/i18n`, node, 1 test file)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/i18n/src/quality.ts` | ready | 14 | 100 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (1) |
| 2 | `tools/checks/i18n/src/check-locales.ts` | ready | 198 | 69 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |

### 20. @pairdraw/secret-scan-tools (`tools/checks/secret-scan`, node, 1 test file)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/secret-scan/src/scan.ts` | ready | 25 | 100 | napi-rs | Callback-shaped APIs (1) |
| 1 | `tools/checks/secret-scan/src/index.ts` | ready | 16 | 100 | napi-rs | Dynamic typing (1); Exceptions (2) |

### 21. @pairdraw/test-types-tools (`tools/checks/test-types`, node, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/test-types/src/index.ts` | ready | 49 | 76 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |

### 22. @pairdraw/type-shapes-tools (`tools/checks/type-shapes`, node, 1 test file)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/type-shapes/src/files.ts` | ready | 26 | 100 | napi-rs | Insertion-ordered maps and object keys (2); Async and promises (1) |
| 1 | `tools/checks/type-shapes/src/index.ts` | ready | 93 | 92 | napi-rs | Insertion-ordered maps and object keys (3); Async and promises (2) |

### 23. @pairdraw/pr-review-guidance-tools (`tools/ci/pr-review-guidance`, node, 1 test file)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/ci/pr-review-guidance/src/index.ts` | ready | 191 | 81 | napi-rs | Regex features the `regex` crate lacks (2); Async and promises (8) |

### 24. @pairdraw/navigation-benchmark-tools (`tools/dev/navigation-benchmark`, node, 3 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/dev/navigation-benchmark/src/scenario.ts` | caution | 62 | 95 | napi-rs | Async and promises (4); Exceptions (1) |
| 0 | `tools/dev/navigation-benchmark/src/chromium-trace.ts` | caution | 50 | 92 | napi-rs | Async and promises (9); Callback-shaped APIs (1) |
| 2 | `tools/dev/navigation-benchmark/src/types.ts` | ready | 52 | 100 | napi-rs | - |
| 3 | `tools/dev/navigation-benchmark/src/compare.ts` | ready | 91 | 100 | napi-rs | Async and promises (2) |
| 3 | `tools/dev/navigation-benchmark/src/recording.ts` | ready | 50 | 100 | napi-rs | Async and promises (2); Exceptions (1) |
| 3 | `tools/dev/navigation-benchmark/src/metrics.ts` | ready | 176 | 96 | napi-rs | String offsets and slicing (2); Number semantics (3) |
| 3 | `tools/dev/navigation-benchmark/src/replay.ts` | caution | 76 | 88 | napi-rs | Async and promises (17); Clock and random numbers (4) |
| 4 | `tools/dev/navigation-benchmark/src/cli.ts` | ready | 202 | 67 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |

### 25. @pairdraw/visual-oracles-tools (`tools/generate/visual-oracles`, node, 5 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/visual-oracles/src/commands/` | ready | 64 | 100 | napi-rs | Async and promises (2); Exceptions (1) |
| 0 | `tools/generate/visual-oracles/src/image/` | ready | 5 | 100 | napi-rs | - |
| 0 | `tools/generate/visual-oracles/src/document/` | ready | 224 | 83 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (3) |
| 1 | `tools/generate/visual-oracles/src/cli.ts` | ready | 38 | 100 | napi-rs | Async and promises (1) |
| 3 | `tools/generate/visual-oracles/src/document/capture/` | ready | 89 | 97 | napi-rs | Insertion-ordered maps and object keys (1); Number semantics (2) |
| 3 | `tools/generate/visual-oracles/src/operations/` | caution | 957 | 30 | napi-rs | String offsets and slicing (8); Async and promises (63) |
| 9 | `tools/generate/visual-oracles/src/operations/compare/` | caution | 815 | 21 | napi-rs | Intl and locale-aware strings (4); String offsets and slicing (1) |

### 26. @pairdraw/package-artifacts-tools (`tools/release/package-artifacts`, node, 27 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/release/package-artifacts/src/json.ts` | ready | 17 | 97 | napi-rs | Exceptions (3); JSON round-trips (1) |
| 0 | `tools/release/package-artifacts/src/process.ts` | caution | 61 | 88 | napi-rs | Async and promises (2); Class inheritance (1) |
| 1 | `tools/release/package-artifacts/src/npm/` | ready | 56 | 97 | napi-rs | Exceptions (5); JSON round-trips (2) |
| 1 | `tools/release/package-artifacts/src/manifest/` | ready | 197 | 62 | napi-rs | Regex features the `regex` crate lacks (3); String offsets and slicing (1) |
| 2 | `tools/release/package-artifacts/src/workspace/` | ready | 96 | 80 | napi-rs | Insertion-ordered maps and object keys (7); Async and promises (7) |
| 2 | `tools/release/package-artifacts/src/tarball.ts` | ready | 96 | 73 | napi-rs | String offsets and slicing (1); Regexes built at runtime (1) |
| 3 | `tools/release/package-artifacts/src/build.ts` | caution | 62 | 88 | napi-rs | Async and promises (8); Callback-shaped APIs (1) |
| 3 | `tools/release/package-artifacts/src/publish/` | ready | 139 | 71 | napi-rs | Regex features the `regex` crate lacks (1); Async and promises (15) |
| 4 | `tools/release/package-artifacts/src/index.ts` | ready | 12 | 100 | napi-rs | - |

### 27. @pairdraw/architecture-tools (`tools/checks/architecture`, node, 9 test files, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/architecture/src/steiger-rules/` | caution | 1013 | 37 | napi-rs | String offsets and slicing (11); Regex features the `regex` crate lacks (6) |

### 28. @pairdraw/cloud-off-tools (`tools/checks/cloud-off`, node, 1 test file, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/cloud-off/src/modules.ts` | caution | 28 | 100 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 1 | `tools/checks/cloud-off/src/index.ts` | blocked | 33 | 83 | napi-rs | Async and promises (2); State outside the arguments (globals, environment) (2) |

### 29. @pairdraw/docs-tools (`tools/checks/docs`, node, 6 test files, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/docs/src/guides.ts` | ready | 48 | 93 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `tools/checks/docs/src/integrity.ts` | ready | 244 | 71 | napi-rs | Regex features the `regex` crate lacks (2); Insertion-ordered maps and object keys (18) |
| 1 | `tools/checks/docs/src/check.ts` | ready | 89 | 91 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (1) |

### 30. @pairdraw/lint-tools (`tools/checks/lint`, node, 21 test files, uses @pairdraw/scene-graph, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/lint/src/support/` | ready | 364 | 73 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (10) |
| 0 | `tools/checks/lint/src/rules/vue/` | ready | 730 | 61 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `tools/checks/lint/src/rules/quality/` | caution | 1293 | 22 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (4) |
| 0 | `tools/checks/lint/src/rules/` | caution | 1639 | 19 | napi-rs | String offsets and slicing (10); Regex features the `regex` crate lacks (3) |
| 1 | `tools/checks/lint/src/plugin.ts` | ready | 499 | 84 | napi-rs | Insertion-ordered maps and object keys (6) |

### 31. @pairdraw/package-quality-tools (`tools/checks/package-quality`, node, 6 test files, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/package-quality/src/packages.ts` | ready | 4 | 99 | napi-rs | Async and promises (2) |
| 0 | `tools/checks/package-quality/src/timing.ts` | caution | 19 | 91 | napi-rs | Async and promises (2); Callback-shaped APIs (2) |
| 1 | `tools/checks/package-quality/src/checks/` | ready | 224 | 70 | napi-rs | String offsets and slicing (1); Async and promises (25) |
| 2 | `tools/checks/package-quality/src/smoke/` | caution | 546 | 68 | napi-rs | Async and promises (61); Insertion-ordered maps and object keys (3) |
| 3 | `tools/checks/package-quality/src/commands.ts` | ready | 44 | 87 | napi-rs | Async and promises (16); State outside the arguments (globals, environment) (3) |
| 4 | `tools/checks/package-quality/src/cli.ts` | ready | 12 | 100 | napi-rs | Async and promises (1) |

### 32. @pairdraw/ci-policy-tools (`tools/ci/policy`, node, 5 test files, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/ci/policy/src/policy.ts` | ready | 82 | 91 | napi-rs | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (2) |
| 0 | `tools/ci/policy/src/cloud-inputs.ts` | ready | 61 | 89 | napi-rs | Async and promises (9); Insertion-ordered maps and object keys (3) |
| 0 | `tools/ci/policy/src/commit-attribution.ts` | ready | 29 | 88 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 0 | `tools/ci/policy/src/verified-tree/` | ready | 99 | 73 | napi-rs | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 1 | `tools/ci/policy/src/gate.ts` | ready | 8 | 100 | napi-rs | State outside the arguments (globals, environment) (1); Exceptions (1) |
| 1 | `tools/ci/policy/src/classify.ts` | ready | 48 | 90 | napi-rs | Async and promises (6); State outside the arguments (globals, environment) (6) |

### 33. @pairdraw/cloud-tools (`tools/dev/cloud`, node, 1 test file, uses @pairdraw/cloud, @pairdraw/scene-graph, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 3 | `tools/dev/cloud/src/config.ts` | ready | 86 | 100 | napi-rs | - |
| 4 | `tools/dev/cloud/src/index.ts` | ready | 163 | 74 | napi-rs | String offsets and slicing (3); Async and promises (32) |

### 34. @pairdraw/unit-tests-tools (`tools/dev/unit-tests`, node, 1 test file, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/dev/unit-tests/src/shards.ts` | ready | 119 | 93 | napi-rs | Async and promises (13); Insertion-ordered maps and object keys (3) |
| 1 | `tools/dev/unit-tests/src/run.ts` | ready | 46 | 82 | napi-rs | String offsets and slicing (4); Async and promises (7) |

### 35. @pairdraw/test-homes-tools (`tools/checks/test-homes`, node, 1 test file, uses @pairdraw/unit-tests-tools, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/checks/test-homes/src/homes.ts` | ready | 66 | 97 | napi-rs | Insertion-ordered maps and object keys (5); Async and promises (4) |
| 1 | `tools/checks/test-homes/src/index.ts` | ready | 21 | 97 | napi-rs | Async and promises (4); State outside the arguments (globals, environment) (1) |

### 36. @pairdraw/authoring-reference-tools (`tools/generate/authoring-reference`, node, 1 test file, uses @pairdraw/design-jsx, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/authoring-reference/src/generate.ts` | ready | 3 | 99 | napi-rs | Async and promises (2); State outside the arguments (globals, environment) (1) |
| 0 | `tools/generate/authoring-reference/src/check.ts` | ready | 12 | 94 | napi-rs | Async and promises (2); State outside the arguments (globals, environment) (1) |
| 9 | `tools/generate/authoring-reference/src/artifacts.ts` | caution | 27 | 92 | napi-rs | Async and promises (5); Insertion-ordered maps and object keys (2) |

### 37. @pairdraw/brand-tools (`tools/generate/brand`, node, 2 test files, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/brand/src/config.ts` | ready | 87 | 88 | napi-rs | Async and promises (1) |
| 1 | `tools/generate/brand/src/artwork.ts` | ready | 66 | 84 | napi-rs | Async and promises (4); Insertion-ordered maps and object keys (1) |
| 2 | `tools/generate/brand/src/web.ts` | caution | 56 | 82 | napi-rs | Async and promises (6); Insertion-ordered maps and object keys (2) |
| 3 | `tools/generate/brand/src/cache.ts` | ready | 105 | 83 | napi-rs | Async and promises (23); Dynamic typing (1) |
| 3 | `tools/generate/brand/src/validate.ts` | ready | 118 | 78 | napi-rs | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |
| 4 | `tools/generate/brand/src/desktop.ts` | ready | 62 | 80 | napi-rs | String offsets and slicing (1); Async and promises (9) |
| 5 | `tools/generate/brand/src/check.ts` | ready | 26 | 97 | napi-rs | Async and promises (4) |
| 5 | `tools/generate/brand/src/generate.ts` | ready | 36 | 89 | napi-rs | Async and promises (11); Exceptions (1) |
| 6 | `tools/generate/brand/src/cli.ts` | ready | 16 | 95 | napi-rs | String offsets and slicing (1); Async and promises (2) |

### 38. @pairdraw/builtin-skills-tools (`tools/generate/builtin-skills`, node, 1 test file, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/builtin-skills/src/check.ts` | ready | 11 | 100 | napi-rs | Async and promises (1); State outside the arguments (globals, environment) (1) |
| 0 | `tools/generate/builtin-skills/src/generate.ts` | ready | 4 | 100 | napi-rs | Async and promises (1); State outside the arguments (globals, environment) (1) |
| 0 | `tools/generate/builtin-skills/src/skills.ts` | ready | 142 | 87 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (3) |

### 39. @pairdraw/demo-tools (`tools/generate/demo`, node, 1 test file, uses @pairdraw/core, @pairdraw/design-jsx, @pairdraw/scene-graph, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/demo/src/ensure.ts` | ready | 79 | 82 | napi-rs | Async and promises (20); Insertion-ordered maps and object keys (1) |
| 1 | `tools/generate/demo/src/cli.ts` | ready | 2 | 100 | napi-rs | Async and promises (1) |
| 3 | `tools/generate/demo/src/shaders/` | caution | 143 | 66 | napi-rs | Async and promises (15); Reflection and prototypes (2) |
| 9 | `tools/generate/demo/src/document/` | keep | 545 | 64 | keep | String offsets and slicing (1); Async and promises (8) |
| 10 | `tools/generate/demo/src/document/player/` | keep | 209 | 97 | keep | Number semantics (1) |
| 11 | `tools/generate/demo/src/document/chapters/` | ready | 692 | 64 | napi-rs | String offsets and slicing (1); Intl and locale-aware strings (1) |
| 12 | `tools/generate/demo/src/build.ts` | ready | 81 | 88 | napi-rs | Async and promises (22); Callback-shaped APIs (1) |
| 13 | `tools/generate/demo/src/write.ts` | ready | 9 | 94 | napi-rs | String offsets and slicing (1); Async and promises (4) |

### 40. @pairdraw/emoji-metrics-tools (`tools/generate/emoji-metrics`, node, 1 test file, uses @pairdraw/core, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/emoji-metrics/src/cmap.ts` | ready | 94 | 95 | napi-rs | Insertion-ordered maps and object keys (2); Number semantics (3) |
| 0 | `tools/generate/emoji-metrics/src/sfnt.ts` | ready | 54 | 91 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 3 | `tools/generate/emoji-metrics/src/keycap.ts` | ready | 41 | 94 | napi-rs | Exceptions (1); Number semantics (1) |
| 4 | `tools/generate/emoji-metrics/src/metrics.ts` | ready | 101 | 92 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 5 | `tools/generate/emoji-metrics/src/generate.ts` | ready | 37 | 95 | napi-rs | Async and promises (10); Exceptions (2) |

### 41. @pairdraw/landing-posters-tools (`tools/generate/landing-posters`, node, 3 test files, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/landing-posters/src/targets.ts` | ready | 36 | 94 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `tools/generate/landing-posters/src/fingerprint.ts` | ready | 48 | 91 | napi-rs | String offsets and slicing (1); Async and promises (6) |
| 0 | `tools/generate/landing-posters/src/generate.ts` | ready | 70 | 88 | napi-rs | String offsets and slicing (1); Async and promises (19) |
| 0 | `tools/generate/landing-posters/src/capture.ts` | caution | 107 | 85 | napi-rs | Async and promises (22); URL and encoding APIs (1) |

### 42. @pairdraw/mermaid-sources-tools (`tools/generate/mermaid-sources`, node, 3 test files, uses @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/generate/mermaid-sources/src/sources.ts` | ready | 46 | 100 | napi-rs | - |
| 0 | `tools/generate/mermaid-sources/src/extract.ts` | ready | 26 | 97 | napi-rs | String offsets and slicing (1); Exceptions (1) |
| 0 | `tools/generate/mermaid-sources/src/checksums.ts` | ready | 12 | 96 | napi-rs | Intl and locale-aware strings (1); Insertion-ordered maps and object keys (1) |
| 0 | `tools/generate/mermaid-sources/src/releases.ts` | ready | 39 | 85 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 1 | `tools/generate/mermaid-sources/src/jison.ts` | ready | 14 | 98 | napi-rs | - |
| 2 | `tools/generate/mermaid-sources/src/generate.ts` | ready | 106 | 88 | napi-rs | Async and promises (17); Insertion-ordered maps and object keys (2) |

### 43. @pairdraw/tauri-menu-tools (`tools/generate/tauri-menu`, node, 2 test files, uses @pairdraw/vue, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 12 | `tools/generate/tauri-menu/src/menu.ts` | caution | 69 | 99 | napi-rs | Dynamic typing (1); Insertion-ordered maps and object keys (1) |
| 13 | `tools/generate/tauri-menu/src/generate.ts` | ready | 7 | 100 | napi-rs | Insertion-ordered maps and object keys (1) |

### 44. @pairdraw/release-packages-tools (`tools/release/release-packages`, node, 17 test files, uses @pairdraw/package-quality-tools, @pairdraw/package-artifacts-tools)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `tools/release/release-packages/src/version.ts` | ready | 13 | 90 | napi-rs | Regexes built at runtime (3); String offsets and slicing (1) |
| 0 | `tools/release/release-packages/src/changelog/` | caution | 403 | 34 | napi-rs | String offsets and slicing (10); Regex features the `regex` crate lacks (5) |
| 0 | `tools/release/release-packages/src/native/` | caution | 793 | 23 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (3) |
| 1 | `tools/release/release-packages/src/release-notes.ts` | ready | 20 | 89 | napi-rs | String offsets and slicing (1); Async and promises (2) |
| 1 | `tools/release/release-packages/src/workflow.ts` | ready | 223 | 75 | napi-rs | Async and promises (27); Callback-shaped APIs (5) |
| 2 | `tools/release/release-packages/src/extract-release-notes.ts` | ready | 9 | 96 | napi-rs | String offsets and slicing (1); Async and promises (2) |
| 2 | `tools/release/release-packages/src/cli.ts` | ready | 37 | 94 | napi-rs | Async and promises (4); Callback-shaped APIs (1) |

### 45. @pairdraw/vite-config (`vite`, node, 1 test file, uses @pairdraw/core)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `vite/cloud-site.ts` | caution | 17 | 100 | napi-rs | - |
| 0 | `vite/empty-node-module.ts` | ready | 1 | 100 | napi-rs | - |
| 0 | `vite/import-path-transform.ts` | ready | 10 | 100 | napi-rs | - |
| 0 | `vite/node-process.ts` | ready | 2 | 100 | napi-rs | - |
| 0 | `vite/raw-markdown.ts` | caution | 12 | 100 | napi-rs | JSON round-trips (1) |
| 0 | `vite/pwa/` | ready | 42 | 99 | napi-rs | - |
| 0 | `vite/aliases.ts` | ready | 109 | 98 | napi-rs | - |
| 0 | `vite/server.ts` | blocked | 44 | 95 | napi-rs | URL and encoding APIs (1) |
| 0 | `vite/icons.ts` | ready | 13 | 93 | napi-rs | Async and promises (2); URL and encoding APIs (1) |
| 0 | `vite/boot-splash/` | blocked | 119 | 75 | napi-rs | String offsets and slicing (1); Async and promises (8) |
| 4 | `vite/inline-script.ts` | blocked | 41 | 81 | napi-rs | Async and promises (2); Dynamic typing (1) |
| 5 | `vite/app-source.ts` | caution | 71 | 79 | napi-rs | String offsets and slicing (1); Async and promises (4) |
| 12 | `vite/automation.ts` | ready | 47 | 100 | napi-rs | State outside the arguments (globals, environment) (6); URL and encoding APIs (1) |

### 46. pairdraw-app (`.`, node, 1634 test files, uses @pairdraw/cli, @pairdraw/cloud, @pairdraw/core, @pairdraw/design-jsx, @pairdraw/dom-css, @pairdraw/fig, @pairdraw/harness, @pairdraw/kiwi, @pairdraw/mcp, @pairdraw/mermaid, @pairdraw/pen, @pairdraw/scene-graph, @pairdraw/vue, @pairdraw/web-capture, @pairdraw/brand-tools, @pairdraw/demo-tools, @pairdraw/vite-config)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `public/oauth/` | ready | 11 | 100 | napi-rs | - |
| 0 | `src/app/ai/skills/builtin-loaders/brand/` | ready | 46 | 100 | napi-rs | - |
| 0 | `src/app/ai/skills/builtin-loaders/break-ui/` | ready | 8 | 100 | napi-rs | - |
| 0 | `src/app/ai/skills/builtin-loaders/design-system/` | ready | 30 | 100 | napi-rs | - |
| 0 | `src/app/ai/skills/builtin-loaders/emil-design-eng/` | ready | 18 | 100 | napi-rs | - |
| 0 | `src/app/ai/skills/builtin-loaders/frontend-design/` | ready | 14 | 100 | napi-rs | - |
| 0 | `src/app/ai/skills/builtin-loaders/learn-taste/` | ready | 6 | 100 | napi-rs | - |
| 0 | `src/app/ai/skills/builtin-loaders/mobile-native/` | ready | 6 | 100 | napi-rs | - |
| 0 | `src/app/libraries/publish/` | keep | 5 | 100 | keep | - |
| 0 | `src/app/shell/markdown/` | ready | 27 | 100 | napi-rs | URL and encoding APIs (1) |
| 0 | `src/theme/binding/` | ready | 49 | 100 | napi-rs | - |
| 0 | `src/theme/canvas/` | ready | 33 | 100 | napi-rs | - |
| 0 | `src/theme/collaboration/avatar/` | ready | 49 | 100 | napi-rs | - |
| 0 | `src/theme/date/` | ready | 23 | 100 | napi-rs | - |
| 0 | `src/theme/editor/` | ready | 30 | 100 | napi-rs | - |
| 0 | `src/theme/embed/` | ready | 13 | 100 | napi-rs | - |
| 0 | `src/theme/list/` | ready | 33 | 100 | napi-rs | - |
| 0 | `src/theme/markdown/` | ready | 7 | 100 | napi-rs | - |
| 0 | `src/theme/settings/toolbar/` | ready | 30 | 100 | napi-rs | - |
| 0 | `src/theme/shader-mode/` | ready | 36 | 100 | napi-rs | - |
| 0 | `src/theme/slides/` | ready | 62 | 100 | napi-rs | - |
| 0 | `src/theme/table/` | ready | 18 | 100 | napi-rs | - |
| 0 | `src/theme/tabs/` | ready | 22 | 100 | napi-rs | - |
| 0 | `src/theme/toggle/` | ready | 31 | 100 | napi-rs | - |
| 0 | `src/theme/variables/` | ready | 120 | 100 | napi-rs | - |
| 0 | `wdio.conf.ts` | ready | 41 | 100 | napi-rs | State outside the arguments (globals, environment) (1) |
| 0 | `src/app/automation/tool-access/` | ready | 3 | 99 | napi-rs | - |
| 0 | `src/theme/figjam/` | ready | 29 | 99 | napi-rs | - |
| 0 | `src/components/ui/direction/` | keep | 1 | 98 | keep | - |
| 0 | `src/theme/panel/` | ready | 105 | 98 | napi-rs | - |
| 0 | `src/theme/cloud-portal/` | ready | 115 | 97 | napi-rs | - |
| 0 | `src/theme/paint/` | ready | 29 | 97 | napi-rs | - |
| 0 | `src/app/http/` | ready | 1 | 96 | napi-rs | Callback-shaped APIs (1) |
| 0 | `src/app/shell/wheel/` | caution | 60 | 96 | napi-rs | Generators (2); Insertion-ordered maps and object keys (1) |
| 0 | `src/components/chat/transcript/` | keep | 92 | 96 | keep | - |
| 0 | `src/app/editor/` | ready | 212 | 95 | napi-rs | Insertion-ordered maps and object keys (1) |
| 0 | `src/theme/button/` | ready | 139 | 95 | napi-rs | - |
| 0 | `src/components/navigation/` | ready | 33 | 94 | napi-rs | Async and promises (5) |
| 0 | `src/theme/motion/` | caution | 37 | 94 | napi-rs | - |
| 0 | `src/theme/panel/field/` | ready | 22 | 93 | napi-rs | - |
| 0 | `src/app/settings/navigation/` | keep | 86 | 92 | keep | Callback-shaped APIs (4); Reflection and prototypes (1) |
| 0 | `src/sw.ts` | ready | 18 | 92 | napi-rs | - |
| 0 | `src/theme/collapsible/` | ready | 16 | 92 | napi-rs | - |
| 0 | `src/components/ui/drop/` | keep | 58 | 91 | keep | Callback-shaped APIs (3) |
| 0 | `src/components/ui/` | ready | 3 | 89 | napi-rs | - |
| 0 | `src/theme/cloud/` | ready | 185 | 87 | napi-rs | - |
| 0 | `src/app/document/` | caution | 90 | 86 | napi-rs | Callback-shaped APIs (6); Dynamic typing (1) |
| 0 | `src/app/settings/validation/` | keep | 70 | 86 | keep | Insertion-ordered maps and object keys (4); Async and promises (2) |
| 0 | `src/app/shell/support/boot/` | keep | 87 | 83 | keep | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 0 | `knip.ts` | ready | 190 | 80 | napi-rs | String offsets and slicing (5); Regex features the `regex` crate lacks (1) |
| 0 | `src/theme/code/` | ready | 224 | 80 | napi-rs | - |
| 0 | `src/app/collab/tree/` | ready | 235 | 79 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (16) |
| 0 | `src/app/storage/idb/` | caution | 113 | 71 | napi-rs | String offsets and slicing (1); Async and promises (10) |
| 0 | `src/theme/` | ready | 745 | 70 | napi-rs | - |
| 0 | `src/app/automation/mcp/clients/json/` | caution | 388 | 63 | napi-rs | String offsets and slicing (24); Regex features the `regex` crate lacks (3) |
| 0 | `src/app/ai/skills/builtin/design-system/scripts/` | ready | 372 | 57 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (6) |
| 0 | `src/app/ai/agents/acp/session/` | keep | 457 | 56 | keep | String offsets and slicing (5); Regex features the `regex` crate lacks (1) |
| 0 | `src/app/ai/skills/builtin/brand/scripts/` | caution | 1046 | 12 | napi-rs | Regex features the `regex` crate lacks (52); String offsets and slicing (17) |
| 0 | `desktop/src/system/` | caution | 2382 | 0 | napi-rs | String offsets and slicing (35); Regex features the `regex` crate lacks (9) |
| 1 | `src/components/properties/panel/` | keep | 10 | 100 | keep | - |
| 1 | `src/theme/chat/agent/` | ready | 50 | 100 | napi-rs | - |
| 1 | `src/theme/dialog/` | ready | 40 | 100 | napi-rs | - |
| 1 | `src/theme/settings/ai-setup/` | ready | 19 | 100 | napi-rs | - |
| 1 | `src/theme/mobile/` | ready | 54 | 98 | napi-rs | - |
| 1 | `src/theme/input/` | ready | 123 | 96 | napi-rs | - |
| 1 | `src/theme/collaboration/` | ready | 125 | 95 | napi-rs | - |
| 1 | `src/theme/feedback/` | ready | 189 | 95 | napi-rs | - |
| 1 | `src/theme/select/` | ready | 185 | 95 | napi-rs | - |
| 1 | `src/theme/settings/` | ready | 57 | 95 | napi-rs | - |
| 1 | `src/components/links/` | keep | 15 | 94 | keep | - |
| 1 | `src/app/document/autosave/` | caution | 81 | 92 | napi-rs | Async and promises (5); Callback-shaped APIs (4) |
| 1 | `src/app/shell/share/` | keep | 25 | 91 | keep | Async and promises (4); Exceptions (1) |
| 1 | `src/theme/home/` | ready | 164 | 88 | napi-rs | - |
| 1 | `src/components/cloud-portal/` | keep | 111 | 85 | keep | - |
| 1 | `src/components/ui/tabs/` | keep | 136 | 84 | keep | - |
| 1 | `src/components/ui/list/` | keep | 104 | 81 | keep | - |
| 1 | `src/theme/chat/` | ready | 470 | 81 | napi-rs | - |
| 1 | `src/components/ui/menu/` | keep | 132 | 74 | keep | - |
| 1 | `src/components/ui/overlay/` | keep | 216 | 64 | keep | Reflection and prototypes (1); Clock and random numbers (2) |
| 1 | `src/components/ui/toggle/` | keep | 135 | 64 | keep | Async and promises (11); Callback-shaped APIs (1) |
| 1 | `src/app/tauri/` | ready | 287 | 52 | napi-rs | Async and promises (26); Dynamic typing (6) |
| 2 | `lint/` | ready | 1 | 100 | napi-rs | - |
| 2 | `src/app/i18n/notifications/` | ready | 217 | 76 | napi-rs | Async and promises (2); Callback-shaped APIs (1) |
| 2 | `src/components/ui/button/` | keep | 240 | 75 | keep | - |
| 2 | `src/app/i18n/` | ready | 101 | 58 | napi-rs | Date parsing (6); Intl and locale-aware strings (4) |
| 3 | `src/app/ai/agents/` | ready | 16 | 100 | napi-rs | - |
| 3 | `src/app/editor/layout/` | ready | 19 | 100 | napi-rs | - |
| 3 | `src/app/editor/overrides/` | caution | 22 | 100 | napi-rs | Callback-shaped APIs (1) |
| 3 | `src/components/mobile-hud/` | keep | 35 | 98 | keep | - |
| 3 | `src/components/properties/layout/alignment/` | keep | 98 | 96 | keep | - |
| 3 | `src/app/ai/models/picker/` | caution | 34 | 94 | napi-rs | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 3 | `src/components/figjam/` | keep | 99 | 90 | keep | Callback-shaped APIs (2) |
| 3 | `src/constants.ts` | ready | 73 | 90 | napi-rs | URL and encoding APIs (1); Exceptions (1) |
| 3 | `src/components/ui/date/` | keep | 73 | 81 | keep | Async and promises (5) |
| 3 | `src/app/collab/shared-tree/` | ready | 403 | 80 | napi-rs | Insertion-ordered maps and object keys (16); Callback-shaped APIs (2) |
| 3 | `src/components/variables/formula-field/dialects/` | caution | 230 | 76 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 3 | `src/app/ai/chat/tool-calls/` | caution | 186 | 74 | napi-rs | String offsets and slicing (3); Regex features the `regex` crate lacks (3) |
| 3 | `src/components/ui/collapsible/` | keep | 83 | 71 | keep | Async and promises (5); Callback-shaped APIs (3) |
| 3 | `src/app/cache/` | ready | 145 | 64 | napi-rs | String offsets and slicing (1); Async and promises (27) |
| 3 | `src/components/ui/dialog/` | keep | 280 | 63 | keep | Async and promises (10) |
| 3 | `src/components/ui/feedback/` | keep | 600 | 55 | keep | Insertion-ordered maps and object keys (1); Number semantics (2) |
| 3 | `src/app/automation/mcp/clients/` | caution | 548 | 47 | napi-rs | String offsets and slicing (11); Regex features the `regex` crate lacks (5) |
| 3 | `src/components/ui/input/` | keep | 502 | 47 | keep | Async and promises (25); Callback-shaped APIs (3) |
| 3 | `src/app/shell/support/` | caution | 873 | 29 | napi-rs | Regex features the `regex` crate lacks (6); String offsets and slicing (2) |
| 3 | `src/components/ui/select/` | keep | 699 | 22 | keep | String offsets and slicing (2); Async and promises (29) |
| 4 | `src/app/editor/flash/` | caution | 50 | 100 | napi-rs | - |
| 4 | `src/app/editor/pen/` | ready | 122 | 100 | napi-rs | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 4 | `src/theme/clipboard/` | ready | 23 | 100 | napi-rs | - |
| 4 | `src/theme/document/` | ready | 8 | 100 | napi-rs | - |
| 4 | `src/components/properties/blend-mode/` | keep | 58 | 98 | keep | Callback-shaped APIs (2) |
| 4 | `src/app/automation/mcp/clients/settings/` | keep | 68 | 97 | keep | Async and promises (8); Callback-shaped APIs (1) |
| 4 | `src/app/editor/images/` | ready | 74 | 97 | napi-rs | Async and promises (3); Callback-shaped APIs (1) |
| 4 | `src/app/editor/panes/` | keep | 278 | 94 | keep | Insertion-ordered maps and object keys (3) |
| 4 | `src/components/brand/` | keep | 58 | 90 | keep | - |
| 4 | `src/components/settings/capability/` | keep | 228 | 77 | keep | Async and promises (8); Callback-shaped APIs (3) |
| 4 | `src/components/ui/table/` | keep | 232 | 69 | keep | Async and promises (3); Dynamic typing (2) |
| 4 | `src/app/cloud/servers/` | keep | 206 | 66 | keep | String offsets and slicing (1); Async and promises (6) |
| 4 | `src/app/editor/vector/` | ready | 890 | 63 | napi-rs | Insertion-ordered maps and object keys (45); Callback-shaped APIs (5) |
| 4 | `src/app/document/io/watch/` | keep | 238 | 61 | keep | Callback-shaped APIs (22); Async and promises (17) |
| 4 | `src/components/ui/panel/` | keep | 311 | 57 | keep | Callback-shaped APIs (10); Async and promises (4) |
| 5 | `src/components/canvas/labels/` | keep | 63 | 97 | keep | - |
| 5 | `src/components/properties/item-list/` | keep | 47 | 96 | keep | Callback-shaped APIs (3) |
| 6 | `src/components/icons/` | keep | 304 | 74 | keep | Insertion-ordered maps and object keys (6); Number semantics (2) |
| 7 | `src/components/properties/component-properties/variant/` | keep | 106 | 94 | keep | Callback-shaped APIs (4) |
| 7 | `src/components/shapes/` | keep | 144 | 83 | keep | Async and promises (13); Callback-shaped APIs (1) |
| 8 | `src/components/properties/connector/` | keep | 131 | 86 | keep | Async and promises (4) |
| 8 | `src/components/properties/shape-with-text/` | keep | 152 | 84 | keep | Async and promises (7) |
| 8 | `src/components/properties/sticky/` | keep | 144 | 83 | keep | Async and promises (7); Insertion-ordered maps and object keys (1) |
| 9 | `src/components/properties/variable-modes/` | keep | 80 | 97 | keep | - |
| 9 | `src/components/ui/paint/` | keep | 123 | 83 | keep | Callback-shaped APIs (1) |
| 9 | `src/app/editor/toolbar/` | ready | 295 | 77 | napi-rs | String offsets and slicing (12); Insertion-ordered maps and object keys (3) |
| 9 | `src/app/code/sandbox/` | ready | 514 | 61 | napi-rs | Regex features the `regex` crate lacks (1); Insertion-ordered maps and object keys (7) |
| 10 | `src/components/properties/constraints/` | keep | 117 | 96 | keep | - |
| 10 | `src/app/code/sandbox/worker/` | blocked | 117 | 84 | napi-rs | String offsets and slicing (4); Dynamic code (eval, code built at runtime, computed import) (1) |
| 10 | `src/components/ui/binding/` | keep | 199 | 79 | keep | - |
| 11 | `src/app/ai/attachment/` | caution | 10 | 100 | napi-rs | - |
| 11 | `src/app/ai/attachment/node/` | caution | 44 | 100 | napi-rs | Clock and random numbers (1) |
| 11 | `src/app/ai/chat/run-location/` | keep | 54 | 100 | keep | Callback-shaped APIs (2) |
| 11 | `src/app/diagnostics/events/storage/` | caution | 31 | 100 | napi-rs | Exceptions (1) |
| 11 | `src/app/editor/layers/` | caution | 32 | 100 | napi-rs | - |
| 11 | `src/app/editor/profiler/` | caution | 23 | 100 | napi-rs | - |
| 11 | `src/app/editor/scale/` | keep | 55 | 100 | keep | - |
| 11 | `src/app/editor/shader-clock/` | keep | 116 | 100 | keep | Callback-shaped APIs (2); Insertion-ordered maps and object keys (1) |
| 11 | `src/app/editor/variations/` | keep | 56 | 100 | keep | - |
| 11 | `src/app/editor/viewport/` | caution | 7 | 100 | napi-rs | - |
| 11 | `src/components/cloud/` | keep | 5 | 100 | keep | - |
| 11 | `src/components/cloud/account/` | keep | 40 | 100 | keep | - |
| 11 | `src/components/font-status/` | keep | 12 | 100 | keep | - |
| 11 | `src/components/preparation/` | caution | 34 | 100 | napi-rs | Number semantics (1) |
| 11 | `src/components/preparation/tab/` | keep | 10 | 100 | keep | - |
| 11 | `src/components/properties/effects/` | keep | 44 | 100 | keep | - |
| 11 | `src/components/properties/layout/grid/` | keep | 50 | 100 | keep | - |
| 11 | `src/components/properties/layout/padding/` | keep | 27 | 100 | keep | - |
| 11 | `src/components/properties/selection/` | keep | 34 | 100 | keep | - |
| 11 | `src/components/properties/status/` | keep | 36 | 100 | keep | - |
| 11 | `src/components/properties/text-content/` | keep | 12 | 100 | keep | - |
| 11 | `src/components/properties/variations/` | keep | 46 | 100 | keep | - |
| 11 | `src/components/properties/visibility/` | keep | 14 | 100 | keep | - |
| 11 | `src/components/settings/agents/stories/` | caution | 15 | 100 | napi-rs | - |
| 11 | `src/router.ts` | keep | 23 | 100 | keep | - |
| 11 | `src/app/editor/links/` | keep | 88 | 99 | keep | - |
| 11 | `src/app/editor/pages/` | keep | 103 | 99 | keep | Callback-shaped APIs (1) |
| 11 | `src/app/shell/commands/` | ready | 61 | 99 | napi-rs | Callback-shaped APIs (4) |
| 11 | `src/components/chat/review/` | keep | 55 | 99 | keep | Callback-shaped APIs (1) |
| 11 | `src/components/cloud/integration/` | keep | 20 | 99 | keep | - |
| 11 | `src/components/properties/shader-effect/` | keep | 40 | 99 | keep | Insertion-ordered maps and object keys (1) |
| 11 | `src/app/goodies/` | caution | 256 | 98 | napi-rs | Number semantics (2) |
| 11 | `src/components/photo-picker/` | keep | 63 | 98 | keep | Async and promises (2) |
| 11 | `src/components/properties/design-memory/` | keep | 47 | 98 | keep | Insertion-ordered maps and object keys (2) |
| 11 | `src/app/code/layers/` | keep | 120 | 97 | keep | - |
| 11 | `src/app/document/io/write/` | caution | 109 | 97 | napi-rs | String offsets and slicing (2); Exceptions (2) |
| 11 | `src/components/layers/` | keep | 45 | 97 | keep | - |
| 11 | `src/components/preparation/canvas/` | keep | 14 | 97 | keep | Number semantics (1) |
| 11 | `src/components/properties/frame-presets/` | keep | 42 | 97 | keep | - |
| 11 | `src/app/demo/` | keep | 85 | 96 | keep | Async and promises (5); Dynamic typing (2) |
| 11 | `src/components/chat/failure/` | keep | 146 | 96 | keep | Callback-shaped APIs (2) |
| 11 | `src/components/font-picker/` | keep | 50 | 96 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 11 | `src/components/properties/layout/flex/` | keep | 119 | 96 | keep | - |
| 11 | `src/components/properties/script/` | keep | 115 | 96 | keep | Async and promises (2) |
| 11 | `src/app/ai/attachment/presentation/` | keep | 42 | 95 | keep | Insertion-ordered maps and object keys (1) |
| 11 | `src/app/shell/accent/` | keep | 215 | 95 | keep | Callback-shaped APIs (2) |
| 11 | `src/app/shell/toast/` | ready | 21 | 95 | napi-rs | - |
| 11 | `src/app/automation/execution/` | ready | 58 | 94 | napi-rs | Async and promises (5); Callback-shaped APIs (5) |
| 11 | `src/app/editor/design-memory/` | ready | 72 | 94 | napi-rs | Async and promises (2); Callback-shaped APIs (2) |
| 11 | `src/app/editor/mobile-clipboard/` | caution | 29 | 94 | napi-rs | Async and promises (6); Insertion-ordered maps and object keys (1) |
| 11 | `src/app/editor/shader-mode/` | keep | 153 | 94 | keep | Intl and locale-aware strings (1); Insertion-ordered maps and object keys (1) |
| 11 | `src/components/properties/layout/guides/` | keep | 180 | 94 | keep | Reflection and prototypes (1); Callback-shaped APIs (1) |
| 11 | `src/app/ai/explore/` | keep | 190 | 93 | keep | Callback-shaped APIs (1); Number semantics (2) |
| 11 | `src/components/home/sidebar/` | keep | 55 | 93 | keep | - |
| 11 | `src/app/ai/notes/` | keep | 215 | 92 | keep | Generators (8); Insertion-ordered maps and object keys (2) |
| 11 | `src/components/properties/layout/size/` | keep | 148 | 92 | keep | Dynamic typing (2) |
| 11 | `src/components/properties/prototype/` | keep | 328 | 92 | keep | Insertion-ordered maps and object keys (1) |
| 11 | `src/app/ai/chat/usage/` | keep | 151 | 91 | keep | Intl and locale-aware strings (1); Async and promises (2) |
| 11 | `src/app/ai/skills/settings/` | keep | 197 | 91 | keep | Async and promises (6); Insertion-ordered maps and object keys (1) |
| 11 | `src/app/ai/tools/vision/` | ready | 111 | 91 | napi-rs | Async and promises (6) |
| 11 | `src/components/properties/arc/` | keep | 98 | 91 | keep | Async and promises (4) |
| 11 | `src/components/properties/component-properties/instance-update/` | keep | 87 | 91 | keep | Async and promises (3); Exceptions (1) |
| 11 | `src/components/properties/paint/` | keep | 150 | 91 | keep | Callback-shaped APIs (2) |
| 11 | `src/app/ai/chat/context-window/` | keep | 134 | 90 | keep | Intl and locale-aware strings (1); Insertion-ordered maps and object keys (2) |
| 11 | `src/app/ai/providers/openrouter/` | ready | 125 | 90 | napi-rs | Async and promises (9); Class inheritance (2) |
| 11 | `src/app/cloud/integration/` | caution | 50 | 90 | napi-rs | Callback-shaped APIs (2) |
| 11 | `src/app/diagnostics/events/` | ready | 287 | 90 | napi-rs | Insertion-ordered maps and object keys (1); Clock and random numbers (1) |
| 11 | `src/app/shell/motion/` | keep | 30 | 90 | keep | - |
| 11 | `src/components/chat/stories/` | keep | 338 | 90 | keep | Dynamic typing (1); Clock and random numbers (4) |
| 11 | `src/components/properties/stroke/` | keep | 160 | 90 | keep | Callback-shaped APIs (4) |
| 11 | `src/app/automation/` | ready | 197 | 89 | napi-rs | Insertion-ordered maps and object keys (5); Callback-shaped APIs (2) |
| 11 | `src/app/shell/menu/actions/` | caution | 186 | 89 | napi-rs | String offsets and slicing (1); Async and promises (4) |
| 11 | `src/components/home/design-systems/` | keep | 47 | 89 | keep | Intl and locale-aware strings (1); Date parsing (1) |
| 11 | `src/components/image-ai/` | keep | 138 | 89 | keep | Async and promises (6) |
| 11 | `src/components/properties/component-properties/instance-swap/` | keep | 98 | 89 | keep | Async and promises (8) |
| 11 | `src/components/selection/` | keep | 81 | 89 | keep | String offsets and slicing (2); Async and promises (2) |
| 11 | `src/app/ai/chat/entry/` | ready | 175 | 88 | napi-rs | String offsets and slicing (1); Async and promises (2) |
| 11 | `src/app/cloud/invitations/` | keep | 165 | 88 | keep | Async and promises (12); Exceptions (2) |
| 11 | `src/app/performance/navigation/` | caution | 193 | 88 | napi-rs | Callback-shaped APIs (4); Async and promises (3) |
| 11 | `src/app/settings/credentials/preferences/` | keep | 105 | 88 | keep | Async and promises (10); Callback-shaped APIs (2) |
| 11 | `src/components/ColorPicker/` | keep | 61 | 88 | keep | Callback-shaped APIs (1) |
| 11 | `src/components/properties/shared-style/` | keep | 210 | 88 | keep | Dynamic typing (2); Callback-shaped APIs (2) |
| 11 | `src/app/ai/motion/` | caution | 154 | 87 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (8) |
| 11 | `src/app/cloud/ai/` | keep | 91 | 87 | keep | Date parsing (1); Async and promises (8) |
| 11 | `src/app/editor/active-store/` | keep | 61 | 87 | keep | Reflection and prototypes (5); Exceptions (1) |
| 11 | `src/app/editor/selection/` | caution | 90 | 87 | napi-rs | Async and promises (5); Callback-shaped APIs (5) |
| 11 | `src/app/plugins/pointer/` | keep | 129 | 87 | keep | Callback-shaped APIs (3); Async and promises (2) |
| 11 | `src/app/storage/save-to/` | keep | 160 | 87 | keep | Async and promises (15); Exceptions (1) |
| 11 | `src/components/chat/attachment/` | keep | 107 | 87 | keep | Async and promises (2); Number semantics (3) |
| 11 | `src/components/commands/` | keep | 72 | 87 | keep | - |
| 11 | `src/components/embed/` | keep | 65 | 87 | keep | Async and promises (7) |
| 11 | `src/components/cloud/conflict/` | keep | 88 | 86 | keep | Callback-shaped APIs (1) |
| 11 | `src/components/home/search/` | keep | 74 | 86 | keep | Callback-shaped APIs (2) |
| 11 | `src/components/home/storage/` | keep | 86 | 86 | keep | Date parsing (1); Async and promises (3) |
| 11 | `src/components/properties/icon/` | keep | 143 | 86 | keep | Async and promises (9); Dynamic typing (1) |
| 11 | `src/components/settings/skills/` | keep | 234 | 86 | keep | Async and promises (2); Callback-shaped APIs (1) |
| 11 | `src/components/shell/` | keep | 84 | 86 | keep | State outside the arguments (globals, environment) (2) |
| 11 | `src/app/ai/providers/pairdraw/` | keep | 95 | 85 | keep | Callback-shaped APIs (3); Async and promises (2) |
| 11 | `src/app/editor/statuses/` | keep | 215 | 85 | keep | String offsets and slicing (1); Insertion-ordered maps and object keys (8) |
| 11 | `src/app/presence/logo/` | caution | 120 | 85 | napi-rs | Insertion-ordered maps and object keys (3); Async and promises (3) |
| 11 | `src/components/canvas/` | keep | 181 | 85 | keep | Number semantics (1) |
| 11 | `src/app/ai/attachment/text/` | ready | 136 | 84 | napi-rs | String offsets and slicing (2); Insertion-ordered maps and object keys (2) |
| 11 | `src/app/ai/models/reasoning/` | caution | 144 | 84 | napi-rs | String offsets and slicing (2); Async and promises (10) |
| 11 | `src/app/document/export/video/` | keep | 263 | 84 | keep | Async and promises (15); Callback-shaped APIs (2) |
| 11 | `src/app/editor/photos/` | keep | 137 | 84 | keep | Async and promises (6); Insertion-ordered maps and object keys (1) |
| 11 | `src/components/chat/usage/` | keep | 96 | 84 | keep | Async and promises (8) |
| 11 | `src/components/design-memory/` | keep | 222 | 84 | keep | String offsets and slicing (2); Insertion-ordered maps and object keys (3) |
| 11 | `src/components/settings/agents/` | keep | 223 | 84 | keep | - |
| 11 | `src/app/code/script/sandbox/` | ready | 269 | 83 | napi-rs | String offsets and slicing (1); Async and promises (2) |
| 11 | `src/components/MobileHud/` | keep | 199 | 83 | keep | Async and promises (2); Reflection and prototypes (1) |
| 11 | `src/components/properties/scale/` | keep | 90 | 83 | keep | Async and promises (5) |
| 11 | `src/components/chat/reference/` | keep | 110 | 82 | keep | String offsets and slicing (2); Async and promises (4) |
| 11 | `src/components/statuses/` | keep | 182 | 82 | keep | State outside the arguments (globals, environment) (2); Insertion-ordered maps and object keys (1) |
| 11 | `src/components/updater/` | keep | 172 | 82 | keep | Async and promises (6); Dynamic typing (1) |
| 11 | `src/app/cloud/workspaces/` | keep | 190 | 81 | keep | Async and promises (25); Callback-shaped APIs (1) |
| 11 | `src/app/editor/icons/` | caution | 44 | 81 | napi-rs | String offsets and slicing (1); Async and promises (2) |
| 11 | `src/components/chat/input/` | keep | 168 | 81 | keep | Async and promises (7); Callback-shaped APIs (3) |
| 11 | `src/app/editor/place/` | caution | 86 | 80 | napi-rs | Async and promises (9); State outside the arguments (globals, environment) (3) |
| 11 | `src/components/icon-picker/` | keep | 145 | 80 | keep | String offsets and slicing (4); State outside the arguments (globals, environment) (3) |
| 11 | `src/app/cloud/versions/` | keep | 303 | 78 | keep | Async and promises (20); Insertion-ordered maps and object keys (5) |
| 11 | `src/app/document/io/save/` | ready | 273 | 78 | napi-rs | Async and promises (22); Callback-shaped APIs (10) |
| 11 | `src/components/export/` | keep | 224 | 78 | keep | Async and promises (8); Exceptions (1) |
| 11 | `src/components/markdown/` | keep | 100 | 78 | keep | Callback-shaped APIs (2); State outside the arguments (globals, environment) (2) |
| 11 | `src/components/settings/layout/` | keep | 145 | 78 | keep | Async and promises (2) |
| 11 | `src/app/editor/canvas/` | keep | 188 | 77 | keep | Regex features the `regex` crate lacks (1); Async and promises (4) |
| 11 | `src/components/cloud/invitation/` | keep | 205 | 77 | keep | Intl and locale-aware strings (1); Date parsing (1) |
| 11 | `src/components/goodies/` | keep | 156 | 77 | keep | String offsets and slicing (3); Async and promises (3) |
| 11 | `src/components/properties/typography/` | keep | 234 | 77 | keep | Callback-shaped APIs (5); Dynamic typing (2) |
| 11 | `src/app/automation/webmcp/` | keep | 220 | 76 | keep | Async and promises (9); Callback-shaped APIs (6) |
| 11 | `src/app/runtime/` | caution | 190 | 76 | napi-rs | Callback-shaped APIs (14); Async and promises (1) |
| 11 | `src/app/settings/` | keep | 235 | 76 | keep | Callback-shaped APIs (3); State outside the arguments (globals, environment) (2) |
| 11 | `src/components/inputs/` | keep | 103 | 76 | keep | Callback-shaped APIs (8) |
| 11 | `src/components/properties/agent-notes/` | keep | 130 | 76 | keep | Async and promises (11); Callback-shaped APIs (3) |
| 11 | `src/components/properties/layout/` | keep | 181 | 76 | keep | Async and promises (7); Callback-shaped APIs (1) |
| 11 | `src/app/cloud/documents/` | keep | 288 | 75 | keep | Async and promises (25); Callback-shaped APIs (2) |
| 11 | `src/app/editor/clipboard/system/` | caution | 235 | 75 | napi-rs | Async and promises (29); Callback-shaped APIs (4) |
| 11 | `src/app/collab/document/` | caution | 253 | 74 | napi-rs | Intl and locale-aware strings (2); Insertion-ordered maps and object keys (8) |
| 11 | `src/components/cloud/versions/` | keep | 190 | 74 | keep | Async and promises (9); Callback-shaped APIs (2) |
| 11 | `src/components/settings/cloud/` | keep | 202 | 74 | keep | Async and promises (6); Callback-shaped APIs (1) |
| 11 | `src/components/shortcuts/` | keep | 285 | 74 | keep | Async and promises (11); Exceptions (1) |
| 11 | `src/app/ai/agents/pi/` | ready | 129 | 73 | napi-rs | Async and promises (14); Callback-shaped APIs (4) |
| 11 | `src/app/ai/browser/` | caution | 275 | 73 | napi-rs | Async and promises (11); Callback-shaped APIs (7) |
| 11 | `src/app/ai/providers/vertex/` | ready | 151 | 73 | napi-rs | Regex features the `regex` crate lacks (2); String offsets and slicing (1) |
| 11 | `src/app/document/io/imports/` | ready | 113 | 73 | napi-rs | String offsets and slicing (3); Async and promises (16) |
| 11 | `src/app/editor/canvas/menu/` | keep | 490 | 73 | keep | Async and promises (23); Dynamic typing (3) |
| 11 | `src/app/editor/clipboard/paste/` | keep | 297 | 73 | keep | Async and promises (30); State outside the arguments (globals, environment) (3) |
| 11 | `src/components/canvas/links/` | keep | 204 | 73 | keep | Async and promises (9); Callback-shaped APIs (4) |
| 11 | `src/app/ai/providers/` | caution | 178 | 72 | napi-rs | Callback-shaped APIs (5); Exceptions (1) |
| 11 | `src/app/libraries/catalog/` | caution | 400 | 72 | napi-rs | Intl and locale-aware strings (1); Async and promises (48) |
| 11 | `src/app/plugins/` | keep | 469 | 72 | keep | Async and promises (10); Callback-shaped APIs (4) |
| 11 | `src/app/storage/workspace/` | caution | 206 | 72 | napi-rs | Async and promises (22); Callback-shaped APIs (6) |
| 11 | `src/components/cloud/status/` | keep | 210 | 72 | keep | Async and promises (8); State outside the arguments (globals, environment) (1) |
| 11 | `src/components/properties/component-properties/slot/` | keep | 248 | 72 | keep | Async and promises (23); Callback-shaped APIs (3) |
| 11 | `src/components/shader-mode/` | keep | 190 | 72 | keep | Async and promises (19); State outside the arguments (globals, environment) (3) |
| 11 | `src/components/editor/` | keep | 382 | 71 | keep | Async and promises (6); Callback-shaped APIs (1) |
| 11 | `src/components/home/drafts/` | keep | 234 | 71 | keep | Intl and locale-aware strings (1); Async and promises (20) |
| 11 | `src/components/home/recent/` | keep | 166 | 71 | keep | Date parsing (1); Async and promises (5) |
| 11 | `src/app/slides/` | keep | 411 | 70 | keep | Async and promises (9); Callback-shaped APIs (3) |
| 11 | `src/components/cloud/share/` | keep | 366 | 70 | keep | Async and promises (6); Callback-shaped APIs (1) |
| 11 | `src/components/cloud/workspace/` | keep | 348 | 70 | keep | Async and promises (11); Insertion-ordered maps and object keys (1) |
| 11 | `src/components/properties/component-properties/behaviour/` | keep | 362 | 70 | keep | Intl and locale-aware strings (1); Async and promises (14) |
| 11 | `src/app/ai/attachment/image/` | ready | 257 | 69 | napi-rs | Async and promises (13); Class inheritance (1) |
| 11 | `src/app/ai/prompts/` | ready | 248 | 69 | napi-rs | String offsets and slicing (1); Async and promises (16) |
| 11 | `src/app/shell/notifications/` | keep | 136 | 69 | keep | Async and promises (14); State outside the arguments (globals, environment) (3) |
| 11 | `src/components/properties/component-properties/` | keep | 607 | 69 | keep | Insertion-ordered maps and object keys (2); Callback-shaped APIs (2) |
| 11 | `src/components/voice-call/` | keep | 257 | 69 | keep | Async and promises (15); Callback-shaped APIs (4) |
| 11 | `src/app/collab/voice/` | keep | 366 | 68 | keep | Async and promises (11); Insertion-ordered maps and object keys (10) |
| 11 | `src/app/document/drafts/` | keep | 274 | 68 | keep | Async and promises (37); Callback-shaped APIs (19) |
| 11 | `src/components/properties/browser-node/` | keep | 278 | 68 | keep | Async and promises (33); Callback-shaped APIs (4) |
| 11 | `src/components/browser/` | keep | 282 | 67 | keep | Async and promises (39); Callback-shaped APIs (3) |
| 11 | `src/components/cloud/connect/` | keep | 406 | 67 | keep | Intl and locale-aware strings (1); Callback-shaped APIs (2) |
| 11 | `src/components/toolbar/` | keep | 463 | 67 | keep | Callback-shaped APIs (6) |
| 11 | `src/app/research/` | caution | 307 | 66 | napi-rs | String offsets and slicing (3); Async and promises (9) |
| 11 | `src/components/home/document/` | keep | 368 | 66 | keep | Callback-shaped APIs (5) |
| 11 | `src/components/slides/` | keep | 302 | 66 | keep | Async and promises (28); Dynamic typing (1) |
| 11 | `src/views/` | keep | 268 | 66 | keep | Async and promises (19); Callback-shaped APIs (5) |
| 11 | `src/app/cloud/connect/` | keep | 266 | 65 | keep | Async and promises (21); State outside the arguments (globals, environment) (8) |
| 11 | `src/app/plugins/sandbox/` | keep | 468 | 65 | keep | Async and promises (9); Callback-shaped APIs (5) |
| 11 | `src/components/properties/binding/` | keep | 255 | 65 | keep | String offsets and slicing (1); Async and promises (15) |
| 11 | `src/app/integrations/mcp/oauth/` | ready | 324 | 64 | napi-rs | Async and promises (28); Callback-shaped APIs (7) |
| 11 | `src/components/collab-room/` | keep | 260 | 64 | keep | Async and promises (14); Callback-shaped APIs (4) |
| 11 | `src/components/color-picker-panel/` | keep | 374 | 64 | keep | Async and promises (7); Callback-shaped APIs (5) |
| 11 | `src/components/design-check/` | keep | 667 | 64 | keep | String offsets and slicing (1); Insertion-ordered maps and object keys (2) |
| 11 | `src/components/variables/formula-field/` | keep | 320 | 64 | keep | String offsets and slicing (2); Callback-shaped APIs (13) |
| 11 | `src/app/ai/models/catalog/` | keep | 331 | 63 | keep | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 11 | `src/app/cloud/` | keep | 220 | 63 | keep | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 11 | `src/app/editor/session/` | keep | 533 | 63 | keep | Callback-shaped APIs (13); Async and promises (7) |
| 11 | `src/components/libraries/` | keep | 477 | 63 | keep | Async and promises (49); Insertion-ordered maps and object keys (4) |
| 11 | `src/app/ai/agents/auto/` | keep | 409 | 62 | keep | String offsets and slicing (2); Async and promises (28) |
| 11 | `src/components/chat/turn/` | keep | 321 | 62 | keep | Async and promises (18); State outside the arguments (globals, environment) (5) |
| 11 | `src/app/ai/agents/acp/` | keep | 418 | 61 | keep | String offsets and slicing (1); Async and promises (14) |
| 11 | `src/app/ai/agents/host/` | ready | 363 | 61 | napi-rs | Async and promises (31); Callback-shaped APIs (17) |
| 11 | `src/app/ai/tools/` | keep | 350 | 61 | keep | Async and promises (18); Insertion-ordered maps and object keys (4) |
| 11 | `src/app/document/io/source/` | keep | 555 | 61 | keep | Async and promises (41); Callback-shaped APIs (12) |
| 11 | `src/app/editor/preparation/` | keep | 410 | 61 | keep | Callback-shaped APIs (21); Insertion-ordered maps and object keys (6) |
| 11 | `src/components/settings/provider/` | keep | 488 | 61 | keep | Async and promises (13) |
| 11 | `src/app/ai/providers/sign-in/` | ready | 239 | 60 | napi-rs | Async and promises (22); Callback-shaped APIs (14) |
| 11 | `src/components/collab-panel/` | keep | 318 | 59 | keep | String offsets and slicing (1); Async and promises (5) |
| 11 | `src/app/embed/` | keep | 662 | 58 | keep | Callback-shaped APIs (32); Async and promises (19) |
| 11 | `src/components/assets-panel/` | keep | 364 | 58 | keep | Intl and locale-aware strings (3); Async and promises (12) |
| 11 | `src/app/browser/node/` | ready | 553 | 57 | napi-rs | String offsets and slicing (1); Intl and locale-aware strings (1) |
| 11 | `src/app/editor/design-check/` | keep | 594 | 57 | keep | String offsets and slicing (1); Intl and locale-aware strings (1) |
| 11 | `src/app/integrations/mcp/stdio/` | ready | 238 | 57 | napi-rs | String offsets and slicing (3); Async and promises (21) |
| 11 | `src/app/ai/models/settings/profile-editor/` | keep | 873 | 56 | keep | String offsets and slicing (3); Async and promises (34) |
| 11 | `src/components/chat/context/` | keep | 472 | 56 | keep | Async and promises (29); Callback-shaped APIs (3) |
| 11 | `src/app/ai/chat/submission/` | keep | 458 | 55 | keep | String offsets and slicing (2); Async and promises (30) |
| 11 | `src/app/ai/providers/bedrock/` | ready | 246 | 55 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (3) |
| 11 | `src/app/ai/review/` | keep | 322 | 55 | keep | String offsets and slicing (3); Async and promises (36) |
| 11 | `src/app/document/close/` | keep | 291 | 55 | keep | Async and promises (38); Callback-shaped APIs (15) |
| 11 | `src/app/editor/clipboard/` | ready | 346 | 55 | napi-rs | String offsets and slicing (2); Async and promises (36) |
| 11 | `src/app/storage/` | ready | 112 | 55 | napi-rs | String offsets and slicing (6); Intl and locale-aware strings (4) |
| 11 | `src/app/tabs/open/` | ready | 369 | 55 | napi-rs | String offsets and slicing (1); Async and promises (51) |
| 11 | `src/app/ai/agents/acp/auth/` | ready | 283 | 54 | napi-rs | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 11 | `src/app/ai/chat/pins/` | keep | 413 | 54 | keep | String offsets and slicing (18); Async and promises (16) |
| 11 | `src/app/shell/` | keep | 440 | 53 | keep | Async and promises (7); Dynamic typing (3) |
| 11 | `src/components/fill-picker/` | keep | 545 | 53 | keep | String offsets and slicing (1); Async and promises (16) |
| 11 | `src/app/automation/companion/` | keep | 303 | 52 | keep | String offsets and slicing (5); Regex features the `regex` crate lacks (2) |
| 11 | `src/components/fill-picker/shader/` | keep | 552 | 52 | keep | Async and promises (27); Dynamic typing (6) |
| 11 | `src/app/ai/reply/` | keep | 595 | 51 | keep | Insertion-ordered maps and object keys (12); Async and promises (9) |
| 11 | `src/app/cloud/sharing/` | keep | 545 | 51 | keep | String offsets and slicing (2); Async and promises (85) |
| 11 | `src/app/settings/preferences/` | keep | 641 | 51 | keep | Async and promises (20); Insertion-ordered maps and object keys (4) |
| 11 | `src/app/window/` | keep | 210 | 51 | keep | String offsets and slicing (3); Async and promises (37) |
| 11 | `src/app/ai/chat/compaction/` | keep | 513 | 50 | keep | String offsets and slicing (10); Async and promises (35) |
| 11 | `src/app/cloud/rooms/` | keep | 563 | 50 | keep | String offsets and slicing (1); Async and promises (53) |
| 11 | `src/app/ai/preview/` | keep | 584 | 49 | keep | String offsets and slicing (2); Callback-shaped APIs (18) |
| 11 | `src/app/integrations/storage/cloud/` | caution | 471 | 49 | napi-rs | String offsets and slicing (2); Async and promises (80) |
| 11 | `src/app/integrations/storage/` | caution | 400 | 48 | napi-rs | String offsets and slicing (1); Callback-shaped APIs (16) |
| 11 | `src/components/chat/composer/` | keep | 362 | 48 | keep | Regex features the `regex` crate lacks (4); String offsets and slicing (2) |
| 11 | `src/app/ai/chat/trace/` | caution | 297 | 47 | napi-rs | String offsets and slicing (3); Intl and locale-aware strings (1) |
| 11 | `src/app/collab/room/` | caution | 333 | 47 | napi-rs | String offsets and slicing (2); Regexes built at runtime (1) |
| 11 | `src/app/shell/updater/` | keep | 439 | 47 | keep | Async and promises (51); Callback-shaped APIs (15) |
| 11 | `src/components/LayerTree/` | keep | 520 | 47 | keep | Callback-shaped APIs (18); Async and promises (8) |
| 11 | `src/app/ai/skills/sources/` | caution | 369 | 46 | napi-rs | String offsets and slicing (4); Intl and locale-aware strings (1) |
| 11 | `src/app/ai/tools/changes/` | keep | 668 | 46 | keep | String offsets and slicing (3); Async and promises (29) |
| 11 | `src/app/ai/providers/chatgpt/` | caution | 461 | 45 | napi-rs | String offsets and slicing (1); Async and promises (32) |
| 11 | `src/components/comments/` | keep | 756 | 44 | keep | Async and promises (24); Callback-shaped APIs (11) |
| 11 | `src/components/home/` | keep | 490 | 44 | keep | Intl and locale-aware strings (2); String offsets and slicing (1) |
| 11 | `src/components/home/cloud/` | keep | 550 | 44 | keep | String offsets and slicing (3); Intl and locale-aware strings (2) |
| 11 | `src/app/ai/chat/references/` | caution | 355 | 43 | napi-rs | String offsets and slicing (11); Regex features the `regex` crate lacks (3) |
| 11 | `src/app/collab/transport/` | caution | 530 | 43 | napi-rs | Date parsing (2); Callback-shaped APIs (33) |
| 11 | `src/app/editor/vectorize/` | keep | 466 | 43 | keep | String offsets and slicing (3); Async and promises (25) |
| 11 | `src/app/integrations/mcp/` | keep | 570 | 43 | keep | String offsets and slicing (1); Async and promises (31) |
| 11 | `src/app/storage/local-store/` | caution | 482 | 41 | napi-rs | Intl and locale-aware strings (1); Async and promises (71) |
| 11 | `src/app/recent-files/` | keep | 364 | 40 | keep | String offsets and slicing (3); Intl and locale-aware strings (2) |
| 11 | `src/app/integrations/mcp/client/` | caution | 547 | 39 | napi-rs | String offsets and slicing (4); Async and promises (36) |
| 11 | `src/app/cloud-portal/` | keep | 675 | 38 | keep | Async and promises (41); Callback-shaped APIs (6) |
| 11 | `src/app/code/script/` | caution | 569 | 38 | napi-rs | String offsets and slicing (10); Regex features the `regex` crate lacks (4) |
| 11 | `src/app/comments/` | keep | 684 | 38 | keep | String offsets and slicing (25); Regex features the `regex` crate lacks (6) |
| 11 | `src/app/tabs/` | keep | 808 | 37 | keep | String offsets and slicing (1); Async and promises (67) |
| 11 | `src/app/cloud/sessions/` | keep | 633 | 35 | keep | Async and promises (55); Callback-shaped APIs (11) |
| 11 | `src/app/ai/models/settings/onboarding/` | keep | 1071 | 34 | keep | String offsets and slicing (2); Async and promises (18) |
| 11 | `src/components/properties/` | keep | 997 | 34 | keep | Callback-shaped APIs (9); Async and promises (4) |
| 11 | `src/app/libraries/` | keep | 984 | 33 | keep | Date parsing (1); Async and promises (77) |
| 11 | `src/components/chat/agent/` | keep | 978 | 33 | keep | String offsets and slicing (2); Async and promises (88) |
| 11 | `src/components/presence/` | keep | 459 | 33 | keep | String offsets and slicing (5); Async and promises (22) |
| 11 | `src/app/document/export/` | keep | 406 | 32 | keep | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 11 | `src/app/presence/` | keep | 1095 | 32 | keep | String offsets and slicing (2); Intl and locale-aware strings (1) |
| 11 | `src/app/code/` | keep | 609 | 31 | keep | String offsets and slicing (7); Intl and locale-aware strings (1) |
| 11 | `src/app/editor/prototype/` | keep | 1492 | 30 | keep | String offsets and slicing (3); Intl and locale-aware strings (2) |
| 11 | `src/app/home/` | keep | 390 | 29 | keep | String offsets and slicing (4); Intl and locale-aware strings (2) |
| 11 | `src/app/storage/sync/` | keep | 692 | 27 | keep | String offsets and slicing (2); Async and promises (105) |
| 11 | `src/app/document/recovery/` | keep | 686 | 26 | keep | Intl and locale-aware strings (2); Date parsing (2) |
| 11 | `src/app/editor/fonts/` | keep | 514 | 24 | keep | Intl and locale-aware strings (2); String offsets and slicing (1) |
| 11 | `src/components/chat/tool/` | keep | 603 | 22 | keep | String offsets and slicing (5); Async and promises (48) |
| 11 | `src/components/code-editor/layers/` | caution | 981 | 22 | napi-rs | String offsets and slicing (16); Regex features the `regex` crate lacks (2) |
| 11 | `src/app/ai/transports/` | caution | 1261 | 20 | napi-rs | String offsets and slicing (1); Async and promises (67) |
| 11 | `src/app/settings/credentials/` | keep | 835 | 20 | keep | String offsets and slicing (1); Async and promises (102) |
| 11 | `src/components/` | keep | 1222 | 17 | keep | State outside the arguments (globals, environment) (25); Async and promises (18) |
| 11 | `src/app/browser/` | keep | 833 | 12 | keep | String offsets and slicing (4); Regex features the `regex` crate lacks (4) |
| 11 | `src/app/ai/skills/` | keep | 503 | 10 | keep | String offsets and slicing (8); Regex features the `regex` crate lacks (5) |
| 11 | `src/app/ai/models/` | keep | 1246 | 9 | keep | String offsets and slicing (6); Regex features the `regex` crate lacks (1) |
| 11 | `src/app/shell/keyboard/` | keep | 1362 | 9 | keep | Intl and locale-aware strings (2); String offsets and slicing (1) |
| 11 | `src/app/integrations/storage/s3/` | caution | 861 | 8 | napi-rs | String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 11 | `src/app/document/io/` | keep | 1172 | 7 | keep | String offsets and slicing (4); Async and promises (83) |
| 11 | `src/app/ai/chat/history/` | keep | 1098 | 6 | keep | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 11 | `src/app/editor/image-ai/` | keep | 1320 | 4 | keep | String offsets and slicing (5); Regex features the `regex` crate lacks (1) |
| 11 | `src/components/code-editor/` | keep | 551 | 3 | keep | String offsets and slicing (8); Regex features the `regex` crate lacks (2) |
| 11 | `src/app/ai/agents/setup/` | keep | 1812 | 0 | keep | String offsets and slicing (4); Regex features the `regex` crate lacks (4) |
| 11 | `src/app/ai/chat/` | keep | 1668 | 0 | keep | String offsets and slicing (17); Regex features the `regex` crate lacks (7) |
| 11 | `src/app/automation/bridge/` | caution | 1899 | 0 | napi-rs | String offsets and slicing (6); Regex features the `regex` crate lacks (1) |
| 11 | `src/app/automation/mcp/` | keep | 1116 | 0 | keep | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 11 | `src/app/collab/` | keep | 1836 | 0 | keep | String offsets and slicing (1); Callback-shaped APIs (55) |
| 11 | `src/app/diagnostics/` | keep | 1065 | 0 | keep | String offsets and slicing (46); Regex features the `regex` crate lacks (27) |
| 11 | `src/app/editor/tokens/` | keep | 1157 | 0 | keep | String offsets and slicing (8); Regex features the `regex` crate lacks (5) |
| 11 | `src/app/shell/menu/` | keep | 1757 | 0 | keep | String offsets and slicing (1); Async and promises (32) |
| 11 | `src/components/chat/` | keep | 2445 | 0 | keep | String offsets and slicing (2); Intl and locale-aware strings (2) |
| 11 | `src/components/variables/` | keep | 2284 | 0 | keep | String offsets and slicing (12); Regex features the `regex` crate lacks (1) |
| 12 | `src/app/cloud/integration/off/` | keep | 67 | 100 | keep | Async and promises (4); Callback-shaped APIs (1) |
| 12 | `src/app/editor/vectorize/settings/` | keep | 25 | 100 | keep | - |
| 12 | `src/app/usage/` | caution | 68 | 100 | napi-rs | Insertion-ordered maps and object keys (1) |
| 12 | `src/components/companion/` | keep | 15 | 100 | keep | - |
| 12 | `src/components/settings/credentials/` | keep | 12 | 100 | keep | - |
| 12 | `src/components/settings/notifications/` | keep | 17 | 100 | keep | - |
| 12 | `src/splash/` | ready | 6 | 100 | napi-rs | - |
| 12 | `src/updater.ts` | keep | 11 | 100 | keep | - |
| 12 | `src/app/automation/tool-access/settings/` | keep | 111 | 99 | keep | Insertion-ordered maps and object keys (3) |
| 12 | `src/app/ai/prompts/settings/` | keep | 79 | 98 | keep | Async and promises (3) |
| 12 | `src/app/code/script/sandbox/worker/` | blocked | 91 | 96 | napi-rs | Dynamic code (eval, code built at runtime, computed import) (1); Dynamic typing (2) |
| 12 | `src/components/fonts/` | keep | 120 | 93 | keep | Intl and locale-aware strings (1); Callback-shaped APIs (1) |
| 12 | `src/app/ai/models/settings/` | keep | 205 | 92 | keep | Async and promises (5); Insertion-ordered maps and object keys (1) |
| 12 | `src/app/automation/mcp/settings/` | keep | 19 | 92 | keep | Async and promises (3) |
| 12 | `src/app/diagnostics/settings/` | keep | 67 | 92 | keep | String offsets and slicing (1); Async and promises (2) |
| 12 | `src/app/editor/image-ai/settings/` | keep | 191 | 92 | keep | Async and promises (8); Exceptions (2) |
| 12 | `src/app/settings/fonts/` | keep | 155 | 90 | keep | Async and promises (10); Callback-shaped APIs (5) |
| 12 | `src/components/settings/provider-select/` | keep | 91 | 87 | keep | Intl and locale-aware strings (1); Async and promises (3) |
| 12 | `src/app/plugins/sandbox/worker/` | caution | 93 | 86 | napi-rs | Async and promises (5); Callback-shaped APIs (5) |
| 12 | `src/components/cloud-portal/layout/` | keep | 90 | 86 | keep | - |
| 12 | `src/components/plugins/` | keep | 109 | 82 | keep | Async and promises (16); Exceptions (1) |
| 12 | `src/components/save-to/` | keep | 132 | 82 | keep | Insertion-ordered maps and object keys (1); Callback-shaped APIs (1) |
| 12 | `src/app/integrations/storage/settings/` | keep | 300 | 81 | keep | Async and promises (11); Insertion-ordered maps and object keys (9) |
| 12 | `src/components/settings/toolbar/` | keep | 234 | 75 | keep | Async and promises (13); Callback-shaped APIs (1) |
| 12 | `src/components/clipboard/` | keep | 200 | 74 | keep | Async and promises (19); Callback-shaped APIs (1) |
| 12 | `src/components/document/` | keep | 156 | 70 | keep | Regexes built at runtime (1); Async and promises (20) |
| 12 | `src/components/settings/plugins/` | keep | 198 | 70 | keep | Regexes built at runtime (1); Async and promises (34) |
| 12 | `src/components/libraries/review/` | keep | 183 | 69 | keep | String offsets and slicing (1); Async and promises (14) |
| 12 | `src/components/recovery/` | keep | 252 | 67 | keep | Async and promises (27); Callback-shaped APIs (5) |
| 12 | `src/app/integrations/mcp/settings/` | keep | 565 | 65 | keep | Async and promises (24); Callback-shaped APIs (5) |
| 13 | `src/app/usage/settings/` | keep | 36 | 100 | keep | Async and promises (2) |
| 13 | `src/components/settings/chat/` | keep | 39 | 100 | keep | - |
| 13 | `src/components/settings/fonts/` | keep | 37 | 100 | keep | - |
| 13 | `src/components/settings/tool-access/` | keep | 47 | 100 | keep | - |
| 13 | `src/components/cloud-portal/auth/` | keep | 219 | 97 | keep | - |
| 13 | `src/components/settings/storage/` | keep | 103 | 93 | keep | Async and promises (8) |
| 13 | `src/app/settings/media/` | keep | 96 | 90 | keep | Async and promises (6) |
| 13 | `src/components/cloud-portal/table/` | keep | 145 | 87 | keep | Callback-shaped APIs (1) |
| 13 | `src/components/settings/diagnostics/` | keep | 108 | 86 | keep | Async and promises (10); Callback-shaped APIs (1) |
| 13 | `src/components/settings/general/` | keep | 154 | 82 | keep | Async and promises (4) |
| 13 | `src/components/settings/editor/` | keep | 251 | 78 | keep | Intl and locale-aware strings (1); Async and promises (23) |
| 13 | `src/components/settings/models/` | keep | 442 | 63 | keep | Regex features the `regex` crate lacks (1); Regexes built at runtime (1) |
| 13 | `src/components/settings/prompts/` | keep | 275 | 40 | keep | Regex features the `regex` crate lacks (1); Async and promises (10) |
| 14 | `src/components/settings/usage/` | keep | 26 | 94 | keep | Intl and locale-aware strings (3) |
| 14 | `src/components/settings/media/` | keep | 235 | 91 | keep | Async and promises (6) |
| 14 | `src/components/settings/mcp/` | keep | 1191 | 48 | keep | Async and promises (49); Insertion-ordered maps and object keys (3) |
| 14 | `src/components/cloud-portal/account/` | keep | 684 | 45 | keep | Async and promises (18); URL and encoding APIs (2) |
| 14 | `src/components/settings/ai-setup/` | keep | 1080 | 39 | keep | String offsets and slicing (2); Async and promises (127) |
| 15 | `src/components/settings/` | keep | 130 | 91 | keep | - |
| 15 | `src/components/cloud-portal/console/` | keep | 1031 | 59 | keep | String offsets and slicing (2); Callback-shaped APIs (4) |
| 16 | `src/App.vue` | keep | 74 | 85 | keep | - |
| 16 | `src/components/cloud-portal/sections/` | keep | 616 | 56 | keep | Async and promises (80); Callback-shaped APIs (5) |
| 17 | `src/boot.ts` | keep | 56 | 92 | keep | Async and promises (5) |
| 17 | `src/views/cloud/` | keep | 475 | 77 | keep | Async and promises (35); Callback-shaped APIs (1) |
| 18 | `src/main.ts` | ready | 33 | 96 | napi-rs | Async and promises (8); Exceptions (1) |
| 18 | `src/cloud/` | keep | 158 | 91 | keep | Async and promises (3); Exceptions (2) |

### 47. @pairdraw/docs (`packages/docs`, portable, 0 test files, uses @pairdraw/core, @pairdraw/design-jsx, @pairdraw/dom-css, @pairdraw/scene-graph, @pairdraw/brand-tools, @pairdraw/demo-tools, @pairdraw/landing-posters-tools, @pairdraw/vite-config)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `packages/docs/programmable/sdk/api/components/` | ready | 76 | 98 | wasm-bindgen | - |

## npm dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `vite` | 4 | - | none | Dev server or UI framework: keep in JS. |
| `js-base64` | 45 | ? | unknown |  |
| `@tauri-apps/api` | 12 | ? | unknown |  |
| `@vueuse/core` | 12 | ? | unknown |  |
| `fflate` | 12 | ? | unknown |  |
| `ai` | 11 | ? | unknown |  |
| `@noble/hashes` | 8 | ? | unknown |  |
| `entities` | 8 | ? | unknown |  |
| `dedent` | 7 | ? | unknown |  |
| `@tauri-apps/plugin-fs` | 6 | ? | unknown |  |
| `kysely` | 6 | ? | unknown |  |
| `parse5` | 5 | ? | unknown |  |
| `ufo` | 5 | ? | unknown |  |
| `@acemir/cssom` | 4 | ? | unknown |  |
| `@modelcontextprotocol/client` | 4 | ? | unknown |  |
| `@nanostores/i18n` | 4 | ? | unknown |  |
| `@playwright/test` | 4 | ? | unknown |  |
| `@valibot/to-json-schema` | 4 | ? | unknown |  |
| `@xmldom/xmldom` | 4 | ? | unknown |  |
| `culori` | 4 | ? | unknown |  |
| `yjs` | 4 | ? | unknown |  |
| `@ai-sdk/anthropic` | 3 | ? | unknown |  |
| `@ai-sdk/openai` | 3 | ? | unknown |  |
| `@codemirror/language` | 3 | ? | unknown |  |
| `@codemirror/view` | 3 | ? | unknown |  |
| `better-auth` | 3 | ? | unknown |  |
| `bun` | 3 | ? | unknown |  |
| `image-size` | 3 | ? | unknown |  |
| `lib0` | 3 | ? | unknown |  |
| `mdast-util-from-markdown` | 3 | ? | unknown |  |
| `svgpath` | 3 | ? | unknown |  |
| `twirlwind` | 3 | ? | unknown |  |
| `@agentclientprotocol/sdk` | 2 | ? | unknown |  |
| `@ai-sdk/google` | 2 | ? | unknown |  |
| `@ai-sdk/valibot` | 2 | ? | unknown |  |
| `@aws-sdk/client-s3` | 2 | ? | unknown |  |
| `@better-auth/passkey` | 2 | ? | unknown |  |
| `@hono/node-server` | 2 | ? | unknown |  |
| `@internationalized/date` | 2 | ? | unknown |  |
| `@lezer/highlight` | 2 | ? | unknown |  |
| `@lezer/javascript` | 2 | ? | unknown |  |
| `@modelcontextprotocol/server` | 2 | ? | unknown |  |
| `@oxlint/plugins` | 2 | ? | unknown |  |
| `@realfavicongenerator/generate-favicon` | 2 | ? | unknown |  |
| `@tauri-apps/plugin-dialog` | 2 | ? | unknown |  |
| `@tauri-apps/plugin-shell` | 2 | ? | unknown |  |
| `canvaskit-wasm` | 2 | ? | unknown |  |
| `esrap` | 2 | ? | unknown |  |
| `harfbuzzjs` | 2 | ? | unknown |  |
| `nanoevents` | 2 | ? | unknown |  |
| `pixelmatch` | 2 | ? | unknown |  |
| `pkg-types` | 2 | ? | unknown |  |
| `postcss-value-parser` | 2 | ? | unknown |  |
| `proper-lockfile` | 2 | ? | unknown |  |
| `shaders` | 2 | ? | unknown |  |
| `sucrase` | 2 | ? | unknown |  |
| `tailwindcss` | 2 | ? | unknown |  |
| `unplugin-icons` | 2 | ? | unknown |  |
| `vue` | 2 | ? | unknown |  |
| `yoga-layout` | 2 | ? | unknown |  |
| `@ai-sdk/deepseek` | 1 | ? | unknown |  |
| `@ai-sdk/harness` | 1 | ? | unknown |  |
| `@ai-sdk/harness-pi` | 1 | ? | unknown |  |
| `@ai-sdk/sandbox-just-bash` | 1 | ? | unknown |  |
| `@aws-sdk/s3-request-presigner` | 1 | ? | unknown |  |
| `@codemirror/autocomplete` | 1 | ? | unknown |  |
| `@codemirror/lint` | 1 | ? | unknown |  |
| `@codemirror/state` | 1 | ? | unknown |  |
| `@hpcc-js/wasm-zstd` | 1 | ? | unknown |  |
| `@iconify/utils` | 1 | ? | unknown |  |
| `@lezer/common` | 1 | ? | unknown |  |
| `@lobehub/icons-static-svg` | 1 | ? | unknown |  |
| `@nanostores/vue` | 1 | ? | unknown |  |
| `@openfeature/server-sdk` | 1 | ? | unknown |  |
| `@openrouter/ai-sdk-provider` | 1 | ? | unknown |  |
| `@publint/pack` | 1 | ? | unknown |  |
| `@realfavicongenerator/image-adapter-node` | 1 | ? | unknown |  |
| `@smithy/fetch-http-handler` | 1 | ? | unknown |  |
| `@stream-markdown/code` | 1 | ? | unknown |  |
| `@sveltejs/acorn-typescript` | 1 | ? | unknown |  |
| `@tailwindcss/node` | 1 | ? | unknown |  |
| `@tauri-apps/cli` | 1 | ? | unknown |  |
| `@tauri-apps/plugin-clipboard-manager` | 1 | ? | unknown |  |
| `@tauri-apps/plugin-opener` | 1 | ? | unknown |  |
| `@tauri-apps/plugin-os` | 1 | ? | unknown |  |
| `@trystero-p2p/mqtt` | 1 | ? | unknown |  |
| `@vue-email/render` | 1 | ? | unknown |  |
| `@vue/compiler-core` | 1 | ? | unknown |  |
| `agentfmt` | 1 | ? | unknown |  |
| `amaro` | 1 | ? | unknown |  |
| `bowser` | 1 | ? | unknown |  |
| `cloudflare-redirect-parser` | 1 | ? | unknown |  |
| `copy-to-clipboard` | 1 | ? | unknown |  |
| `css-tree` | 1 | ? | unknown |  |
| `cssesc` | 1 | ? | unknown |  |
| `destr` | 1 | ? | unknown |  |
| `elkjs` | 1 | ? | unknown |  |
| `fontoxpath` | 1 | ? | unknown |  |
| `franc` | 1 | ? | unknown |  |
| `gifenc` | 1 | ? | unknown |  |
| `hono-rate-limiter` | 1 | ? | unknown |  |
| `idb` | 1 | ? | unknown |  |
| `jison` | 1 | ? | unknown |  |
| `jsep` | 1 | ? | unknown |  |
| `jsondiffpatch` | 1 | ? | unknown |  |
| `jspdf` | 1 | ? | unknown |  |
| `knap` | 1 | ? | unknown |  |
| `mediabunny` | 1 | ? | unknown |  |
| `nodemailer` | 1 | ? | unknown |  |
| `opencc-js` | 1 | ? | unknown |  |
| `package-manager-detector` | 1 | ? | unknown |  |
| `pptxgenjs` | 1 | ? | unknown |  |
| `rbush` | 1 | ? | unknown |  |
| `storybook` | 1 | ? | unknown |  |
| `svg2pdf.js` | 1 | ? | unknown |  |
| `tinyexec` | 1 | ? | unknown |  |
| `unifont` | 1 | ? | unknown |  |
| `unist-util-visit` | 1 | ? | unknown |  |
| `unplugin-vue-components` | 1 | ? | unknown |  |
| `vite-plugin-pwa` | 1 | ? | unknown |  |
| `woff2-encoder` | 1 | ? | unknown |  |
| `workbox-core` | 1 | ? | unknown |  |
| `workbox-precaching` | 1 | ? | unknown |  |
| `workbox-routing` | 1 | ? | unknown |  |
| `y-protocols` | 1 | ? | unknown |  |
| `es-toolkit` | 187 | std, itertools | partial | Only the simple helpers have a std counterpart; merge, get, template, debounce and isEqual have none. |
| `valibot` | 156 | serde, garde | partial | Schemas become types plus validation; error messages will differ. |
| `hono` | 23 | axum | partial | Middleware ports by hand. |
| `citty` | 11 | clap | partial | clap is strict; minimist and yargs accept what clap rejects: record the argument shapes your CLI really gets. |
| `typescript` | 4 | oxc | partial | Parsing is covered. Type checking has no Rust equivalent. |
| `yaml` | 2 | saphyr, serde_yaml_ng | partial | Parsing is covered. No crate rewrites YAML while keeping comments and layout. |
| `fuse.js` | 1 | nucleo, fuzzy-matcher | partial | Scores and ranking order differ. |
| `pathe` | 11 | std::path, camino | good | Normalize to `/` separators. |
| `jose` | 9 | jsonwebtoken | good |  |
| `acorn` | 5 | oxc | good | oxc-parser is already a binding of the Rust crate. |
| `sharp` | 5 | image | good |  |
| `smol-toml` | 4 | toml | good |  |
| `ws` | 3 | tokio-tungstenite | good |  |
| `ofetch` | 2 | reqwest | good |  |
| `pg` | 2 | tokio-postgres, sqlx | good |  |
| `diff` | 1 | similar | good |  |

## Blocked

- `packages/core/src/io/formats/pdf/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `packages/design-jsx/src/render.ts`: Uses dynamic code (eval, code built at runtime or computed imports).
- `src/app/code/sandbox/worker/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `src/app/code/script/sandbox/worker/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `tools/checks/cloud-off/src/index.ts`: `vite` has no Rust equivalent.
- `vite/boot-splash/`: `vite` has no Rust equivalent.
- `vite/inline-script.ts`: `vite` has no Rust equivalent.
- `vite/server.ts`: `vite` has no Rust equivalent.

## Risk guide

- **String offsets and slicing** (High): Rust slices strings at UTF-8 byte offsets that fall on character boundaries. Convert offsets from the source's indexing units as needed and test with non-ASCII text.
- **Regex features the `regex` crate lacks** (High): Lookaround, backreferences and the `y` flag are not in the `regex` crate. Use `fancy-regex` for those patterns, or rewrite them, and test them on non-ASCII text: `\w`, `\b` and case-insensitive matching differ between engines even where a pattern compiles. JS `/i` without `u` never matches a non-ASCII letter to an ASCII one, Rust `(?i)` does (`ſ` matches `s`, the Kelvin sign `K` matches `k`): write `(?i-u)` or compare with `eq_ignore_ascii_case`.
- **Regexes built at runtime** (High): Patterns come from data or config, in the original language's regex syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic code (eval, code built at runtime, computed import)** (High): eval, code built and run at runtime, and computed imports have no Rust equivalent. Keep this part in the original language or replace it with an explicit registry.
- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Insertion-ordered maps and object keys** (Medium): JS Map, Set and object keys keep insertion order. `HashMap` does not: use `indexmap` wherever order reaches output. With serde_json's `preserve_order`, `Map::remove` swaps the last key into the hole: use `shift_remove` for JS `delete`. Sort with `js::sort` when a comparator can return NaN: the order then depends on V8's algorithm.
- **Exceptions** (Low): Represent source exceptions with `Result`. Preserve the original exception type and message when errors cross the bridge.
- **Async and promises** (Medium): Promises become futures. Bridge with napi-rs `async fn` or `wasm-bindgen-futures`, or keep the async shell in JS and port the sync core.
- **Generators** (Medium): Lazy generators become iterators, or return a collected Vec across the bridge.
- **Class inheritance** (Medium): Class hierarchies become traits plus composition; `instanceof` checks become enums.
- **Reflection and prototypes** (Medium): Proxy, Reflect, Symbol and prototype tricks need a redesign, not a translation.
- **Callback-shaped APIs** (Medium): Function-typed parameters and methods cross the bridge on every call. Keep boundaries coarse: pass data in, get data out.
- **Number semantics** (Low): JS numbers are f64; bitwise ops truncate to i32; parseInt is lenient. Pick Rust integer types deliberately. Printing differs: `${n}` gives `1e+21`, `1e-7` and `0` for -0 where Rust's `{}` does not, so use `js::number_to_string`. `Math.round` rounds halves up (-2.5 gives -2), Rust's `round` away from zero: use `js::math_round`. `toFixed` rounds exact halves up ((2.5).toFixed(0) is "3"), Rust's `{:.0}` to even.
- **JSON round-trips** (Low): JSON.stringify key order and number formatting must match `serde_json` output if the result is user-visible.
- **Clock and random numbers** (Low): Results that depend on the time or on random numbers differ on every run, so a plain recording cannot pin them down. Record with `record --pin-clock` (TS/JS with the napi bridge, Python): `Date.now()`, `new Date()` and `Math.random` (`time.time`, `datetime.now` and `random`) then return fixed values during record, diff and gate, and the port reads the same ones from `src/port/pinned.rs` (`now_ms()`, `random()`, a documented mulberry32). Or pass the time and the seed in as parameters.
- **Intl and locale-aware strings** (High): `Intl.Segmenter`, `Intl.Collator`, `normalize` and the `toLocale*` methods run on the engine's ICU data. ICU4X (`icu_segmenter`, `icu_collator`, `icu_normalizer`) covers them, but engines still differ at the edges: V8 splits a katakana compound such as "ドラゴンクエスト" with its CJK dictionary where ICU4X keeps it whole. Record CJK, Thai and accented inputs, and list a difference you accept in `known-diffs.jsonl`.
- **Date parsing** (High): `Date.parse` and `new Date(string)` accept implementation-defined formats: V8 takes `Wed, 25 Nov 2026 10:00:00 GMT`, `May 1, 21` and `Wed Sep 1 2021 08:43:51 (Coordinated Universal Time)`, rolls `2026-02-30` over to 2 March, and reads a date-time without a zone in local time. No crate parses the same set. Port the formats the data really holds, and test them with a generator of date strings, not only the recorded cases: dates inside other encodings rarely come out of `record` or `fuzz`.
- **URL and encoding APIs** (Medium): `new URL` and `URLSearchParams` follow the WHATWG URL standard: the `url` crate does too (`host` with a default port dropped, IDNA to Punycode, `query_pairs` for `searchParams`). `atob` validates its input before decoding, `TextDecoder` replaces bad UTF-8 and drops a leading BOM, `btoa` takes Latin-1: port each exactly, and record malformed inputs.
- **State outside the arguments (globals, environment)** (Medium): A function that reads or changes a module, package or global variable, or reads the environment, does not depend on its arguments alone: a port owns a second copy of the variable (other code of the source module no longer sees its changes) and a recording holds this machine's value. `bridge` keeps such an export in the source language; port it together with the state, or pass the state in as a parameter.

## Whole app

Shape: **server**.

| Entry point | Kind | Found from |
| --- | --- | --- |
| `packages/cli/bin/pairdraw.js` | cli | `#!/usr/bin/env node` at packages/cli/bin/pairdraw.js:1 |
| `packages/cloud/src/runtime/node/admin.ts` | cli | `#!/usr/bin/env node` at packages/cloud/src/runtime/node/admin.ts:1 |
| `packages/cloud/src/runtime/node/ai-relay/main.ts` | cli | `#!/usr/bin/env node` at packages/cloud/src/runtime/node/ai-relay/main.ts:1 |
| `packages/cloud/src/runtime/node/listen.ts` | server | `createServer(` at packages/cloud/src/runtime/node/listen.ts:12 |
| `packages/cloud/src/runtime/node/main.ts` | cli | `#!/usr/bin/env node` at packages/cloud/src/runtime/node/main.ts:1 |
| `packages/harness/src/stdio.ts` | cli | `#!/usr/bin/env node` at packages/harness/src/stdio.ts:1 |
| `packages/mcp/src/connect.ts` | cli | `#!/usr/bin/env node` at packages/mcp/src/connect.ts:1 |
| `packages/mcp/src/index.ts` | cli | `#!/usr/bin/env node` at packages/mcp/src/index.ts:1 |
| `packages/mcp/src/server/lifecycle.ts` | server | `createServer(` at packages/mcp/src/server/lifecycle.ts:38 |
| `packages/mcp/src/stdio.ts` | cli | `#!/usr/bin/env node` at packages/mcp/src/stdio.ts:1 |
| `packages/vue/src/canvas/islands/IslandShader.vue` | server | `.listen(` at packages/vue/src/canvas/islands/IslandShader.vue:47 |
| `packages/vue/src/canvas/surface/shader/frames.ts` | server | `listen(image, listener)` at packages/vue/src/canvas/surface/shader/frames.ts:27 |
| `src/app/ai/skills/builtin/brand/scripts/extract-colors.cjs` | cli | `#!/usr/bin/env node` at src/app/ai/skills/builtin/brand/scripts/extract-colors.cjs:1 |
| `src/app/ai/skills/builtin/brand/scripts/inject-brand-context.cjs` | cli | `#!/usr/bin/env node` at src/app/ai/skills/builtin/brand/scripts/inject-brand-context.cjs:1 |
| `src/app/ai/skills/builtin/brand/scripts/sync-brand-to-tokens.cjs` | cli | `#!/usr/bin/env node` at src/app/ai/skills/builtin/brand/scripts/sync-brand-to-tokens.cjs:1 |
| `src/app/ai/skills/builtin/brand/scripts/validate-asset.cjs` | cli | `#!/usr/bin/env node` at src/app/ai/skills/builtin/brand/scripts/validate-asset.cjs:1 |
| `src/app/ai/skills/builtin/design-system/scripts/embed-tokens.cjs` | cli | `#!/usr/bin/env node` at src/app/ai/skills/builtin/design-system/scripts/embed-tokens.cjs:1 |
| `src/app/ai/skills/builtin/design-system/scripts/generate-tokens.cjs` | cli | `#!/usr/bin/env node` at src/app/ai/skills/builtin/design-system/scripts/generate-tokens.cjs:1 |
| `src/app/ai/skills/builtin/design-system/scripts/validate-tokens.cjs` | cli | `#!/usr/bin/env node` at src/app/ai/skills/builtin/design-system/scripts/validate-tokens.cjs:1 |
| `src/app/browser/node/load.ts` | server | `.listen(` at src/app/browser/node/load.ts:67 |
| `src/app/browser/window.ts` | server | `.listen(` at src/app/browser/window.ts:32 |
| `src/app/runtime/sandbox-frame.ts` | server | `.listen(` at src/app/runtime/sandbox-frame.ts:100 |

### Every dependency

| Dependency | Declared | Used by | Rust | Fit | Note |
| --- | --- | --- | --- | --- | --- |
| `vite` | yes | 4 | - | none | Dev server or UI framework: keep in JS. |
| `@vueuse/core` | yes | 158 | ? | unknown |  |
| `reka-ui` | yes | 98 | ? | unknown |  |
| `tailwind-variants` | yes | 89 | ? | unknown |  |
| `storybook` | no | 82 | ? | unknown |  |
| `js-base64` | yes | 55 | ? | unknown |  |
| `@tauri-apps/api` | yes | 30 | ? | unknown |  |
| `ai` | yes | 23 | ? | unknown |  |
| `@tauri-apps/plugin-fs` | yes | 14 | ? | unknown |  |
| `fflate` | yes | 14 | ? | unknown |  |
| `dedent` | yes | 11 | ? | unknown |  |
| `@tauri-apps/plugin-dialog` | yes | 9 | ? | unknown |  |
| `@noble/hashes` | yes | 8 | ? | unknown |  |
| `entities` | yes | 8 | ? | unknown |  |
| `@codemirror/view` | yes | 7 | ? | unknown |  |
| `ufo` | yes | 7 | ? | unknown |  |
| `kysely` | yes | 6 | ? | unknown |  |
| `@codemirror/autocomplete` | yes | 5 | ? | unknown |  |
| `@codemirror/language` | yes | 5 | ? | unknown |  |
| `@codemirror/state` | yes | 5 | ? | unknown |  |
| `@modelcontextprotocol/client` | no | 5 | ? | unknown |  |
| `@nanostores/i18n` | yes | 5 | ? | unknown |  |
| `@nanostores/vue` | yes | 5 | ? | unknown |  |
| `@tanstack/vue-table` | yes | 5 | ? | unknown |  |
| `@tauri-apps/plugin-shell` | yes | 5 | ? | unknown |  |
| `@unhead/vue` | yes | 5 | ? | unknown |  |
| `@valibot/to-json-schema` | yes | 5 | ? | unknown |  |
| `parse5` | yes | 5 | ? | unknown |  |
| `yjs` | yes | 5 | ? | unknown |  |
| `@acemir/cssom` | yes | 4 | ? | unknown |  |
| `@ai-sdk/valibot` | yes | 4 | ? | unknown |  |
| `@codemirror/commands` | yes | 4 | ? | unknown |  |
| `@playwright/test` | yes | 4 | ? | unknown |  |
| `@xmldom/xmldom` | yes | 4 | ? | unknown |  |
| `canvaskit-wasm` | yes | 4 | ? | unknown |  |
| `culori` | yes | 4 | ? | unknown |  |
| `mdast-util-from-markdown` | yes | 4 | ? | unknown |  |
| `tailwindcss` | yes | 4 | ? | unknown |  |
| `@ai-sdk/anthropic` | yes | 3 | ? | unknown |  |
| `@ai-sdk/openai` | yes | 3 | ? | unknown |  |
| `@codemirror/lint` | yes | 3 | ? | unknown |  |
| `@internationalized/date` | yes | 3 | ? | unknown |  |
| `better-auth` | yes | 3 | ? | unknown |  |
| `bun` | no | 3 | ? | unknown |  |
| `harfbuzzjs` | yes | 3 | ? | unknown |  |
| `image-size` | yes | 3 | ? | unknown |  |
| `lib0` | yes | 3 | ? | unknown |  |
| `motion-v` | yes | 3 | ? | unknown |  |
| `shaders` | yes | 3 | ? | unknown |  |
| `svgpath` | yes | 3 | ? | unknown |  |
| `tailwind-merge` | yes | 3 | ? | unknown |  |
| `twirlwind` | yes | 3 | ? | unknown |  |
| `vee-validate` | yes | 3 | ? | unknown |  |
| `@agentclientprotocol/sdk` | no | 2 | ? | unknown |  |
| `@ai-sdk/google` | yes | 2 | ? | unknown |  |
| `@atlaskit/pragmatic-drag-and-drop` | yes | 2 | ? | unknown |  |
| `@atlaskit/pragmatic-drag-and-drop-hitbox` | yes | 2 | ? | unknown |  |
| `@aws-sdk/client-s3` | yes | 2 | ? | unknown |  |
| `@better-auth/passkey` | yes | 2 | ? | unknown |  |
| `@hono/node-server` | yes | 2 | ? | unknown |  |
| `@lezer/highlight` | yes | 2 | ? | unknown |  |
| `@lezer/javascript` | yes | 2 | ? | unknown |  |
| `@modelcontextprotocol/server` | yes | 2 | ? | unknown |  |
| `@oxlint/plugins` | no | 2 | ? | unknown |  |
| `@realfavicongenerator/generate-favicon` | yes | 2 | ? | unknown |  |
| `esrap` | yes | 2 | ? | unknown |  |
| `knap` | yes | 2 | ? | unknown |  |
| `nanoevents` | yes | 2 | ? | unknown |  |
| `nanostores` | yes | 2 | ? | unknown |  |
| `pixelmatch` | yes | 2 | ? | unknown |  |
| `pkg-types` | yes | 2 | ? | unknown |  |
| `postcss-value-parser` | yes | 2 | ? | unknown |  |
| `proper-lockfile` | yes | 2 | ? | unknown |  |
| `sucrase` | yes | 2 | ? | unknown |  |
| `unplugin-icons` | yes | 2 | ? | unknown |  |
| `vue` | yes | 2 | ? | unknown |  |
| `y-protocols` | yes | 2 | ? | unknown |  |
| `yoga-layout` | yes | 2 | ? | unknown |  |
| `@ai-sdk/deepseek` | yes | 1 | ? | unknown |  |
| `@ai-sdk/harness` | yes | 1 | ? | unknown |  |
| `@ai-sdk/harness-pi` | yes | 1 | ? | unknown |  |
| `@ai-sdk/sandbox-just-bash` | yes | 1 | ? | unknown |  |
| `@ai-sdk/vue` | yes | 1 | ? | unknown |  |
| `@aws-sdk/s3-request-presigner` | yes | 1 | ? | unknown |  |
| `@codemirror/lang-css` | yes | 1 | ? | unknown |  |
| `@codemirror/lang-html` | yes | 1 | ? | unknown |  |
| `@codemirror/lang-javascript` | yes | 1 | ? | unknown |  |
| `@codemirror/lang-json` | yes | 1 | ? | unknown |  |
| `@codemirror/merge` | yes | 1 | ? | unknown |  |
| `@codemirror/search` | yes | 1 | ? | unknown |  |
| `@floating-ui/vue` | yes | 1 | ? | unknown |  |
| `@hpcc-js/wasm-zstd` | yes | 1 | ? | unknown |  |
| `@iconify-json/lucide` | yes | 1 | ? | unknown |  |
| `@iconify/utils` | yes | 1 | ? | unknown |  |
| `@lezer/common` | yes | 1 | ? | unknown |  |
| `@lobehub/icons-static-svg` | no | 1 | ? | unknown |  |
| `@openfeature/server-sdk` | yes | 1 | ? | unknown |  |
| `@openrouter/ai-sdk-provider` | yes | 1 | ? | unknown |  |
| `@publint/pack` | yes | 1 | ? | unknown |  |
| `@realfavicongenerator/image-adapter-node` | yes | 1 | ? | unknown |  |
| `@smithy/fetch-http-handler` | yes | 1 | ? | unknown |  |
| `@stream-markdown/code` | yes | 1 | ? | unknown |  |
| `@sveltejs/acorn-typescript` | yes | 1 | ? | unknown |  |
| `@tailwindcss/node` | yes | 1 | ? | unknown |  |
| `@tauri-apps/cli` | yes | 1 | ? | unknown |  |
| `@tauri-apps/plugin-clipboard-manager` | yes | 1 | ? | unknown |  |
| `@tauri-apps/plugin-notification` | yes | 1 | ? | unknown |  |
| `@tauri-apps/plugin-opener` | yes | 1 | ? | unknown |  |
| `@tauri-apps/plugin-os` | yes | 1 | ? | unknown |  |
| `@tauri-apps/plugin-process` | yes | 1 | ? | unknown |  |
| `@tauri-apps/plugin-updater` | yes | 1 | ? | unknown |  |
| `@trystero-p2p/mqtt` | yes | 1 | ? | unknown |  |
| `@vue-email/components` | yes | 1 | ? | unknown |  |
| `@vue-email/render` | yes | 1 | ? | unknown |  |
| `@vue/compiler-core` | no | 1 | ? | unknown |  |
| `agentfmt` | yes | 1 | ? | unknown |  |
| `amaro` | yes | 1 | ? | unknown |  |
| `bowser` | yes | 1 | ? | unknown |  |
| `cloudflare-redirect-parser` | no | 1 | ? | unknown |  |
| `copy-to-clipboard` | yes | 1 | ? | unknown |  |
| `css-tree` | yes | 1 | ? | unknown |  |
| `cssesc` | yes | 1 | ? | unknown |  |
| `destr` | yes | 1 | ? | unknown |  |
| `elkjs` | yes | 1 | ? | unknown |  |
| `fontoxpath` | yes | 1 | ? | unknown |  |
| `franc` | no | 1 | ? | unknown |  |
| `gifenc` | yes | 1 | ? | unknown |  |
| `hono-rate-limiter` | yes | 1 | ? | unknown |  |
| `idb` | yes | 1 | ? | unknown |  |
| `jison` | yes | 1 | ? | unknown |  |
| `jsep` | yes | 1 | ? | unknown |  |
| `jsondiffpatch` | yes | 1 | ? | unknown |  |
| `jspdf` | yes | 1 | ? | unknown |  |
| `mdast-util-gfm` | yes | 1 | ? | unknown |  |
| `mdast-util-to-string` | yes | 1 | ? | unknown |  |
| `mediabunny` | yes | 1 | ? | unknown |  |
| `micromark-extension-gfm` | yes | 1 | ? | unknown |  |
| `nodemailer` | yes | 1 | ? | unknown |  |
| `opencc-js` | yes | 1 | ? | unknown |  |
| `package-manager-detector` | yes | 1 | ? | unknown |  |
| `partial-json` | yes | 1 | ? | unknown |  |
| `pptxgenjs` | yes | 1 | ? | unknown |  |
| `qrcode` | yes | 1 | ? | unknown |  |
| `rbush` | yes | 1 | ? | unknown |  |
| `svg2pdf.js` | yes | 1 | ? | unknown |  |
| `tinyexec` | yes | 1 | ? | unknown |  |
| `tinykeys` | yes | 1 | ? | unknown |  |
| `unifont` | yes | 1 | ? | unknown |  |
| `unist-util-visit` | no | 1 | ? | unknown |  |
| `unplugin-vue-components` | yes | 1 | ? | unknown |  |
| `vite-plugin-pwa` | yes | 1 | ? | unknown |  |
| `vue-stream-markdown` | yes | 1 | ? | unknown |  |
| `woff2-encoder` | yes | 1 | ? | unknown |  |
| `workbox-core` | no | 1 | ? | unknown |  |
| `workbox-precaching` | no | 1 | ? | unknown |  |
| `workbox-routing` | no | 1 | ? | unknown |  |
| `y-indexeddb` | yes | 1 | ? | unknown |  |
| `@better-auth/core` | yes | 0 | ? | unknown |  |
| `@better-auth/utils` | yes | 0 | ? | unknown |  |
| `@earendil-works/pi-tui` | yes | 0 | ? | unknown |  |
| `@iconify/vue` | yes | 0 | ? | unknown |  |
| `@tailwindcss/vite` | yes | 0 | ? | unknown |  |
| `happy-dom` | yes | 0 | ? | unknown |  |
| `vue-router` | yes | 0 | ? | unknown |  |
| `es-toolkit` | yes | 271 | std, itertools | partial | Only the simple helpers have a std counterpart; merge, get, template, debounce and isEqual have none. |
| `valibot` (also `zod`) | yes | 213 | serde, garde | partial | Schemas become types plus validation; error messages will differ. |
| `hono` | yes | 23 | axum | partial | Middleware ports by hand. |
| `citty` | yes | 11 | clap | partial | clap is strict; minimist and yargs accept what clap rejects: record the argument shapes your CLI really gets. |
| `typescript` | yes | 4 | oxc | partial | Parsing is covered. Type checking has no Rust equivalent. |
| `yaml` | yes | 3 | saphyr, serde_yaml_ng | partial | Parsing is covered. No crate rewrites YAML while keeping comments and layout. |
| `fuse.js` | yes | 1 | nucleo, fuzzy-matcher | partial | Scores and ranking order differ. |
| `pathe` | yes | 18 | std::path, camino | good | Normalize to `/` separators. |
| `jose` | yes | 9 | jsonwebtoken | good |  |
| `acorn` | yes | 5 | oxc | good | oxc-parser is already a binding of the Rust crate. |
| `sharp` | yes | 5 | image | good |  |
| `smol-toml` | yes | 4 | toml | good |  |
| `ws` | yes | 3 | tokio-tungstenite | good |  |
| `diff` | yes | 2 | similar | good |  |
| `ofetch` | yes | 2 | reqwest | good |  |
| `pg` | yes | 2 | tokio-postgres, sqlx | good |  |

### Pieces, in port order

- wave 0: `desktop/src/system/` (2382 lines)
- wave 0: `extensions/chrome/build.ts` (41 lines)
- wave 0: `extensions/chrome/src/i18n.ts` (23 lines)
- wave 0: `extensions/chrome/src/notice.ts` (27 lines)
- wave 0: `extensions/chrome/src/picker.ts` (118 lines)
- wave 0: `extensions/chrome/src/schema.ts` (17 lines)
- wave 0: `extensions/vscode/build.ts` (38 lines)
- wave 0: `extensions/vscode/src/embed/` (224 lines)
- wave 0: `knip.ts` (190 lines)
- wave 0: `packages/cli/bin/` (2 lines)
- wave 0: `packages/cli/src/format.ts` (84 lines)
- wave 0: `packages/cli/src/input.ts` (7 lines)
- wave 0: `packages/cli/src/library/` (136 lines)
- wave 0: `packages/cloud/src/contract/`, `packages/cloud/src/contract/admin/`, tangled: one piece (1802 lines)
- wave 0: `packages/cloud/src/server/objects/` (84 lines)
- wave 0: `packages/cloud/src/server/worker/` (56 lines)
- wave 0: `packages/core/src/ai/` (671 lines)
- wave 0: `packages/core/src/cache/` (181 lines)
- wave 0: `packages/core/src/layout/arrange/` (866 lines)
- wave 0: `packages/core/src/profiler/frame/` (225 lines)
- wave 0: `packages/core/src/tools/calc/` (113 lines)
- wave 0: `packages/core/src/tools/prompts/` (3 lines)
- wave 0: `packages/core/src/xpath.ts` (286 lines)
- wave 0: `packages/design-jsx/src/cooperative.ts` (33 lines)
- wave 0: `packages/design-jsx/src/definitions.ts` (249 lines)
- wave 0: `packages/design-jsx/src/enums.ts` (153 lines)
- wave 0: `packages/design-jsx/src/mini-react.ts` (20 lines)
- wave 0: `packages/design-jsx/src/reconcile.ts` (108 lines)
- wave 0: `packages/design-jsx/src/reference/` (46 lines)
- wave 0: `packages/design-jsx/src/refs.ts` (33 lines)
- wave 0: `packages/design-jsx/src/transform.ts` (56 lines)
- wave 0: `packages/docs/programmable/sdk/api/components/` (76 lines)
- wave 0: `packages/dom-css/src/cssom/` (51 lines)
- wave 0: `packages/dom-css/src/runtime/css/` (96 lines)
- wave 0: `packages/drawio/src/inflate.ts` (46 lines)
- wave 0: `packages/drawio/src/model.ts` (49 lines)
- wave 0: `packages/drawio/src/xml.ts` (32 lines)
- wave 0: `packages/emit/src/estree.ts` (154 lines)
- wave 0: `packages/fig/src/document/component/` (187 lines)
- wave 0: `packages/fig/src/node-change/font/` (195 lines)
- wave 0: `packages/fig/src/node-change/instance/` (92 lines)
- wave 0: `packages/fig/src/node-change/instance/linkage/` (76 lines)
- wave 0: `packages/fig/src/node-change/path/` (185 lines)
- wave 0: `packages/fig/src/node-classification.ts` (28 lines)
- wave 0: `packages/fig/src/schema.ts` (30 lines)
- wave 0: `packages/fig/src/source-metadata.ts` (129 lines)
- wave 0: `packages/fig/src/thumbnail.ts` (131 lines)
- wave 0: `packages/fig/src/zip.ts` (190 lines)
- wave 0: `packages/harness/src/output.ts` (9 lines)
- wave 0: `packages/harness/src/protocol.ts` (176 lines)
- wave 0: `packages/harness/src/typescript-dependencies.ts` (21 lines)
- wave 0: `packages/kiwi/src/schema-runtime/` (1094 lines)
- wave 0: `packages/mcp/src/auth.ts` (17 lines)
- wave 0: `packages/mcp/src/json.ts` (1 line)
- wave 0: `packages/mcp/src/result.ts` (45 lines)
- wave 0: `packages/mcp/src/root.ts` (4 lines)
- wave 0: `packages/mcp/src/rpc-types.ts` (5 lines)
- wave 0: `packages/mermaid/src/upstream/` (1095 lines)
- wave 0: `packages/pen/src/jsonc.ts` (65 lines)
- wave 0: `packages/pen/src/placement.ts` (64 lines)
- wave 0: `packages/pen/src/written-nodes.ts` (12 lines)
- wave 0: `packages/scene-graph/src/asset-keys.ts` (10 lines)
- wave 0: `packages/scene-graph/src/export-format.ts` (21 lines)
- wave 0: `packages/scene-graph/src/export-scale.ts` (8 lines)
- wave 0: `packages/scene-graph/src/fig-compression.ts` (3 lines)
- wave 0: `packages/scene-graph/src/font-style.ts` (117 lines)
- wave 0: `packages/scene-graph/src/naming.ts` (7 lines)
- wave 0: `packages/scene-graph/src/order-keys.ts` (114 lines)
- wave 0: `packages/scene-graph/src/primitives/` (48 lines)
- wave 0: `packages/scene-graph/src/random.ts` (24 lines)
- wave 0: `packages/scene-graph/src/undo.ts` (265 lines)
- wave 0: `packages/scene-graph/src/variant-name.ts` (14 lines)
- wave 0: `packages/scene-graph/src/yield.ts` (16 lines)
- wave 0: `packages/vue/src/controls/number-expression/` (135 lines)
- wave 0: `packages/vue/src/i18n/locales/de/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/es/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/fr/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/id/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/it/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/ja/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/pl/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/ru/` (81 lines)
- wave 0: `packages/vue/src/i18n/locales/zh-cn/` (81 lines)
- wave 0: `packages/vue/src/shared/search/` (12 lines)
- wave 0: `packages/web-capture/src/limits.ts` (8 lines)
- wave 0: `packages/web-capture/src/record.ts` (6 lines)
- wave 0: `packages/web-capture/src/types.ts` (19 lines)
- wave 0: `packages/web-capture/src/urls.ts` (21 lines)
- wave 0: `public/oauth/` (11 lines)
- wave 0: `src/app/ai/skills/builtin-loaders/brand/` (46 lines)
- wave 0: `src/app/ai/skills/builtin-loaders/break-ui/` (8 lines)
- wave 0: `src/app/ai/skills/builtin-loaders/design-system/` (30 lines)
- wave 0: `src/app/ai/skills/builtin-loaders/emil-design-eng/` (18 lines)
- wave 0: `src/app/ai/skills/builtin-loaders/frontend-design/` (14 lines)
- wave 0: `src/app/ai/skills/builtin-loaders/learn-taste/` (6 lines)
- wave 0: `src/app/ai/skills/builtin-loaders/mobile-native/` (6 lines)
- wave 0: `src/app/ai/skills/builtin/brand/scripts/` (1046 lines)
- wave 0: `src/app/ai/skills/builtin/design-system/scripts/` (372 lines)
- wave 0: `src/app/automation/mcp/clients/json/` (388 lines)
- wave 0: `src/app/automation/tool-access/` (3 lines)
- wave 0: `src/app/collab/tree/` (235 lines)
- wave 0: `src/app/document/` (90 lines)
- wave 0: `src/app/editor/` (212 lines)
- wave 0: `src/app/http/` (1 line)
- wave 0: `src/app/shell/markdown/` (27 lines)
- wave 0: `src/app/shell/wheel/` (60 lines)
- wave 0: `src/app/storage/idb/` (113 lines)
- wave 0: `src/components/navigation/` (33 lines)
- wave 0: `src/components/ui/` (3 lines)
- wave 0: `src/sw.ts` (18 lines)
- wave 0: `src/theme/`, `src/theme/paint/`, `src/theme/panel/field/`, tangled: one piece (796 lines)
- wave 0: `src/theme/binding/` (49 lines)
- wave 0: `src/theme/button/` (139 lines)
- wave 0: `src/theme/canvas/` (33 lines)
- wave 0: `src/theme/cloud-portal/` (115 lines)
- wave 0: `src/theme/cloud/` (185 lines)
- wave 0: `src/theme/code/` (224 lines)
- wave 0: `src/theme/collaboration/avatar/` (49 lines)
- wave 0: `src/theme/collapsible/` (16 lines)
- wave 0: `src/theme/date/` (23 lines)
- wave 0: `src/theme/editor/` (30 lines)
- wave 0: `src/theme/embed/` (13 lines)
- wave 0: `src/theme/figjam/` (29 lines)
- wave 0: `src/theme/list/` (33 lines)
- wave 0: `src/theme/markdown/` (7 lines)
- wave 0: `src/theme/motion/` (37 lines)
- wave 0: `src/theme/panel/` (105 lines)
- wave 0: `src/theme/settings/toolbar/` (30 lines)
- wave 0: `src/theme/shader-mode/` (36 lines)
- wave 0: `src/theme/slides/` (62 lines)
- wave 0: `src/theme/table/` (18 lines)
- wave 0: `src/theme/tabs/` (22 lines)
- wave 0: `src/theme/toggle/` (31 lines)
- wave 0: `src/theme/variables/` (120 lines)
- wave 0: `tools/checks/architecture/src/steiger-rules/` (1013 lines)
- wave 0: `tools/checks/cloud-off/src/modules.ts` (28 lines)
- wave 0: `tools/checks/docs/src/guides.ts` (48 lines)
- wave 0: `tools/checks/docs/src/integrity.ts` (244 lines)
- wave 0: `tools/checks/i18n/src/quality.ts` (14 lines)
- wave 0: `tools/checks/lint/src/rules/` (1639 lines)
- wave 0: `tools/checks/lint/src/rules/quality/` (1293 lines)
- wave 0: `tools/checks/lint/src/rules/vue/` (730 lines)
- wave 0: `tools/checks/lint/src/support/` (364 lines)
- wave 0: `tools/checks/package-quality/src/packages.ts` (4 lines)
- wave 0: `tools/checks/package-quality/src/timing.ts` (19 lines)
- wave 0: `tools/checks/secret-scan/src/scan.ts` (25 lines)
- wave 0: `tools/checks/test-homes/src/homes.ts` (66 lines)
- wave 0: `tools/checks/test-types/src/index.ts` (49 lines)
- wave 0: `tools/checks/type-shapes/src/files.ts` (26 lines)
- wave 0: `tools/ci/policy/src/cloud-inputs.ts` (61 lines)
- wave 0: `tools/ci/policy/src/commit-attribution.ts` (29 lines)
- wave 0: `tools/ci/policy/src/policy.ts` (82 lines)
- wave 0: `tools/ci/policy/src/verified-tree/` (99 lines)
- wave 0: `tools/ci/pr-review-guidance/src/index.ts` (191 lines)
- wave 0: `tools/dev/navigation-benchmark/src/chromium-trace.ts` (50 lines)
- wave 0: `tools/dev/navigation-benchmark/src/scenario.ts` (62 lines)
- wave 0: `tools/dev/unit-tests/src/shards.ts` (119 lines)
- wave 0: `tools/generate/authoring-reference/src/check.ts` (12 lines)
- wave 0: `tools/generate/authoring-reference/src/generate.ts` (3 lines)
- wave 0: `tools/generate/brand/src/config.ts` (87 lines)
- wave 0: `tools/generate/builtin-skills/src/check.ts` (11 lines)
- wave 0: `tools/generate/builtin-skills/src/generate.ts` (4 lines)
- wave 0: `tools/generate/builtin-skills/src/skills.ts` (142 lines)
- wave 0: `tools/generate/demo/src/ensure.ts` (79 lines)
- wave 0: `tools/generate/emoji-metrics/src/cmap.ts` (94 lines)
- wave 0: `tools/generate/emoji-metrics/src/sfnt.ts` (54 lines)
- wave 0: `tools/generate/landing-posters/src/capture.ts` (107 lines)
- wave 0: `tools/generate/landing-posters/src/fingerprint.ts` (48 lines)
- wave 0: `tools/generate/landing-posters/src/generate.ts` (70 lines)
- wave 0: `tools/generate/landing-posters/src/targets.ts` (36 lines)
- wave 0: `tools/generate/mermaid-sources/src/checksums.ts` (12 lines)
- wave 0: `tools/generate/mermaid-sources/src/extract.ts` (26 lines)
- wave 0: `tools/generate/mermaid-sources/src/releases.ts` (39 lines)
- wave 0: `tools/generate/mermaid-sources/src/sources.ts` (46 lines)
- wave 0: `tools/generate/visual-oracles/src/commands/` (64 lines)
- wave 0: `tools/generate/visual-oracles/src/document/` (224 lines)
- wave 0: `tools/generate/visual-oracles/src/image/` (5 lines)
- wave 0: `tools/release/package-artifacts/src/json.ts` (17 lines)
- wave 0: `tools/release/package-artifacts/src/process.ts` (61 lines)
- wave 0: `tools/release/release-packages/src/changelog/` (403 lines)
- wave 0: `tools/release/release-packages/src/native/` (793 lines)
- wave 0: `tools/release/release-packages/src/version.ts` (13 lines)
- wave 0: `vite/aliases.ts` (109 lines)
- wave 0: `vite/boot-splash/` (119 lines)
- wave 0: `vite/cloud-site.ts` (17 lines)
- wave 0: `vite/empty-node-module.ts` (1 line)
- wave 0: `vite/icons.ts` (13 lines)
- wave 0: `vite/import-path-transform.ts` (10 lines)
- wave 0: `vite/node-process.ts` (2 lines)
- wave 0: `vite/pwa/` (42 lines)
- wave 0: `vite/raw-markdown.ts` (12 lines)
- wave 0: `vite/server.ts` (44 lines)
- wave 0: `wdio.conf.ts` (41 lines)
- wave 1: `extensions/chrome/src/messages.ts` (5 lines)
- wave 1: `extensions/vscode/src/webview/` (216 lines)
- wave 1: `packages/cli/src/app/` (295 lines)
- wave 1: `packages/cli/src/options.ts` (34 lines)
- wave 1: `packages/cloud/src/email/` (415 lines)
- wave 1: `packages/core/src/canvas/paths/` (456 lines)
- wave 1: `packages/core/src/profiler/` (671 lines)
- wave 1: `packages/design-jsx/src/component-properties.ts`, `packages/design-jsx/src/overrides/`, `packages/design-jsx/src/paints.ts`, `packages/design-jsx/src/props-overrides.ts`, `packages/design-jsx/src/schema.ts`, `packages/design-jsx/src/tree.ts`, `packages/design-jsx/src/variables/`, tangled: one piece (2259 lines)
- wave 1: `packages/design-jsx/src/effects.ts` (129 lines)
- wave 1: `packages/design-jsx/src/figjam-text.ts` (29 lines)
- wave 1: `packages/dom-css/src/behaviours/`, `packages/dom-css/src/behaviours/states/`, `packages/dom-css/src/export/`, `packages/dom-css/src/export/components/`, `packages/dom-css/src/export/components/react/`, `packages/dom-css/src/export/storybook/`, `packages/dom-css/src/tokens/`, `packages/dom-css/src/types.ts`, tangled: one piece (8063 lines)
- wave 1: `packages/drawio/src/embedded.ts` (77 lines)
- wave 1: `packages/drawio/src/style.ts` (25 lines)
- wave 1: `packages/emit/src/jsx.ts` (100 lines)
- wave 1: `packages/emit/src/vue.ts` (115 lines)
- wave 1: `packages/fig/src/archive.ts` (269 lines)
- wave 1: `packages/fig/src/fonts.ts` (65 lines)
- wave 1: `packages/fig/src/node-change/`, `packages/fig/src/node-change/derived-text/`, `packages/fig/src/node-change/export/`, `packages/fig/src/node-change/export/assignments/`, `packages/fig/src/node-change/generated/`, `packages/fig/src/node-change/style/`, `packages/fig/src/node-change/text/`, `packages/fig/src/node-change/variable/`, `packages/fig/src/node-change/vector/`, tangled: one piece (8483 lines)
- wave 1: `packages/harness/src/backends/` (188 lines)
- wave 1: `packages/kiwi/src/fig/` (1226 lines)
- wave 1: `packages/mcp/src/browser-rpc.ts` (404 lines)
- wave 1: `packages/mcp/src/skill/`, `packages/mcp/src/tool/`, tangled: one piece (1414 lines)
- wave 1: `packages/mermaid/src/source.ts` (37 lines)
- wave 1: `packages/pen/src/schema.ts` (311 lines)
- wave 1: `packages/scene-graph/src/ids.ts` (19 lines)
- wave 1: `packages/scene-graph/src/matrix.ts` (92 lines)
- wave 1: `packages/scene-graph/src/script/` (44 lines)
- wave 1: `packages/vue/src/i18n/messages/` (3568 lines)
- wave 1: `packages/vue/src/i18n/messages/cloud/` (843 lines)
- wave 1: `packages/vue/src/i18n/messages/variables/` (194 lines)
- wave 1: `packages/web-capture/src/sanitize.ts` (98 lines)
- wave 1: `packages/web-capture/src/schema.ts` (57 lines)
- wave 1: `packages/web-capture/src/styles.ts` (157 lines)
- wave 1: `src/app/document/autosave/` (81 lines)
- wave 1: `src/app/tauri/` (287 lines)
- wave 1: `src/theme/chat/` (470 lines)
- wave 1: `src/theme/chat/agent/` (50 lines)
- wave 1: `src/theme/collaboration/` (125 lines)
- wave 1: `src/theme/dialog/` (40 lines)
- wave 1: `src/theme/feedback/` (189 lines)
- wave 1: `src/theme/home/` (164 lines)
- wave 1: `src/theme/input/` (123 lines)
- wave 1: `src/theme/mobile/` (54 lines)
- wave 1: `src/theme/select/` (185 lines)
- wave 1: `src/theme/settings/` (57 lines)
- wave 1: `src/theme/settings/ai-setup/` (19 lines)
- wave 1: `tools/checks/cloud-off/src/index.ts` (33 lines)
- wave 1: `tools/checks/docs/src/check.ts` (89 lines)
- wave 1: `tools/checks/lint/src/plugin.ts` (499 lines)
- wave 1: `tools/checks/package-quality/src/checks/` (224 lines)
- wave 1: `tools/checks/secret-scan/src/index.ts` (16 lines)
- wave 1: `tools/checks/test-homes/src/index.ts` (21 lines)
- wave 1: `tools/checks/type-shapes/src/index.ts` (93 lines)
- wave 1: `tools/ci/policy/src/classify.ts` (48 lines)
- wave 1: `tools/ci/policy/src/gate.ts` (8 lines)
- wave 1: `tools/dev/unit-tests/src/run.ts` (46 lines)
- wave 1: `tools/generate/brand/src/artwork.ts` (66 lines)
- wave 1: `tools/generate/demo/src/cli.ts` (2 lines)
- wave 1: `tools/generate/mermaid-sources/src/jison.ts` (14 lines)
- wave 1: `tools/generate/visual-oracles/src/cli.ts` (38 lines)
- wave 1: `tools/release/package-artifacts/src/manifest/` (197 lines)
- wave 1: `tools/release/package-artifacts/src/npm/` (56 lines)
- wave 1: `tools/release/release-packages/src/release-notes.ts` (20 lines)
- wave 1: `tools/release/release-packages/src/workflow.ts` (223 lines)
- wave 2: `lint/` (1 line)
- wave 2: `packages/cli/src/commands/documents/` (150 lines)
- wave 2: `packages/cli/src/headless.ts` (243 lines)
- wave 2: `packages/cloud/src/admin/`, `packages/cloud/src/admin/api/`, `packages/cloud/src/admin/audit/`, `packages/cloud/src/admin/email/`, `packages/cloud/src/admin/enrollment/`, `packages/cloud/src/admin/operations/`, `packages/cloud/src/admin/users/`, `packages/cloud/src/server/`, `packages/cloud/src/server/account/`, `packages/cloud/src/server/ai/`, `packages/cloud/src/server/api/`, `packages/cloud/src/server/auth/`, `packages/cloud/src/server/cleanup/`, `packages/cloud/src/server/collaboration/`, `packages/cloud/src/server/collaboration/relay/`, `packages/cloud/src/server/config/`, `packages/cloud/src/server/db/`, `packages/cloud/src/server/db/migrations/`, `packages/cloud/src/server/documents/`, `packages/cloud/src/server/documents/versions/`, `packages/cloud/src/server/email/`, `packages/cloud/src/server/internal/`, `packages/cloud/src/server/invitations/`, `packages/cloud/src/server/pictures/`, `packages/cloud/src/server/policy/`, `packages/cloud/src/server/profiles/`, `packages/cloud/src/server/quota/`, `packages/cloud/src/server/rate-limit/`, `packages/cloud/src/server/sharing/`, `packages/cloud/src/server/sharing/capabilities/`, `packages/cloud/src/server/sharing/grants/`, `packages/cloud/src/server/sharing/invitations/`, `packages/cloud/src/server/workspaces/`, tangled: one piece (14760 lines)
- wave 2: `packages/core/src/canvas/`, `packages/core/src/canvas/gradients/`, `packages/core/src/canvas/guides/`, `packages/core/src/canvas/images/`, `packages/core/src/canvas/issues/`, `packages/core/src/canvas/labels/`, `packages/core/src/canvas/node-edit/`, `packages/core/src/canvas/noise/`, `packages/core/src/canvas/overlays/`, `packages/core/src/canvas/overlays/ai/`, `packages/core/src/canvas/renderer/`, `packages/core/src/canvas/renderer/chunks/`, `packages/core/src/canvas/renderer/retained-backing/`, `packages/core/src/canvas/renderer/tiles/`, `packages/core/src/canvas/shaders/`, `packages/core/src/canvas/shadows/`, `packages/core/src/canvas/strokes/`, `packages/core/src/canvas/text/`, `packages/core/src/canvas/text/emoji/`, `packages/core/src/canvas/text/layout/`, `packages/core/src/canvas/text/paragraph/`, `packages/core/src/canvas/text/preparation/`, `packages/core/src/canvaskit.ts`, `packages/core/src/clipboard.ts`, `packages/core/src/clipboard/`, `packages/core/src/constants.ts`, `packages/core/src/design-jsx/`, `packages/core/src/design-jsx/preview/`, `packages/core/src/design-memory/`, `packages/core/src/editor/`, `packages/core/src/editor/alignment/`, `packages/core/src/editor/bridges/`, `packages/core/src/editor/clipboard/`, `packages/core/src/editor/clipboard/paste/`, `packages/core/src/editor/components/`, `packages/core/src/editor/components/authoring/`, `packages/core/src/editor/components/behaviours/`, `packages/core/src/editor/components/slots/`, `packages/core/src/editor/components/variants/`, `packages/core/src/editor/connectors/`, `packages/core/src/editor/history/`, `packages/core/src/editor/history/snapshot/`, `packages/core/src/editor/pages/`, `packages/core/src/editor/play/`, `packages/core/src/editor/read-only/`, `packages/core/src/editor/scale/`, `packages/core/src/editor/selection/`, `packages/core/src/editor/shaders/`, `packages/core/src/editor/shapes/`, `packages/core/src/editor/state/`, `packages/core/src/editor/structure/`, `packages/core/src/editor/structure/group/`, `packages/core/src/editor/text/`, `packages/core/src/editor/variations/`, `packages/core/src/editor/views/`, `packages/core/src/figma-api/`, `packages/core/src/figma-api/accessors/`, `packages/core/src/figma-api/accessors/text/`, `packages/core/src/figma-api/fonts/`, `packages/core/src/figma-api/text/`, `packages/core/src/figma-api/variables/`, `packages/core/src/geometry/`, `packages/core/src/geometry/handles/`, `packages/core/src/icons/`, `packages/core/src/icons/material-symbols/`, `packages/core/src/icons/sf-symbols/`, `packages/core/src/icons/svg/`, `packages/core/src/io/`, `packages/core/src/io/formats/`, `packages/core/src/io/formats/code/`, `packages/core/src/io/formats/design-tokens/`, `packages/core/src/io/formats/design-tokens/css/`, `packages/core/src/io/formats/design-tokens/plan/`, `packages/core/src/io/formats/design-tokens/sync/`, `packages/core/src/io/formats/drawio/`, `packages/core/src/io/formats/fig/`, `packages/core/src/io/formats/fig/export/`, `packages/core/src/io/formats/fig/export/patch/`, `packages/core/src/io/formats/html/`, `packages/core/src/io/formats/mermaid/`, `packages/core/src/io/formats/pdf/`, `packages/core/src/io/formats/pen/`, `packages/core/src/io/formats/pptx/`, `packages/core/src/io/formats/raster/`, `packages/core/src/io/formats/svg/`, `packages/core/src/io/formats/svg/text/`, `packages/core/src/io/formats/video/`, `packages/core/src/kiwi/fig/node-change/`, `packages/core/src/kiwi/fig/node-change/font/`, `packages/core/src/kiwi/fig/parse/`, `packages/core/src/kiwi/fig/population/`, `packages/core/src/kiwi/fig/session/`, `packages/core/src/kiwi/fig/session/archive/`, `packages/core/src/layout.ts`, `packages/core/src/layout/`, `packages/core/src/library/`, `packages/core/src/library/builtin/`, `packages/core/src/lint/`, `packages/core/src/lint/rules/`, `packages/core/src/pairdraw-api/`, `packages/core/src/prototype/`, `packages/core/src/prototype/smart-animate/`, `packages/core/src/rpc/`, `packages/core/src/text/`, `packages/core/src/text/font/`, `packages/core/src/text/path/`, `packages/core/src/text/requirements/`, `packages/core/src/text/resolver/`, `packages/core/src/text/web-font/`, `packages/core/src/tools/`, `packages/core/src/tools/analyze/`, `packages/core/src/tools/analyze/diff/`, `packages/core/src/tools/analyze/eval/`, `packages/core/src/tools/analyze/overlaps/`, `packages/core/src/tools/analyze/responsive/`, `packages/core/src/tools/codegen/`, `packages/core/src/tools/create/`, `packages/core/src/tools/css/`, `packages/core/src/tools/describe/`, `packages/core/src/tools/image-ai/`, `packages/core/src/tools/modify/`, `packages/core/src/tools/read/`, `packages/core/src/tools/registry/`, `packages/core/src/tools/script/`, `packages/core/src/tools/stock-photo/`, `packages/core/src/tools/structure/`, `packages/core/src/tools/styles/`, `packages/core/src/tools/styles/archetypes/`, `packages/core/src/tools/variables/`, `packages/core/src/tools/vector/`, `packages/core/src/vector/`, `packages/core/src/vector/vectorize/`, `packages/core/src/vector/vectorize/svg/`, tangled: one piece (106053 lines)
- wave 2: `packages/design-jsx/src/behaviours/` (361 lines)
- wave 2: `packages/design-jsx/src/components.ts` (90 lines)
- wave 2: `packages/design-jsx/src/helpers.ts` (134 lines)
- wave 2: `packages/design-jsx/src/jsx-runtime.ts` (44 lines)
- wave 2: `packages/design-jsx/src/scalar-bindings.ts` (31 lines)
- wave 2: `packages/design-jsx/src/services.ts` (21 lines)
- wave 2: `packages/design-jsx/src/stickies.ts` (60 lines)
- wave 2: `packages/design-jsx/src/text-content.ts` (192 lines)
- wave 2: `packages/design-jsx/src/types.ts` (13 lines)
- wave 2: `packages/dom-css/src/import/jsx/source/` (1103 lines)
- wave 2: `packages/dom-css/src/runtime/browser/` (437 lines)
- wave 2: `packages/drawio/src/read.ts` (155 lines)
- wave 2: `packages/drawio/src/write.ts` (91 lines)
- wave 2: `packages/emit/src/index.ts` (4 lines)
- wave 2: `packages/fig/src/clipboard/` (156 lines)
- wave 2: `packages/fig/src/document/`, `packages/fig/src/document/bindings/`, `packages/fig/src/instance-overrides/`, `packages/fig/src/instance-overrides/bindings/`, `packages/fig/src/instance-overrides/occurrence/`, `packages/fig/src/instance-overrides/scale/`, `packages/fig/src/instance-overrides/style/`, `packages/fig/src/record-patch/`, tangled: one piece (5245 lines)
- wave 2: `packages/harness/src/session-store.ts` (63 lines)
- wave 2: `packages/mcp/src/http-options.ts` (17 lines)
- wave 2: `packages/mcp/src/transport/` (324 lines)
- wave 2: `packages/mermaid/src/detect.ts` (6 lines)
- wave 2: `packages/mermaid/src/flowchart/`, `packages/mermaid/src/label.ts`, tangled: one piece (520 lines)
- wave 2: `packages/pen/src/document-libraries.ts` (36 lines)
- wave 2: `packages/pen/src/images.ts` (95 lines)
- wave 2: `packages/pen/src/plugin-data.ts` (78 lines)
- wave 2: `packages/pen/src/variables.ts` (306 lines)
- wave 2: `packages/scene-graph/src/agent-notes/`, `packages/scene-graph/src/ancestor-turn.ts`, `packages/scene-graph/src/arrow-caps.ts`, `packages/scene-graph/src/behaviours/`, `packages/scene-graph/src/bindings.ts`, `packages/scene-graph/src/browser-node/`, `packages/scene-graph/src/buffered-events.ts`, `packages/scene-graph/src/canvas-layout.ts`, `packages/scene-graph/src/color/`, `packages/scene-graph/src/comments/`, `packages/scene-graph/src/components/`, `packages/scene-graph/src/connectors/`, `packages/scene-graph/src/constants.ts`, `packages/scene-graph/src/coordinate.ts`, `packages/scene-graph/src/copy.ts`, `packages/scene-graph/src/design-memory/`, `packages/scene-graph/src/effects.ts`, `packages/scene-graph/src/empty-values.ts`, `packages/scene-graph/src/events.ts`, `packages/scene-graph/src/fields/`, `packages/scene-graph/src/figjam/`, `packages/scene-graph/src/generated/`, `packages/scene-graph/src/geometry.ts`, `packages/scene-graph/src/graph.ts`, `packages/scene-graph/src/grid-values.ts`, `packages/scene-graph/src/guides.ts`, `packages/scene-graph/src/hit-test.ts`, `packages/scene-graph/src/hit-test/`, `packages/scene-graph/src/icons/`, `packages/scene-graph/src/index.ts`, `packages/scene-graph/src/instances/`, `packages/scene-graph/src/layout/`, `packages/scene-graph/src/node-defaults.ts`, `packages/scene-graph/src/parse-path.ts`, `packages/scene-graph/src/plugin-data/`, `packages/scene-graph/src/polygon.ts`, `packages/scene-graph/src/preview.ts`, `packages/scene-graph/src/resize.ts`, `packages/scene-graph/src/scaling/`, `packages/scene-graph/src/shaders/`, `packages/scene-graph/src/shape-with-text/`, `packages/scene-graph/src/shared-styles.ts`, `packages/scene-graph/src/slots/`, `packages/scene-graph/src/source-metadata.ts`, `packages/scene-graph/src/statuses/`, `packages/scene-graph/src/strokes.ts`, `packages/scene-graph/src/text/`, `packages/scene-graph/src/token-sources/`, `packages/scene-graph/src/types.ts`, `packages/scene-graph/src/variables/`, `packages/scene-graph/src/variables/formula/`, `packages/scene-graph/src/variations/`, `packages/scene-graph/src/vector-network.ts`, tangled: one piece (20204 lines)
- wave 2: `packages/web-capture/src/format.ts` (9 lines)
- wave 2: `src/app/i18n/` (101 lines)
- wave 2: `src/app/i18n/notifications/` (217 lines)
- wave 2: `tools/checks/i18n/src/check-locales.ts` (198 lines)
- wave 2: `tools/checks/package-quality/src/smoke/` (546 lines)
- wave 2: `tools/dev/navigation-benchmark/src/types.ts` (52 lines)
- wave 2: `tools/generate/brand/src/web.ts` (56 lines)
- wave 2: `tools/generate/mermaid-sources/src/generate.ts` (106 lines)
- wave 2: `tools/release/package-artifacts/src/tarball.ts` (96 lines)
- wave 2: `tools/release/package-artifacts/src/workspace/` (96 lines)
- wave 2: `tools/release/release-packages/src/cli.ts` (37 lines)
- wave 2: `tools/release/release-packages/src/extract-release-notes.ts` (9 lines)
- wave 3: `packages/cli/src/rpc-data.ts` (32 lines)
- wave 3: `packages/cli/src/tool-data.ts` (121 lines)
- wave 3: `packages/cloud/src/ai-relay/db/migrations/` (23 lines)
- wave 3: `packages/cloud/src/client/`, `packages/cloud/src/client/auth/`, `packages/cloud/src/client/portal/`, tangled: one piece (1822 lines)
- wave 3: `packages/cloud/src/runtime/node/email/` (143 lines)
- wave 3: `packages/cloud/src/runtime/postgres/` (24 lines)
- wave 3: `packages/cloud/src/runtime/s3/` (229 lines)
- wave 3: `packages/cloud/src/runtime/site/` (73 lines)
- wave 3: `packages/core/src/index.ts` (1 line)
- wave 3: `packages/core/src/kiwi/fig/` (1 line)
- wave 3: `packages/core/src/node/` (398 lines)
- wave 3: `packages/design-jsx/src/connectors.ts`, `packages/design-jsx/src/elements.ts`, `packages/design-jsx/src/export/`, `packages/design-jsx/src/shapes-with-text.ts`, tangled: one piece (2390 lines)
- wave 3: `packages/design-jsx/src/jsx-dev-runtime.ts` (1 line)
- wave 3: `packages/dom-css/src/import/`, `packages/dom-css/src/runtime/`, `packages/dom-css/src/runtime/headless/`, tangled: one piece (2601 lines)
- wave 3: `packages/drawio/src/index.ts` (23 lines)
- wave 3: `packages/fig/src/index.ts` (124 lines)
- wave 3: `packages/harness/src/service.ts` (109 lines)
- wave 3: `packages/mcp/src/agents/` (1147 lines)
- wave 3: `packages/mcp/src/stdio/` (315 lines)
- wave 3: `packages/mermaid/src/index.ts` (13 lines)
- wave 3: `packages/pen/src/assets.ts` (159 lines)
- wave 3: `packages/pen/src/geometry.ts` (139 lines)
- wave 3: `packages/pen/src/layout.ts` (110 lines)
- wave 3: `packages/pen/src/paints.ts` (354 lines)
- wave 3: `packages/pen/src/placeholders.ts` (61 lines)
- wave 3: `packages/pen/src/text.ts` (89 lines)
- wave 3: `packages/scene-graph/src/checkpoint.ts` (271 lines)
- wave 3: `packages/scene-graph/src/clipping.ts` (72 lines)
- wave 3: `packages/scene-graph/src/gradient.ts` (202 lines)
- wave 3: `packages/scene-graph/src/group-bounds.ts` (142 lines)
- wave 3: `packages/scene-graph/src/images.ts` (127 lines)
- wave 3: `packages/scene-graph/src/mutation-impact.ts` (75 lines)
- wave 3: `packages/scene-graph/src/paints/` (57 lines)
- wave 3: `packages/scene-graph/src/snap.ts` (286 lines)
- wave 3: `packages/scene-graph/src/transfer/` (641 lines)
- wave 3: `packages/scene-graph/src/variant-properties.ts` (111 lines)
- wave 3: `packages/web-capture/src/design-document.ts` (298 lines)
- wave 3: `packages/web-capture/src/parse.ts` (179 lines)
- wave 3: `src/app/ai/agents/` (16 lines)
- wave 3: `src/app/ai/chat/tool-calls/` (186 lines)
- wave 3: `src/app/ai/models/picker/` (34 lines)
- wave 3: `src/app/automation/mcp/clients/` (548 lines)
- wave 3: `src/app/cache/` (145 lines)
- wave 3: `src/app/collab/shared-tree/` (403 lines)
- wave 3: `src/app/editor/layout/` (19 lines)
- wave 3: `src/app/editor/overrides/` (22 lines)
- wave 3: `src/app/shell/support/` (873 lines)
- wave 3: `src/components/variables/formula-field/dialects/` (230 lines)
- wave 3: `src/constants.ts` (73 lines)
- wave 3: `tools/checks/package-quality/src/commands.ts` (44 lines)
- wave 3: `tools/dev/cloud/src/config.ts` (86 lines)
- wave 3: `tools/dev/navigation-benchmark/src/compare.ts` (91 lines)
- wave 3: `tools/dev/navigation-benchmark/src/metrics.ts` (176 lines)
- wave 3: `tools/dev/navigation-benchmark/src/recording.ts` (50 lines)
- wave 3: `tools/dev/navigation-benchmark/src/replay.ts` (76 lines)
- wave 3: `tools/generate/brand/src/cache.ts` (105 lines)
- wave 3: `tools/generate/brand/src/validate.ts` (118 lines)
- wave 3: `tools/generate/demo/src/shaders/` (143 lines)
- wave 3: `tools/generate/emoji-metrics/src/keycap.ts` (41 lines)
- wave 3: `tools/generate/visual-oracles/src/document/capture/` (89 lines)
- wave 3: `tools/generate/visual-oracles/src/operations/` (957 lines)
- wave 3: `tools/release/package-artifacts/src/build.ts` (62 lines)
- wave 3: `tools/release/package-artifacts/src/publish/` (139 lines)
- wave 4: `packages/cli/src/commands/analyze/` (614 lines)
- wave 4: `packages/cli/src/commands/diff/` (334 lines)
- wave 4: `packages/cli/src/commands/export/`, `packages/cli/src/commands/export/storybook/`, tangled: one piece (983 lines)
- wave 4: `packages/cli/src/session/` (206 lines)
- wave 4: `packages/cloud/src/ai-relay/db/` (48 lines)
- wave 4: `packages/cloud/src/runtime/cloudflare/` (368 lines)
- wave 4: `packages/design-jsx/src/attributes.ts` (23 lines)
- wave 4: `packages/design-jsx/src/order.ts` (84 lines)
- wave 4: `packages/design-jsx/src/reference.ts` (15 lines)
- wave 4: `packages/design-jsx/src/streaming/` (281 lines)
- wave 4: `packages/dom-css/src/import/jsx/` (201 lines)
- wave 4: `packages/harness/src/index.ts` (24 lines)
- wave 4: `packages/harness/src/stdio.ts` (140 lines)
- wave 4: `packages/mcp/src/server/` (916 lines)
- wave 4: `packages/pen/src/effects.ts` (57 lines)
- wave 4: `packages/pen/src/imports.ts` (127 lines)
- wave 4: `packages/scene-graph/src/css/` (733 lines)
- wave 4: `packages/vue/src/canvas/viewport/` (101 lines)
- wave 4: `packages/vue/src/editor/tool-cursor/` (42 lines)
- wave 4: `packages/vue/src/shared/input/auto-layout/` (457 lines)
- wave 4: `packages/vue/src/shared/input/connector/` (170 lines)
- wave 4: `packages/vue/src/shared/input/line/` (37 lines)
- wave 4: `packages/vue/src/shared/input/resize/` (256 lines)
- wave 4: `packages/vue/src/shared/input/select/` (270 lines)
- wave 4: `packages/vue/src/shared/input/vector/` (799 lines)
- wave 4: `packages/web-capture/src/html.ts` (81 lines)
- wave 4: `src/app/editor/flash/` (50 lines)
- wave 4: `src/app/editor/images/` (74 lines)
- wave 4: `src/app/editor/pen/` (122 lines)
- wave 4: `src/app/editor/vector/` (890 lines)
- wave 4: `src/theme/clipboard/` (23 lines)
- wave 4: `src/theme/document/` (8 lines)
- wave 4: `tools/checks/package-quality/src/cli.ts` (12 lines)
- wave 4: `tools/dev/cloud/src/index.ts` (163 lines)
- wave 4: `tools/dev/navigation-benchmark/src/cli.ts` (202 lines)
- wave 4: `tools/generate/brand/src/desktop.ts` (62 lines)
- wave 4: `tools/generate/emoji-metrics/src/metrics.ts` (101 lines)
- wave 4: `tools/release/package-artifacts/src/index.ts` (12 lines)
- wave 4: `vite/inline-script.ts` (41 lines)
- wave 5: `packages/cli/src/agent/` (469 lines)
- wave 5: `packages/cli/src/check/` (796 lines)
- wave 5: `packages/cli/src/shell/` (199 lines)
- wave 5: `packages/cloud/deploy/cloudflare/` (5 lines)
- wave 5: `packages/cloud/src/ai-relay/` (486 lines)
- wave 5: `packages/design-jsx/src/renderer.ts` (646 lines)
- wave 5: `packages/dom-css/src/browser.ts` (125 lines)
- wave 5: `packages/dom-css/src/index.ts` (60 lines)
- wave 5: `packages/mcp/src/server.ts` (396 lines)
- wave 5: `packages/pen/src/annotations.ts`, `packages/pen/src/icons.ts`, `packages/pen/src/nodes.ts`, `packages/pen/src/slots.ts`, tangled: one piece (617 lines)
- wave 5: `packages/vue/src/canvas/pencil/` (23 lines)
- wave 5: `packages/vue/src/canvas/scale/` (130 lines)
- wave 5: `packages/vue/src/canvas/transform/` (184 lines)
- wave 5: `packages/vue/src/canvas/zoom/` (59 lines)
- wave 5: `packages/vue/src/controls/prop-scrub/` (40 lines)
- wave 5: `packages/vue/src/controls/shader/` (894 lines)
- wave 5: `packages/vue/src/index.ts` (1 line)
- wave 5: `packages/vue/src/shared/input/move/` (419 lines)
- wave 5: `packages/web-capture/src/clipboard.ts` (61 lines)
- wave 5: `tools/generate/brand/src/check.ts` (26 lines)
- wave 5: `tools/generate/brand/src/generate.ts` (36 lines)
- wave 5: `tools/generate/emoji-metrics/src/generate.ts` (37 lines)
- wave 5: `vite/app-source.ts` (71 lines)
- wave 6: `packages/cli/src/commands/` (2462 lines)
- wave 6: `packages/cloud/src/runtime/node/`, `packages/cloud/src/runtime/node/ai-relay/`, tangled: one piece (586 lines)
- wave 6: `packages/design-jsx/src/render.ts` (223 lines)
- wave 6: `packages/mcp/src/connect.ts` (144 lines)
- wave 6: `packages/mcp/src/index.ts` (157 lines)
- wave 6: `packages/mcp/src/stdio.ts` (109 lines)
- wave 6: `packages/pen/src/instances.ts` (215 lines)
- wave 6: `packages/pen/src/library.ts` (128 lines)
- wave 6: `packages/vue/src/controls/slots/` (235 lines)
- wave 6: `packages/web-capture/src/capturer/` (729 lines)
- wave 6: `packages/web-capture/src/index.ts` (41 lines)
- wave 6: `tools/generate/brand/src/cli.ts` (16 lines)
- wave 7: `extensions/chrome/src/payload.ts` (24 lines)
- wave 7: `extensions/chrome/src/popup.ts` (94 lines)
- wave 7: `extensions/chrome/src/worker.ts` (26 lines)
- wave 7: `packages/cli/src/index.ts` (153 lines)
- wave 7: `packages/cloud/src/runtime/node/entitlements/` (47 lines)
- wave 7: `packages/design-jsx/src/fields.ts` (28 lines)
- wave 7: `packages/pen/src/read.ts` (129 lines)
- wave 7: `packages/pen/src/write.ts` (1003 lines)
- wave 7: `packages/vue/src/controls/behaviour/` (236 lines)
- wave 7: `packages/vue/src/controls/color-variable-binding/` (59 lines)
- wave 7: `packages/vue/src/controls/number-variable-binding/` (72 lines)
- wave 8: `extensions/chrome/src/content.ts` (81 lines)
- wave 8: `packages/design-jsx/src/index.ts` (153 lines)
- wave 8: `packages/pen/src/index.ts` (30 lines)
- wave 8: `packages/vue/src/controls/fill/` (10 lines)
- wave 8: `packages/vue/src/controls/variable-modes/` (106 lines)
- wave 9: `src/app/code/sandbox/` (514 lines)
- wave 9: `src/app/editor/toolbar/` (295 lines)
- wave 9: `tools/generate/authoring-reference/src/artifacts.ts` (27 lines)
- wave 9: `tools/generate/visual-oracles/src/operations/compare/` (815 lines)
- wave 10: `src/app/code/sandbox/worker/` (117 lines)
- wave 11: `src/app/ai/agents/acp/auth/`, `src/app/ai/agents/host/`, tangled: one piece (646 lines)
- wave 11: `src/app/ai/agents/pi/` (129 lines)
- wave 11: `src/app/ai/attachment/` (10 lines)
- wave 11: `src/app/ai/attachment/image/` (257 lines)
- wave 11: `src/app/ai/attachment/node/` (44 lines)
- wave 11: `src/app/ai/attachment/text/` (136 lines)
- wave 11: `src/app/ai/browser/` (275 lines)
- wave 11: `src/app/ai/chat/entry/` (175 lines)
- wave 11: `src/app/ai/chat/references/` (355 lines)
- wave 11: `src/app/ai/chat/trace/` (297 lines)
- wave 11: `src/app/ai/models/reasoning/` (144 lines)
- wave 11: `src/app/ai/motion/` (154 lines)
- wave 11: `src/app/ai/prompts/` (248 lines)
- wave 11: `src/app/ai/providers/`, `src/app/ai/providers/bedrock/`, `src/app/ai/providers/chatgpt/`, `src/app/ai/providers/vertex/`, tangled: one piece (1036 lines)
- wave 11: `src/app/ai/providers/openrouter/` (125 lines)
- wave 11: `src/app/ai/providers/sign-in/` (239 lines)
- wave 11: `src/app/ai/skills/sources/` (369 lines)
- wave 11: `src/app/ai/tools/vision/` (111 lines)
- wave 11: `src/app/ai/transports/` (1261 lines)
- wave 11: `src/app/automation/`, `src/app/automation/bridge/`, tangled: one piece (2096 lines)
- wave 11: `src/app/automation/execution/` (58 lines)
- wave 11: `src/app/browser/node/` (553 lines)
- wave 11: `src/app/cloud/integration/`, `src/app/integrations/storage/`, `src/app/integrations/storage/cloud/`, `src/app/integrations/storage/s3/`, tangled: one piece (1782 lines)
- wave 11: `src/app/code/script/` (569 lines)
- wave 11: `src/app/code/script/sandbox/` (269 lines)
- wave 11: `src/app/collab/document/` (253 lines)
- wave 11: `src/app/collab/room/` (333 lines)
- wave 11: `src/app/collab/transport/` (530 lines)
- wave 11: `src/app/diagnostics/events/` (287 lines)
- wave 11: `src/app/diagnostics/events/storage/` (31 lines)
- wave 11: `src/app/document/io/imports/` (113 lines)
- wave 11: `src/app/document/io/save/` (273 lines)
- wave 11: `src/app/document/io/write/` (109 lines)
- wave 11: `src/app/editor/clipboard/`, `src/app/editor/clipboard/system/`, tangled: one piece (581 lines)
- wave 11: `src/app/editor/design-memory/` (72 lines)
- wave 11: `src/app/editor/icons/` (44 lines)
- wave 11: `src/app/editor/layers/` (32 lines)
- wave 11: `src/app/editor/mobile-clipboard/` (29 lines)
- wave 11: `src/app/editor/place/` (86 lines)
- wave 11: `src/app/editor/profiler/` (23 lines)
- wave 11: `src/app/editor/selection/` (90 lines)
- wave 11: `src/app/editor/viewport/` (7 lines)
- wave 11: `src/app/goodies/` (256 lines)
- wave 11: `src/app/integrations/mcp/client/` (547 lines)
- wave 11: `src/app/integrations/mcp/oauth/` (324 lines)
- wave 11: `src/app/integrations/mcp/stdio/` (238 lines)
- wave 11: `src/app/libraries/catalog/` (400 lines)
- wave 11: `src/app/performance/navigation/` (193 lines)
- wave 11: `src/app/presence/logo/` (120 lines)
- wave 11: `src/app/research/` (307 lines)
- wave 11: `src/app/runtime/` (190 lines)
- wave 11: `src/app/shell/commands/` (61 lines)
- wave 11: `src/app/shell/menu/actions/` (186 lines)
- wave 11: `src/app/shell/toast/` (21 lines)
- wave 11: `src/app/storage/` (112 lines)
- wave 11: `src/app/storage/local-store/` (482 lines)
- wave 11: `src/app/storage/workspace/` (206 lines)
- wave 11: `src/app/tabs/open/` (369 lines)
- wave 11: `src/components/code-editor/layers/` (981 lines)
- wave 11: `src/components/preparation/` (34 lines)
- wave 11: `src/components/settings/agents/stories/` (15 lines)
- wave 11: `tools/generate/demo/src/document/chapters/` (692 lines)
- wave 12: `src/app/code/script/sandbox/worker/` (91 lines)
- wave 12: `src/app/plugins/sandbox/worker/` (93 lines)
- wave 12: `src/app/usage/` (68 lines)
- wave 12: `src/splash/` (6 lines)
- wave 12: `tools/generate/demo/src/build.ts` (81 lines)
- wave 12: `tools/generate/tauri-menu/src/menu.ts` (69 lines)
- wave 12: `vite/automation.ts` (47 lines)
- wave 13: `tools/generate/demo/src/write.ts` (9 lines)
- wave 13: `tools/generate/tauri-menu/src/generate.ts` (7 lines)
- wave 18: `src/main.ts` (33 lines)

### Decisions for the user

**D1** (shape): The app is a server, entered through packages/cli/bin/pairdraw.js, packages/cloud/src/runtime/node/admin.ts, packages/cloud/src/runtime/node/ai-relay/main.ts, packages/cloud/src/runtime/node/listen.ts, packages/cloud/src/runtime/node/main.ts, packages/harness/src/stdio.ts, packages/mcp/src/connect.ts, packages/mcp/src/index.ts, packages/mcp/src/server/lifecycle.ts, packages/mcp/src/stdio.ts, packages/vue/src/canvas/islands/IslandShader.vue, packages/vue/src/canvas/surface/shader/frames.ts, src/app/ai/skills/builtin/brand/scripts/extract-colors.cjs, src/app/ai/skills/builtin/brand/scripts/inject-brand-context.cjs, src/app/ai/skills/builtin/brand/scripts/sync-brand-to-tokens.cjs, src/app/ai/skills/builtin/brand/scripts/validate-asset.cjs, src/app/ai/skills/builtin/design-system/scripts/embed-tokens.cjs, src/app/ai/skills/builtin/design-system/scripts/generate-tokens.cjs, src/app/ai/skills/builtin/design-system/scripts/validate-tokens.cjs, src/app/browser/node/load.ts, src/app/browser/window.ts, src/app/runtime/sandbox-frame.ts. Port every entry point, in that shape?

> Yes: an axum front door (`app front-door`) takes the server over first

**D2** (keep extensions/vscode/src/commands/): extensions/vscode/src/commands/ stays in the source language (Runs in the editor's extension host: keep in TS). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D3** (keep extensions/vscode/src/extension.ts): extensions/vscode/src/extension.ts stays in the source language (Runs in the editor's extension host: keep in TS). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D4** (keep extensions/vscode/src/fig/): extensions/vscode/src/fig/ stays in the source language (Runs in the editor's extension host: keep in TS). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D5** (keep extensions/vscode/src/host.ts): extensions/vscode/src/host.ts stays in the source language (Runs in the editor's extension host: keep in TS). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D6** (keep extensions/vscode/src/sidebar/): extensions/vscode/src/sidebar/ stays in the source language (Runs in the editor's extension host: keep in TS). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D7** (keep extensions/vscode/src/vscode-host.ts): extensions/vscode/src/vscode-host.ts stays in the source language (Runs in the editor's extension host: keep in TS). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D8** (keep packages/cloud/src/email/templates/): packages/cloud/src/email/templates/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D9** (keep packages/vue/example/src/): packages/vue/example/src/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D10** (keep packages/vue/src/canvas/): packages/vue/src/canvas/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D11** (keep packages/vue/src/canvas/auto-layout/): packages/vue/src/canvas/auto-layout/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D12** (keep packages/vue/src/canvas/context/): packages/vue/src/canvas/context/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D13** (keep packages/vue/src/canvas/drop/): packages/vue/src/canvas/drop/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D14** (keep packages/vue/src/canvas/eyedropper/): packages/vue/src/canvas/eyedropper/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D15** (keep packages/vue/src/canvas/guides/): packages/vue/src/canvas/guides/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D16** (keep packages/vue/src/canvas/islands/): packages/vue/src/canvas/islands/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D17** (keep packages/vue/src/canvas/islands/controls/): packages/vue/src/canvas/islands/controls/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D18** (keep packages/vue/src/canvas/labels/): packages/vue/src/canvas/labels/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D19** (keep packages/vue/src/canvas/links/): packages/vue/src/canvas/links/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D20** (keep packages/vue/src/canvas/overlays/): packages/vue/src/canvas/overlays/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D21** (keep packages/vue/src/canvas/pen/): packages/vue/src/canvas/pen/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D22** (keep packages/vue/src/canvas/pointer/): packages/vue/src/canvas/pointer/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D23** (keep packages/vue/src/canvas/statuses/): packages/vue/src/canvas/statuses/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D24** (keep packages/vue/src/canvas/surface/): packages/vue/src/canvas/surface/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D25** (keep packages/vue/src/canvas/surface/shader/): packages/vue/src/canvas/surface/shader/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D26** (keep packages/vue/src/canvas/text-edit/): packages/vue/src/canvas/text-edit/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D27** (keep packages/vue/src/canvas/tools/): packages/vue/src/canvas/tools/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D28** (keep packages/vue/src/canvas/vector-input/): packages/vue/src/canvas/vector-input/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D29** (keep packages/vue/src/controls/appearance/): packages/vue/src/controls/appearance/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D30** (keep packages/vue/src/controls/binding-provider/): packages/vue/src/controls/binding-provider/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D31** (keep packages/vue/src/controls/color-model/): packages/vue/src/controls/color-model/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D32** (keep packages/vue/src/controls/component-props/): packages/vue/src/controls/component-props/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D33** (keep packages/vue/src/controls/connector/): packages/vue/src/controls/connector/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D34** (keep packages/vue/src/controls/constraints/): packages/vue/src/controls/constraints/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D35** (keep packages/vue/src/controls/document-colors/): packages/vue/src/controls/document-colors/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D36** (keep packages/vue/src/controls/effects/): packages/vue/src/controls/effects/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D37** (keep packages/vue/src/controls/icon/): packages/vue/src/controls/icon/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D38** (keep packages/vue/src/controls/layout/): packages/vue/src/controls/layout/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D39** (keep packages/vue/src/controls/mask/): packages/vue/src/controls/mask/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D40** (keep packages/vue/src/controls/node-preview/): packages/vue/src/controls/node-preview/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D41** (keep packages/vue/src/controls/node-props/): packages/vue/src/controls/node-props/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D42** (keep packages/vue/src/controls/okhcl/): packages/vue/src/controls/okhcl/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D43** (keep packages/vue/src/controls/position/): packages/vue/src/controls/position/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D44** (keep packages/vue/src/controls/property-list/): packages/vue/src/controls/property-list/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D45** (keep packages/vue/src/controls/selection-colors/): packages/vue/src/controls/selection-colors/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D46** (keep packages/vue/src/controls/selection-layout/): packages/vue/src/controls/selection-layout/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D47** (keep packages/vue/src/controls/shape-with-text/): packages/vue/src/controls/shape-with-text/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D48** (keep packages/vue/src/controls/shared-style/): packages/vue/src/controls/shared-style/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D49** (keep packages/vue/src/controls/sticky/): packages/vue/src/controls/sticky/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D50** (keep packages/vue/src/controls/stroke/): packages/vue/src/controls/stroke/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D51** (keep packages/vue/src/controls/typography/): packages/vue/src/controls/typography/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D52** (keep packages/vue/src/controls/undo-batch/): packages/vue/src/controls/undo-batch/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D53** (keep packages/vue/src/controls/variable-binding/): packages/vue/src/controls/variable-binding/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D54** (keep packages/vue/src/controls/variants/): packages/vue/src/controls/variants/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D55** (keep packages/vue/src/document/export/): packages/vue/src/document/export/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D56** (keep packages/vue/src/document/workspace/): packages/vue/src/document/workspace/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D57** (keep packages/vue/src/editor/commands/): packages/vue/src/editor/commands/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D58** (keep packages/vue/src/editor/context/): packages/vue/src/editor/context/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D59** (keep packages/vue/src/editor/events/): packages/vue/src/editor/events/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D60** (keep packages/vue/src/editor/inline-rename/): packages/vue/src/editor/inline-rename/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D61** (keep packages/vue/src/editor/menu-model/): packages/vue/src/editor/menu-model/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D62** (keep packages/vue/src/editor/selection-capabilities/): packages/vue/src/editor/selection-capabilities/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D63** (keep packages/vue/src/editor/selection-state/): packages/vue/src/editor/selection-state/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D64** (keep packages/vue/src/editor/viewport-kind/): packages/vue/src/editor/viewport-kind/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D65** (keep packages/vue/src/i18n/): packages/vue/src/i18n/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D66** (keep packages/vue/src/internal/): packages/vue/src/internal/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D67** (keep packages/vue/src/internal/scene-computed/): packages/vue/src/internal/scene-computed/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D68** (keep packages/vue/src/lifecycle/retention/): packages/vue/src/lifecycle/retention/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D69** (keep packages/vue/src/primitives/AppearanceControls/): packages/vue/src/primitives/AppearanceControls/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D70** (keep packages/vue/src/primitives/BindableValue/): packages/vue/src/primitives/BindableValue/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D71** (keep packages/vue/src/primitives/ChannelSlider/): packages/vue/src/primitives/ChannelSlider/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D72** (keep packages/vue/src/primitives/ColorPicker/): packages/vue/src/primitives/ColorPicker/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D73** (keep packages/vue/src/primitives/CommandPalette/): packages/vue/src/primitives/CommandPalette/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D74** (keep packages/vue/src/primitives/ConstraintsControl/): packages/vue/src/primitives/ConstraintsControl/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D75** (keep packages/vue/src/primitives/Fill/): packages/vue/src/primitives/Fill/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D76** (keep packages/vue/src/primitives/FontPicker/): packages/vue/src/primitives/FontPicker/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D77** (keep packages/vue/src/primitives/GradientEditor/): packages/vue/src/primitives/GradientEditor/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D78** (keep packages/vue/src/primitives/LayerTree/): packages/vue/src/primitives/LayerTree/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D79** (keep packages/vue/src/primitives/LayoutControls/): packages/vue/src/primitives/LayoutControls/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D80** (keep packages/vue/src/primitives/NumberField/): packages/vue/src/primitives/NumberField/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D81** (keep packages/vue/src/primitives/PageList/): packages/vue/src/primitives/PageList/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D82** (keep packages/vue/src/primitives/PositionControls/): packages/vue/src/primitives/PositionControls/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D83** (keep packages/vue/src/primitives/PropertyGrid/): packages/vue/src/primitives/PropertyGrid/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D84** (keep packages/vue/src/primitives/PropertyList/): packages/vue/src/primitives/PropertyList/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D85** (keep packages/vue/src/primitives/PropertySection/): packages/vue/src/primitives/PropertySection/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D86** (keep packages/vue/src/primitives/SegmentedControl/): packages/vue/src/primitives/SegmentedControl/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D87** (keep packages/vue/src/primitives/Toolbar/): packages/vue/src/primitives/Toolbar/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D88** (keep packages/vue/src/primitives/TypographyControls/): packages/vue/src/primitives/TypographyControls/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D89** (keep packages/vue/src/shared/): packages/vue/src/shared/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D90** (keep packages/vue/src/shared/drag/): packages/vue/src/shared/drag/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D91** (keep packages/vue/src/shared/font-status/): packages/vue/src/shared/font-status/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D92** (keep packages/vue/src/shared/input/): packages/vue/src/shared/input/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D93** (keep packages/vue/src/shared/input/pan/): packages/vue/src/shared/input/pan/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D94** (keep packages/vue/src/shared/input/sticky/): packages/vue/src/shared/input/sticky/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D95** (keep packages/vue/src/testing/): packages/vue/src/testing/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D96** (keep packages/vue/src/variables/): packages/vue/src/variables/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D97** (keep src/App.vue): src/App.vue stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D98** (keep src/app/ai/agents/acp/): src/app/ai/agents/acp/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D99** (keep src/app/ai/agents/acp/session/): src/app/ai/agents/acp/session/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D100** (keep src/app/ai/agents/auto/): src/app/ai/agents/auto/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D101** (keep src/app/ai/agents/setup/): src/app/ai/agents/setup/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D102** (keep src/app/ai/attachment/presentation/): src/app/ai/attachment/presentation/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D103** (keep src/app/ai/chat/): src/app/ai/chat/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D104** (keep src/app/ai/chat/compaction/): src/app/ai/chat/compaction/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D105** (keep src/app/ai/chat/context-window/): src/app/ai/chat/context-window/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D106** (keep src/app/ai/chat/history/): src/app/ai/chat/history/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D107** (keep src/app/ai/chat/pins/): src/app/ai/chat/pins/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D108** (keep src/app/ai/chat/run-location/): src/app/ai/chat/run-location/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D109** (keep src/app/ai/chat/submission/): src/app/ai/chat/submission/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D110** (keep src/app/ai/chat/usage/): src/app/ai/chat/usage/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D111** (keep src/app/ai/explore/): src/app/ai/explore/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D112** (keep src/app/ai/models/): src/app/ai/models/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D113** (keep src/app/ai/models/catalog/): src/app/ai/models/catalog/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D114** (keep src/app/ai/models/settings/): src/app/ai/models/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D115** (keep src/app/ai/models/settings/onboarding/): src/app/ai/models/settings/onboarding/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D116** (keep src/app/ai/models/settings/profile-editor/): src/app/ai/models/settings/profile-editor/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D117** (keep src/app/ai/notes/): src/app/ai/notes/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D118** (keep src/app/ai/preview/): src/app/ai/preview/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D119** (keep src/app/ai/prompts/settings/): src/app/ai/prompts/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D120** (keep src/app/ai/providers/pairdraw/): src/app/ai/providers/pairdraw/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D121** (keep src/app/ai/reply/): src/app/ai/reply/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D122** (keep src/app/ai/review/): src/app/ai/review/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D123** (keep src/app/ai/skills/): src/app/ai/skills/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D124** (keep src/app/ai/skills/settings/): src/app/ai/skills/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D125** (keep src/app/ai/tools/): src/app/ai/tools/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D126** (keep src/app/ai/tools/changes/): src/app/ai/tools/changes/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D127** (keep src/app/automation/companion/): src/app/automation/companion/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D128** (keep src/app/automation/mcp/): src/app/automation/mcp/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D129** (keep src/app/automation/mcp/clients/settings/): src/app/automation/mcp/clients/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D130** (keep src/app/automation/mcp/settings/): src/app/automation/mcp/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D131** (keep src/app/automation/tool-access/settings/): src/app/automation/tool-access/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D132** (keep src/app/automation/webmcp/): src/app/automation/webmcp/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D133** (keep src/app/browser/): src/app/browser/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D134** (keep src/app/cloud-portal/): src/app/cloud-portal/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D135** (keep src/app/cloud/): src/app/cloud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D136** (keep src/app/cloud/ai/): src/app/cloud/ai/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D137** (keep src/app/cloud/connect/): src/app/cloud/connect/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D138** (keep src/app/cloud/documents/): src/app/cloud/documents/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D139** (keep src/app/cloud/integration/off/): src/app/cloud/integration/off/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D140** (keep src/app/cloud/invitations/): src/app/cloud/invitations/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D141** (keep src/app/cloud/rooms/): src/app/cloud/rooms/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D142** (keep src/app/cloud/servers/): src/app/cloud/servers/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D143** (keep src/app/cloud/sessions/): src/app/cloud/sessions/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D144** (keep src/app/cloud/sharing/): src/app/cloud/sharing/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D145** (keep src/app/cloud/versions/): src/app/cloud/versions/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D146** (keep src/app/cloud/workspaces/): src/app/cloud/workspaces/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D147** (keep src/app/code/): src/app/code/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D148** (keep src/app/code/layers/): src/app/code/layers/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D149** (keep src/app/collab/): src/app/collab/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D150** (keep src/app/collab/voice/): src/app/collab/voice/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D151** (keep src/app/comments/): src/app/comments/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D152** (keep src/app/demo/): src/app/demo/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D153** (keep src/app/diagnostics/): src/app/diagnostics/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D154** (keep src/app/diagnostics/settings/): src/app/diagnostics/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D155** (keep src/app/document/close/): src/app/document/close/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D156** (keep src/app/document/drafts/): src/app/document/drafts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D157** (keep src/app/document/export/): src/app/document/export/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D158** (keep src/app/document/export/video/): src/app/document/export/video/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D159** (keep src/app/document/io/): src/app/document/io/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D160** (keep src/app/document/io/source/): src/app/document/io/source/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D161** (keep src/app/document/io/watch/): src/app/document/io/watch/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D162** (keep src/app/document/recovery/): src/app/document/recovery/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D163** (keep src/app/editor/active-store/): src/app/editor/active-store/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D164** (keep src/app/editor/canvas/): src/app/editor/canvas/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D165** (keep src/app/editor/canvas/menu/): src/app/editor/canvas/menu/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D166** (keep src/app/editor/clipboard/paste/): src/app/editor/clipboard/paste/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D167** (keep src/app/editor/design-check/): src/app/editor/design-check/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D168** (keep src/app/editor/fonts/): src/app/editor/fonts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D169** (keep src/app/editor/image-ai/): src/app/editor/image-ai/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D170** (keep src/app/editor/image-ai/settings/): src/app/editor/image-ai/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D171** (keep src/app/editor/links/): src/app/editor/links/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D172** (keep src/app/editor/pages/): src/app/editor/pages/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D173** (keep src/app/editor/panes/): src/app/editor/panes/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D174** (keep src/app/editor/photos/): src/app/editor/photos/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D175** (keep src/app/editor/preparation/): src/app/editor/preparation/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D176** (keep src/app/editor/prototype/): src/app/editor/prototype/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D177** (keep src/app/editor/scale/): src/app/editor/scale/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D178** (keep src/app/editor/session/): src/app/editor/session/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D179** (keep src/app/editor/shader-clock/): src/app/editor/shader-clock/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D180** (keep src/app/editor/shader-mode/): src/app/editor/shader-mode/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D181** (keep src/app/editor/statuses/): src/app/editor/statuses/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D182** (keep src/app/editor/tokens/): src/app/editor/tokens/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D183** (keep src/app/editor/variations/): src/app/editor/variations/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D184** (keep src/app/editor/vectorize/): src/app/editor/vectorize/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D185** (keep src/app/editor/vectorize/settings/): src/app/editor/vectorize/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D186** (keep src/app/embed/): src/app/embed/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D187** (keep src/app/home/): src/app/home/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D188** (keep src/app/integrations/mcp/): src/app/integrations/mcp/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D189** (keep src/app/integrations/mcp/settings/): src/app/integrations/mcp/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D190** (keep src/app/integrations/storage/settings/): src/app/integrations/storage/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D191** (keep src/app/libraries/): src/app/libraries/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D192** (keep src/app/libraries/publish/): src/app/libraries/publish/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D193** (keep src/app/plugins/): src/app/plugins/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D194** (keep src/app/plugins/pointer/): src/app/plugins/pointer/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D195** (keep src/app/plugins/sandbox/): src/app/plugins/sandbox/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D196** (keep src/app/presence/): src/app/presence/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D197** (keep src/app/recent-files/): src/app/recent-files/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D198** (keep src/app/settings/): src/app/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D199** (keep src/app/settings/credentials/): src/app/settings/credentials/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D200** (keep src/app/settings/credentials/preferences/): src/app/settings/credentials/preferences/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D201** (keep src/app/settings/fonts/): src/app/settings/fonts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D202** (keep src/app/settings/media/): src/app/settings/media/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D203** (keep src/app/settings/navigation/): src/app/settings/navigation/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D204** (keep src/app/settings/preferences/): src/app/settings/preferences/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D205** (keep src/app/settings/validation/): src/app/settings/validation/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D206** (keep src/app/shell/): src/app/shell/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D207** (keep src/app/shell/accent/): src/app/shell/accent/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D208** (keep src/app/shell/keyboard/): src/app/shell/keyboard/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D209** (keep src/app/shell/menu/): src/app/shell/menu/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D210** (keep src/app/shell/motion/): src/app/shell/motion/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D211** (keep src/app/shell/notifications/): src/app/shell/notifications/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D212** (keep src/app/shell/share/): src/app/shell/share/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D213** (keep src/app/shell/support/boot/): src/app/shell/support/boot/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D214** (keep src/app/shell/updater/): src/app/shell/updater/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D215** (keep src/app/slides/): src/app/slides/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D216** (keep src/app/storage/save-to/): src/app/storage/save-to/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D217** (keep src/app/storage/sync/): src/app/storage/sync/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D218** (keep src/app/tabs/): src/app/tabs/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D219** (keep src/app/usage/settings/): src/app/usage/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D220** (keep src/app/window/): src/app/window/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D221** (keep src/boot.ts): src/boot.ts stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D222** (keep src/cloud/): src/cloud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D223** (keep src/components/): src/components/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D224** (keep src/components/ColorPicker/): src/components/ColorPicker/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D225** (keep src/components/LayerTree/): src/components/LayerTree/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D226** (keep src/components/MobileHud/): src/components/MobileHud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D227** (keep src/components/assets-panel/): src/components/assets-panel/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D228** (keep src/components/brand/): src/components/brand/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D229** (keep src/components/browser/): src/components/browser/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D230** (keep src/components/canvas/): src/components/canvas/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D231** (keep src/components/canvas/labels/): src/components/canvas/labels/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D232** (keep src/components/canvas/links/): src/components/canvas/links/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D233** (keep src/components/chat/): src/components/chat/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D234** (keep src/components/chat/agent/): src/components/chat/agent/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D235** (keep src/components/chat/attachment/): src/components/chat/attachment/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D236** (keep src/components/chat/composer/): src/components/chat/composer/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D237** (keep src/components/chat/context/): src/components/chat/context/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D238** (keep src/components/chat/failure/): src/components/chat/failure/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D239** (keep src/components/chat/input/): src/components/chat/input/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D240** (keep src/components/chat/reference/): src/components/chat/reference/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D241** (keep src/components/chat/review/): src/components/chat/review/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D242** (keep src/components/chat/stories/): src/components/chat/stories/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D243** (keep src/components/chat/tool/): src/components/chat/tool/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D244** (keep src/components/chat/transcript/): src/components/chat/transcript/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D245** (keep src/components/chat/turn/): src/components/chat/turn/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D246** (keep src/components/chat/usage/): src/components/chat/usage/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D247** (keep src/components/clipboard/): src/components/clipboard/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D248** (keep src/components/cloud-portal/): src/components/cloud-portal/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D249** (keep src/components/cloud-portal/account/): src/components/cloud-portal/account/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D250** (keep src/components/cloud-portal/auth/): src/components/cloud-portal/auth/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D251** (keep src/components/cloud-portal/console/): src/components/cloud-portal/console/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D252** (keep src/components/cloud-portal/layout/): src/components/cloud-portal/layout/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D253** (keep src/components/cloud-portal/sections/): src/components/cloud-portal/sections/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D254** (keep src/components/cloud-portal/table/): src/components/cloud-portal/table/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D255** (keep src/components/cloud/): src/components/cloud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D256** (keep src/components/cloud/account/): src/components/cloud/account/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D257** (keep src/components/cloud/conflict/): src/components/cloud/conflict/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D258** (keep src/components/cloud/connect/): src/components/cloud/connect/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D259** (keep src/components/cloud/integration/): src/components/cloud/integration/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D260** (keep src/components/cloud/invitation/): src/components/cloud/invitation/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D261** (keep src/components/cloud/share/): src/components/cloud/share/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D262** (keep src/components/cloud/status/): src/components/cloud/status/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D263** (keep src/components/cloud/versions/): src/components/cloud/versions/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D264** (keep src/components/cloud/workspace/): src/components/cloud/workspace/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D265** (keep src/components/code-editor/): src/components/code-editor/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D266** (keep src/components/collab-panel/): src/components/collab-panel/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D267** (keep src/components/collab-room/): src/components/collab-room/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D268** (keep src/components/color-picker-panel/): src/components/color-picker-panel/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D269** (keep src/components/commands/): src/components/commands/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D270** (keep src/components/comments/): src/components/comments/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D271** (keep src/components/companion/): src/components/companion/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D272** (keep src/components/design-check/): src/components/design-check/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D273** (keep src/components/design-memory/): src/components/design-memory/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D274** (keep src/components/document/): src/components/document/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D275** (keep src/components/editor/): src/components/editor/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D276** (keep src/components/embed/): src/components/embed/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D277** (keep src/components/export/): src/components/export/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D278** (keep src/components/figjam/): src/components/figjam/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D279** (keep src/components/fill-picker/): src/components/fill-picker/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D280** (keep src/components/fill-picker/shader/): src/components/fill-picker/shader/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D281** (keep src/components/font-picker/): src/components/font-picker/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D282** (keep src/components/font-status/): src/components/font-status/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D283** (keep src/components/fonts/): src/components/fonts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D284** (keep src/components/goodies/): src/components/goodies/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D285** (keep src/components/home/): src/components/home/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D286** (keep src/components/home/cloud/): src/components/home/cloud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D287** (keep src/components/home/design-systems/): src/components/home/design-systems/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D288** (keep src/components/home/document/): src/components/home/document/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D289** (keep src/components/home/drafts/): src/components/home/drafts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D290** (keep src/components/home/recent/): src/components/home/recent/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D291** (keep src/components/home/search/): src/components/home/search/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D292** (keep src/components/home/sidebar/): src/components/home/sidebar/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D293** (keep src/components/home/storage/): src/components/home/storage/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D294** (keep src/components/icon-picker/): src/components/icon-picker/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D295** (keep src/components/icons/): src/components/icons/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D296** (keep src/components/image-ai/): src/components/image-ai/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D297** (keep src/components/inputs/): src/components/inputs/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D298** (keep src/components/layers/): src/components/layers/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D299** (keep src/components/libraries/): src/components/libraries/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D300** (keep src/components/libraries/review/): src/components/libraries/review/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D301** (keep src/components/links/): src/components/links/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D302** (keep src/components/markdown/): src/components/markdown/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D303** (keep src/components/mobile-hud/): src/components/mobile-hud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D304** (keep src/components/photo-picker/): src/components/photo-picker/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D305** (keep src/components/plugins/): src/components/plugins/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D306** (keep src/components/preparation/canvas/): src/components/preparation/canvas/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D307** (keep src/components/preparation/tab/): src/components/preparation/tab/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D308** (keep src/components/presence/): src/components/presence/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D309** (keep src/components/properties/): src/components/properties/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D310** (keep src/components/properties/agent-notes/): src/components/properties/agent-notes/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D311** (keep src/components/properties/arc/): src/components/properties/arc/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D312** (keep src/components/properties/binding/): src/components/properties/binding/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D313** (keep src/components/properties/blend-mode/): src/components/properties/blend-mode/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D314** (keep src/components/properties/browser-node/): src/components/properties/browser-node/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D315** (keep src/components/properties/component-properties/): src/components/properties/component-properties/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D316** (keep src/components/properties/component-properties/behaviour/): src/components/properties/component-properties/behaviour/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D317** (keep src/components/properties/component-properties/instance-swap/): src/components/properties/component-properties/instance-swap/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D318** (keep src/components/properties/component-properties/instance-update/): src/components/properties/component-properties/instance-update/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D319** (keep src/components/properties/component-properties/slot/): src/components/properties/component-properties/slot/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D320** (keep src/components/properties/component-properties/variant/): src/components/properties/component-properties/variant/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D321** (keep src/components/properties/connector/): src/components/properties/connector/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D322** (keep src/components/properties/constraints/): src/components/properties/constraints/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D323** (keep src/components/properties/design-memory/): src/components/properties/design-memory/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D324** (keep src/components/properties/effects/): src/components/properties/effects/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D325** (keep src/components/properties/frame-presets/): src/components/properties/frame-presets/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D326** (keep src/components/properties/icon/): src/components/properties/icon/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D327** (keep src/components/properties/item-list/): src/components/properties/item-list/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D328** (keep src/components/properties/layout/): src/components/properties/layout/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D329** (keep src/components/properties/layout/alignment/): src/components/properties/layout/alignment/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D330** (keep src/components/properties/layout/flex/): src/components/properties/layout/flex/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D331** (keep src/components/properties/layout/grid/): src/components/properties/layout/grid/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D332** (keep src/components/properties/layout/guides/): src/components/properties/layout/guides/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D333** (keep src/components/properties/layout/padding/): src/components/properties/layout/padding/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D334** (keep src/components/properties/layout/size/): src/components/properties/layout/size/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D335** (keep src/components/properties/paint/): src/components/properties/paint/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D336** (keep src/components/properties/panel/): src/components/properties/panel/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D337** (keep src/components/properties/prototype/): src/components/properties/prototype/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D338** (keep src/components/properties/scale/): src/components/properties/scale/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D339** (keep src/components/properties/script/): src/components/properties/script/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D340** (keep src/components/properties/selection/): src/components/properties/selection/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D341** (keep src/components/properties/shader-effect/): src/components/properties/shader-effect/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D342** (keep src/components/properties/shape-with-text/): src/components/properties/shape-with-text/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D343** (keep src/components/properties/shared-style/): src/components/properties/shared-style/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D344** (keep src/components/properties/status/): src/components/properties/status/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D345** (keep src/components/properties/sticky/): src/components/properties/sticky/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D346** (keep src/components/properties/stroke/): src/components/properties/stroke/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D347** (keep src/components/properties/text-content/): src/components/properties/text-content/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D348** (keep src/components/properties/typography/): src/components/properties/typography/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D349** (keep src/components/properties/variable-modes/): src/components/properties/variable-modes/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D350** (keep src/components/properties/variations/): src/components/properties/variations/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D351** (keep src/components/properties/visibility/): src/components/properties/visibility/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D352** (keep src/components/recovery/): src/components/recovery/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D353** (keep src/components/save-to/): src/components/save-to/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D354** (keep src/components/selection/): src/components/selection/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D355** (keep src/components/settings/): src/components/settings/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D356** (keep src/components/settings/agents/): src/components/settings/agents/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D357** (keep src/components/settings/ai-setup/): src/components/settings/ai-setup/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D358** (keep src/components/settings/capability/): src/components/settings/capability/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D359** (keep src/components/settings/chat/): src/components/settings/chat/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D360** (keep src/components/settings/cloud/): src/components/settings/cloud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D361** (keep src/components/settings/credentials/): src/components/settings/credentials/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D362** (keep src/components/settings/diagnostics/): src/components/settings/diagnostics/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D363** (keep src/components/settings/editor/): src/components/settings/editor/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D364** (keep src/components/settings/fonts/): src/components/settings/fonts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D365** (keep src/components/settings/general/): src/components/settings/general/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D366** (keep src/components/settings/layout/): src/components/settings/layout/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D367** (keep src/components/settings/mcp/): src/components/settings/mcp/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D368** (keep src/components/settings/media/): src/components/settings/media/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D369** (keep src/components/settings/models/): src/components/settings/models/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D370** (keep src/components/settings/notifications/): src/components/settings/notifications/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D371** (keep src/components/settings/plugins/): src/components/settings/plugins/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D372** (keep src/components/settings/prompts/): src/components/settings/prompts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D373** (keep src/components/settings/provider-select/): src/components/settings/provider-select/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D374** (keep src/components/settings/provider/): src/components/settings/provider/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D375** (keep src/components/settings/skills/): src/components/settings/skills/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D376** (keep src/components/settings/storage/): src/components/settings/storage/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D377** (keep src/components/settings/tool-access/): src/components/settings/tool-access/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D378** (keep src/components/settings/toolbar/): src/components/settings/toolbar/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D379** (keep src/components/settings/usage/): src/components/settings/usage/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D380** (keep src/components/shader-mode/): src/components/shader-mode/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D381** (keep src/components/shapes/): src/components/shapes/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D382** (keep src/components/shell/): src/components/shell/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D383** (keep src/components/shortcuts/): src/components/shortcuts/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D384** (keep src/components/slides/): src/components/slides/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D385** (keep src/components/statuses/): src/components/statuses/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D386** (keep src/components/toolbar/): src/components/toolbar/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D387** (keep src/components/ui/binding/): src/components/ui/binding/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D388** (keep src/components/ui/button/): src/components/ui/button/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D389** (keep src/components/ui/collapsible/): src/components/ui/collapsible/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D390** (keep src/components/ui/date/): src/components/ui/date/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D391** (keep src/components/ui/dialog/): src/components/ui/dialog/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D392** (keep src/components/ui/direction/): src/components/ui/direction/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D393** (keep src/components/ui/drop/): src/components/ui/drop/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D394** (keep src/components/ui/feedback/): src/components/ui/feedback/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D395** (keep src/components/ui/input/): src/components/ui/input/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D396** (keep src/components/ui/list/): src/components/ui/list/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D397** (keep src/components/ui/menu/): src/components/ui/menu/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D398** (keep src/components/ui/overlay/): src/components/ui/overlay/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D399** (keep src/components/ui/paint/): src/components/ui/paint/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D400** (keep src/components/ui/panel/): src/components/ui/panel/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D401** (keep src/components/ui/select/): src/components/ui/select/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D402** (keep src/components/ui/table/): src/components/ui/table/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D403** (keep src/components/ui/tabs/): src/components/ui/tabs/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D404** (keep src/components/ui/toggle/): src/components/ui/toggle/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D405** (keep src/components/updater/): src/components/updater/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D406** (keep src/components/variables/): src/components/variables/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D407** (keep src/components/variables/formula-field/): src/components/variables/formula-field/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D408** (keep src/components/voice-call/): src/components/voice-call/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D409** (keep src/router.ts): src/router.ts stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D410** (keep src/updater.ts): src/updater.ts stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D411** (keep src/views/): src/views/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D412** (keep src/views/cloud/): src/views/cloud/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D413** (keep tools/generate/demo/src/document/): tools/generate/demo/src/document/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D414** (keep tools/generate/demo/src/document/player/): tools/generate/demo/src/document/player/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D415** (blocked packages/core/src/io/formats/pdf/): packages/core/src/io/formats/pdf/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D416** (blocked packages/design-jsx/src/render.ts): packages/design-jsx/src/render.ts is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D417** (blocked src/app/code/sandbox/worker/): src/app/code/sandbox/worker/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D418** (blocked src/app/code/script/sandbox/worker/): src/app/code/script/sandbox/worker/ is blocked: Uses dynamic code (eval, code built at runtime or computed imports). Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D419** (blocked tools/checks/cloud-off/src/index.ts): tools/checks/cloud-off/src/index.ts is blocked: `vite` has no Rust equivalent. Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D420** (blocked vite/boot-splash/): vite/boot-splash/ is blocked: `vite` has no Rust equivalent. Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D421** (blocked vite/inline-script.ts): vite/inline-script.ts is blocked: `vite` has no Rust equivalent. Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D422** (blocked vite/server.ts): vite/server.ts is blocked: `vite` has no Rust equivalent. Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D423** (dependency vite): No crate does what vite does (used by 4 units; Dev server or UI framework: keep in JS). Reimplement what the app uses, or drop the feature?

> Reimplement only the part the app uses, proved by its recorded cases

**D424** (dependency @vueuse/core): Which crate replaces @vueuse/core (used by 158 units)?

> Research it against primary sources into rust/research/@vueuse-core.md before porting what uses it

**D425** (dependency reka-ui): Which crate replaces reka-ui (used by 98 units)?

> Research it against primary sources into rust/research/reka-ui.md before porting what uses it

**D426** (dependency tailwind-variants): Which crate replaces tailwind-variants (used by 89 units)?

> Research it against primary sources into rust/research/tailwind-variants.md before porting what uses it

**D427** (dependency storybook): Which crate replaces storybook (used by 82 units)?

> Research it against primary sources into rust/research/storybook.md before porting what uses it

**D428** (dependency js-base64): Which crate replaces js-base64 (used by 55 units)?

> Research it against primary sources into rust/research/js-base64.md before porting what uses it

**D429** (dependency @tauri-apps/api): Which crate replaces @tauri-apps/api (used by 30 units)?

> Research it against primary sources into rust/research/@tauri-apps-api.md before porting what uses it

**D430** (dependency ai): Which crate replaces ai (used by 23 units)?

> Research it against primary sources into rust/research/ai.md before porting what uses it

**D431** (dependency @tauri-apps/plugin-fs): Which crate replaces @tauri-apps/plugin-fs (used by 14 units)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-fs.md before porting what uses it

**D432** (dependency fflate): Which crate replaces fflate (used by 14 units)?

> Research it against primary sources into rust/research/fflate.md before porting what uses it

**D433** (dependency dedent): Which crate replaces dedent (used by 11 units)?

> Research it against primary sources into rust/research/dedent.md before porting what uses it

**D434** (dependency @tauri-apps/plugin-dialog): Which crate replaces @tauri-apps/plugin-dialog (used by 9 units)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-dialog.md before porting what uses it

**D435** (dependency @noble/hashes): Which crate replaces @noble/hashes (used by 8 units)?

> Research it against primary sources into rust/research/@noble-hashes.md before porting what uses it

**D436** (dependency entities): Which crate replaces entities (used by 8 units)?

> Research it against primary sources into rust/research/entities.md before porting what uses it

**D437** (dependency @codemirror/view): Which crate replaces @codemirror/view (used by 7 units)?

> Research it against primary sources into rust/research/@codemirror-view.md before porting what uses it

**D438** (dependency ufo): Which crate replaces ufo (used by 7 units)?

> Research it against primary sources into rust/research/ufo.md before porting what uses it

**D439** (dependency kysely): Which crate replaces kysely (used by 6 units)?

> Research it against primary sources into rust/research/kysely.md before porting what uses it

**D440** (dependency @codemirror/autocomplete): Which crate replaces @codemirror/autocomplete (used by 5 units)?

> Research it against primary sources into rust/research/@codemirror-autocomplete.md before porting what uses it

**D441** (dependency @codemirror/language): Which crate replaces @codemirror/language (used by 5 units)?

> Research it against primary sources into rust/research/@codemirror-language.md before porting what uses it

**D442** (dependency @codemirror/state): Which crate replaces @codemirror/state (used by 5 units)?

> Research it against primary sources into rust/research/@codemirror-state.md before porting what uses it

**D443** (dependency @modelcontextprotocol/client): Which crate replaces @modelcontextprotocol/client (used by 5 units)?

> Research it against primary sources into rust/research/@modelcontextprotocol-client.md before porting what uses it

**D444** (dependency @nanostores/i18n): Which crate replaces @nanostores/i18n (used by 5 units)?

> Research it against primary sources into rust/research/@nanostores-i18n.md before porting what uses it

**D445** (dependency @nanostores/vue): Which crate replaces @nanostores/vue (used by 5 units)?

> Research it against primary sources into rust/research/@nanostores-vue.md before porting what uses it

**D446** (dependency @tanstack/vue-table): Which crate replaces @tanstack/vue-table (used by 5 units)?

> Research it against primary sources into rust/research/@tanstack-vue-table.md before porting what uses it

**D447** (dependency @tauri-apps/plugin-shell): Which crate replaces @tauri-apps/plugin-shell (used by 5 units)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-shell.md before porting what uses it

**D448** (dependency @unhead/vue): Which crate replaces @unhead/vue (used by 5 units)?

> Research it against primary sources into rust/research/@unhead-vue.md before porting what uses it

**D449** (dependency @valibot/to-json-schema): Which crate replaces @valibot/to-json-schema (used by 5 units)?

> Research it against primary sources into rust/research/@valibot-to-json-schema.md before porting what uses it

**D450** (dependency parse5): Which crate replaces parse5 (used by 5 units)?

> Research it against primary sources into rust/research/parse5.md before porting what uses it

**D451** (dependency yjs): Which crate replaces yjs (used by 5 units)?

> Research it against primary sources into rust/research/yjs.md before porting what uses it

**D452** (dependency @acemir/cssom): Which crate replaces @acemir/cssom (used by 4 units)?

> Research it against primary sources into rust/research/@acemir-cssom.md before porting what uses it

**D453** (dependency @ai-sdk/valibot): Which crate replaces @ai-sdk/valibot (used by 4 units)?

> Research it against primary sources into rust/research/@ai-sdk-valibot.md before porting what uses it

**D454** (dependency @codemirror/commands): Which crate replaces @codemirror/commands (used by 4 units)?

> Research it against primary sources into rust/research/@codemirror-commands.md before porting what uses it

**D455** (dependency @playwright/test): Which crate replaces @playwright/test (used by 4 units)?

> Research it against primary sources into rust/research/@playwright-test.md before porting what uses it

**D456** (dependency @xmldom/xmldom): Which crate replaces @xmldom/xmldom (used by 4 units)?

> Research it against primary sources into rust/research/@xmldom-xmldom.md before porting what uses it

**D457** (dependency canvaskit-wasm): Which crate replaces canvaskit-wasm (used by 4 units)?

> Research it against primary sources into rust/research/canvaskit-wasm.md before porting what uses it

**D458** (dependency culori): Which crate replaces culori (used by 4 units)?

> Research it against primary sources into rust/research/culori.md before porting what uses it

**D459** (dependency mdast-util-from-markdown): Which crate replaces mdast-util-from-markdown (used by 4 units)?

> Research it against primary sources into rust/research/mdast-util-from-markdown.md before porting what uses it

**D460** (dependency tailwindcss): Which crate replaces tailwindcss (used by 4 units)?

> Research it against primary sources into rust/research/tailwindcss.md before porting what uses it

**D461** (dependency @ai-sdk/anthropic): Which crate replaces @ai-sdk/anthropic (used by 3 units)?

> Research it against primary sources into rust/research/@ai-sdk-anthropic.md before porting what uses it

**D462** (dependency @ai-sdk/openai): Which crate replaces @ai-sdk/openai (used by 3 units)?

> Research it against primary sources into rust/research/@ai-sdk-openai.md before porting what uses it

**D463** (dependency @codemirror/lint): Which crate replaces @codemirror/lint (used by 3 units)?

> Research it against primary sources into rust/research/@codemirror-lint.md before porting what uses it

**D464** (dependency @internationalized/date): Which crate replaces @internationalized/date (used by 3 units)?

> Research it against primary sources into rust/research/@internationalized-date.md before porting what uses it

**D465** (dependency better-auth): Which crate replaces better-auth (used by 3 units)?

> Research it against primary sources into rust/research/better-auth.md before porting what uses it

**D466** (dependency bun): Which crate replaces bun (used by 3 units)?

> Research it against primary sources into rust/research/bun.md before porting what uses it

**D467** (dependency harfbuzzjs): Which crate replaces harfbuzzjs (used by 3 units)?

> Research it against primary sources into rust/research/harfbuzzjs.md before porting what uses it

**D468** (dependency image-size): Which crate replaces image-size (used by 3 units)?

> Research it against primary sources into rust/research/image-size.md before porting what uses it

**D469** (dependency lib0): Which crate replaces lib0 (used by 3 units)?

> Research it against primary sources into rust/research/lib0.md before porting what uses it

**D470** (dependency motion-v): Which crate replaces motion-v (used by 3 units)?

> Research it against primary sources into rust/research/motion-v.md before porting what uses it

**D471** (dependency shaders): Which crate replaces shaders (used by 3 units)?

> Research it against primary sources into rust/research/shaders.md before porting what uses it

**D472** (dependency svgpath): Which crate replaces svgpath (used by 3 units)?

> Research it against primary sources into rust/research/svgpath.md before porting what uses it

**D473** (dependency tailwind-merge): Which crate replaces tailwind-merge (used by 3 units)?

> Research it against primary sources into rust/research/tailwind-merge.md before porting what uses it

**D474** (dependency twirlwind): Which crate replaces twirlwind (used by 3 units)?

> Research it against primary sources into rust/research/twirlwind.md before porting what uses it

**D475** (dependency vee-validate): Which crate replaces vee-validate (used by 3 units)?

> Research it against primary sources into rust/research/vee-validate.md before porting what uses it

**D476** (dependency @agentclientprotocol/sdk): Which crate replaces @agentclientprotocol/sdk (used by 2 units)?

> Research it against primary sources into rust/research/@agentclientprotocol-sdk.md before porting what uses it

**D477** (dependency @ai-sdk/google): Which crate replaces @ai-sdk/google (used by 2 units)?

> Research it against primary sources into rust/research/@ai-sdk-google.md before porting what uses it

**D478** (dependency @atlaskit/pragmatic-drag-and-drop): Which crate replaces @atlaskit/pragmatic-drag-and-drop (used by 2 units)?

> Research it against primary sources into rust/research/@atlaskit-pragmatic-drag-and-drop.md before porting what uses it

**D479** (dependency @atlaskit/pragmatic-drag-and-drop-hitbox): Which crate replaces @atlaskit/pragmatic-drag-and-drop-hitbox (used by 2 units)?

> Research it against primary sources into rust/research/@atlaskit-pragmatic-drag-and-drop-hitbox.md before porting what uses it

**D480** (dependency @aws-sdk/client-s3): Which crate replaces @aws-sdk/client-s3 (used by 2 units)?

> Research it against primary sources into rust/research/@aws-sdk-client-s3.md before porting what uses it

**D481** (dependency @better-auth/passkey): Which crate replaces @better-auth/passkey (used by 2 units)?

> Research it against primary sources into rust/research/@better-auth-passkey.md before porting what uses it

**D482** (dependency @hono/node-server): Which crate replaces @hono/node-server (used by 2 units)?

> Research it against primary sources into rust/research/@hono-node-server.md before porting what uses it

**D483** (dependency @lezer/highlight): Which crate replaces @lezer/highlight (used by 2 units)?

> Research it against primary sources into rust/research/@lezer-highlight.md before porting what uses it

**D484** (dependency @lezer/javascript): Which crate replaces @lezer/javascript (used by 2 units)?

> Research it against primary sources into rust/research/@lezer-javascript.md before porting what uses it

**D485** (dependency @modelcontextprotocol/server): Which crate replaces @modelcontextprotocol/server (used by 2 units)?

> Research it against primary sources into rust/research/@modelcontextprotocol-server.md before porting what uses it

**D486** (dependency @oxlint/plugins): Which crate replaces @oxlint/plugins (used by 2 units)?

> Research it against primary sources into rust/research/@oxlint-plugins.md before porting what uses it

**D487** (dependency @realfavicongenerator/generate-favicon): Which crate replaces @realfavicongenerator/generate-favicon (used by 2 units)?

> Research it against primary sources into rust/research/@realfavicongenerator-generate-favicon.md before porting what uses it

**D488** (dependency esrap): Which crate replaces esrap (used by 2 units)?

> Research it against primary sources into rust/research/esrap.md before porting what uses it

**D489** (dependency knap): Which crate replaces knap (used by 2 units)?

> Research it against primary sources into rust/research/knap.md before porting what uses it

**D490** (dependency nanoevents): Which crate replaces nanoevents (used by 2 units)?

> Research it against primary sources into rust/research/nanoevents.md before porting what uses it

**D491** (dependency nanostores): Which crate replaces nanostores (used by 2 units)?

> Research it against primary sources into rust/research/nanostores.md before porting what uses it

**D492** (dependency pixelmatch): Which crate replaces pixelmatch (used by 2 units)?

> Research it against primary sources into rust/research/pixelmatch.md before porting what uses it

**D493** (dependency pkg-types): Which crate replaces pkg-types (used by 2 units)?

> Research it against primary sources into rust/research/pkg-types.md before porting what uses it

**D494** (dependency postcss-value-parser): Which crate replaces postcss-value-parser (used by 2 units)?

> Research it against primary sources into rust/research/postcss-value-parser.md before porting what uses it

**D495** (dependency proper-lockfile): Which crate replaces proper-lockfile (used by 2 units)?

> Research it against primary sources into rust/research/proper-lockfile.md before porting what uses it

**D496** (dependency sucrase): Which crate replaces sucrase (used by 2 units)?

> Research it against primary sources into rust/research/sucrase.md before porting what uses it

**D497** (dependency unplugin-icons): Which crate replaces unplugin-icons (used by 2 units)?

> Research it against primary sources into rust/research/unplugin-icons.md before porting what uses it

**D498** (dependency vue): Which crate replaces vue (used by 2 units)?

> Research it against primary sources into rust/research/vue.md before porting what uses it

**D499** (dependency y-protocols): Which crate replaces y-protocols (used by 2 units)?

> Research it against primary sources into rust/research/y-protocols.md before porting what uses it

**D500** (dependency yoga-layout): Which crate replaces yoga-layout (used by 2 units)?

> Research it against primary sources into rust/research/yoga-layout.md before porting what uses it

**D501** (dependency @ai-sdk/deepseek): Which crate replaces @ai-sdk/deepseek (used by 1 unit)?

> Research it against primary sources into rust/research/@ai-sdk-deepseek.md before porting what uses it

**D502** (dependency @ai-sdk/harness): Which crate replaces @ai-sdk/harness (used by 1 unit)?

> Research it against primary sources into rust/research/@ai-sdk-harness.md before porting what uses it

**D503** (dependency @ai-sdk/harness-pi): Which crate replaces @ai-sdk/harness-pi (used by 1 unit)?

> Research it against primary sources into rust/research/@ai-sdk-harness-pi.md before porting what uses it

**D504** (dependency @ai-sdk/sandbox-just-bash): Which crate replaces @ai-sdk/sandbox-just-bash (used by 1 unit)?

> Research it against primary sources into rust/research/@ai-sdk-sandbox-just-bash.md before porting what uses it

**D505** (dependency @ai-sdk/vue): Which crate replaces @ai-sdk/vue (used by 1 unit)?

> Research it against primary sources into rust/research/@ai-sdk-vue.md before porting what uses it

**D506** (dependency @aws-sdk/s3-request-presigner): Which crate replaces @aws-sdk/s3-request-presigner (used by 1 unit)?

> Research it against primary sources into rust/research/@aws-sdk-s3-request-presigner.md before porting what uses it

**D507** (dependency @codemirror/lang-css): Which crate replaces @codemirror/lang-css (used by 1 unit)?

> Research it against primary sources into rust/research/@codemirror-lang-css.md before porting what uses it

**D508** (dependency @codemirror/lang-html): Which crate replaces @codemirror/lang-html (used by 1 unit)?

> Research it against primary sources into rust/research/@codemirror-lang-html.md before porting what uses it

**D509** (dependency @codemirror/lang-javascript): Which crate replaces @codemirror/lang-javascript (used by 1 unit)?

> Research it against primary sources into rust/research/@codemirror-lang-javascript.md before porting what uses it

**D510** (dependency @codemirror/lang-json): Which crate replaces @codemirror/lang-json (used by 1 unit)?

> Research it against primary sources into rust/research/@codemirror-lang-json.md before porting what uses it

**D511** (dependency @codemirror/merge): Which crate replaces @codemirror/merge (used by 1 unit)?

> Research it against primary sources into rust/research/@codemirror-merge.md before porting what uses it

**D512** (dependency @codemirror/search): Which crate replaces @codemirror/search (used by 1 unit)?

> Research it against primary sources into rust/research/@codemirror-search.md before porting what uses it

**D513** (dependency @floating-ui/vue): Which crate replaces @floating-ui/vue (used by 1 unit)?

> Research it against primary sources into rust/research/@floating-ui-vue.md before porting what uses it

**D514** (dependency @hpcc-js/wasm-zstd): Which crate replaces @hpcc-js/wasm-zstd (used by 1 unit)?

> Research it against primary sources into rust/research/@hpcc-js-wasm-zstd.md before porting what uses it

**D515** (dependency @iconify-json/lucide): Which crate replaces @iconify-json/lucide (used by 1 unit)?

> Research it against primary sources into rust/research/@iconify-json-lucide.md before porting what uses it

**D516** (dependency @iconify/utils): Which crate replaces @iconify/utils (used by 1 unit)?

> Research it against primary sources into rust/research/@iconify-utils.md before porting what uses it

**D517** (dependency @lezer/common): Which crate replaces @lezer/common (used by 1 unit)?

> Research it against primary sources into rust/research/@lezer-common.md before porting what uses it

**D518** (dependency @lobehub/icons-static-svg): Which crate replaces @lobehub/icons-static-svg (used by 1 unit)?

> Research it against primary sources into rust/research/@lobehub-icons-static-svg.md before porting what uses it

**D519** (dependency @openfeature/server-sdk): Which crate replaces @openfeature/server-sdk (used by 1 unit)?

> Research it against primary sources into rust/research/@openfeature-server-sdk.md before porting what uses it

**D520** (dependency @openrouter/ai-sdk-provider): Which crate replaces @openrouter/ai-sdk-provider (used by 1 unit)?

> Research it against primary sources into rust/research/@openrouter-ai-sdk-provider.md before porting what uses it

**D521** (dependency @publint/pack): Which crate replaces @publint/pack (used by 1 unit)?

> Research it against primary sources into rust/research/@publint-pack.md before porting what uses it

**D522** (dependency @realfavicongenerator/image-adapter-node): Which crate replaces @realfavicongenerator/image-adapter-node (used by 1 unit)?

> Research it against primary sources into rust/research/@realfavicongenerator-image-adapter-node.md before porting what uses it

**D523** (dependency @smithy/fetch-http-handler): Which crate replaces @smithy/fetch-http-handler (used by 1 unit)?

> Research it against primary sources into rust/research/@smithy-fetch-http-handler.md before porting what uses it

**D524** (dependency @stream-markdown/code): Which crate replaces @stream-markdown/code (used by 1 unit)?

> Research it against primary sources into rust/research/@stream-markdown-code.md before porting what uses it

**D525** (dependency @sveltejs/acorn-typescript): Which crate replaces @sveltejs/acorn-typescript (used by 1 unit)?

> Research it against primary sources into rust/research/@sveltejs-acorn-typescript.md before porting what uses it

**D526** (dependency @tailwindcss/node): Which crate replaces @tailwindcss/node (used by 1 unit)?

> Research it against primary sources into rust/research/@tailwindcss-node.md before porting what uses it

**D527** (dependency @tauri-apps/cli): Which crate replaces @tauri-apps/cli (used by 1 unit)?

> Research it against primary sources into rust/research/@tauri-apps-cli.md before porting what uses it

**D528** (dependency @tauri-apps/plugin-clipboard-manager): Which crate replaces @tauri-apps/plugin-clipboard-manager (used by 1 unit)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-clipboard-manager.md before porting what uses it

**D529** (dependency @tauri-apps/plugin-notification): Which crate replaces @tauri-apps/plugin-notification (used by 1 unit)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-notification.md before porting what uses it

**D530** (dependency @tauri-apps/plugin-opener): Which crate replaces @tauri-apps/plugin-opener (used by 1 unit)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-opener.md before porting what uses it

**D531** (dependency @tauri-apps/plugin-os): Which crate replaces @tauri-apps/plugin-os (used by 1 unit)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-os.md before porting what uses it

**D532** (dependency @tauri-apps/plugin-process): Which crate replaces @tauri-apps/plugin-process (used by 1 unit)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-process.md before porting what uses it

**D533** (dependency @tauri-apps/plugin-updater): Which crate replaces @tauri-apps/plugin-updater (used by 1 unit)?

> Research it against primary sources into rust/research/@tauri-apps-plugin-updater.md before porting what uses it

**D534** (dependency @trystero-p2p/mqtt): Which crate replaces @trystero-p2p/mqtt (used by 1 unit)?

> Research it against primary sources into rust/research/@trystero-p2p-mqtt.md before porting what uses it

**D535** (dependency @vue-email/components): Which crate replaces @vue-email/components (used by 1 unit)?

> Research it against primary sources into rust/research/@vue-email-components.md before porting what uses it

**D536** (dependency @vue-email/render): Which crate replaces @vue-email/render (used by 1 unit)?

> Research it against primary sources into rust/research/@vue-email-render.md before porting what uses it

**D537** (dependency @vue/compiler-core): Which crate replaces @vue/compiler-core (used by 1 unit)?

> Research it against primary sources into rust/research/@vue-compiler-core.md before porting what uses it

**D538** (dependency agentfmt): Which crate replaces agentfmt (used by 1 unit)?

> Research it against primary sources into rust/research/agentfmt.md before porting what uses it

**D539** (dependency amaro): Which crate replaces amaro (used by 1 unit)?

> Research it against primary sources into rust/research/amaro.md before porting what uses it

**D540** (dependency bowser): Which crate replaces bowser (used by 1 unit)?

> Research it against primary sources into rust/research/bowser.md before porting what uses it

**D541** (dependency cloudflare-redirect-parser): Which crate replaces cloudflare-redirect-parser (used by 1 unit)?

> Research it against primary sources into rust/research/cloudflare-redirect-parser.md before porting what uses it

**D542** (dependency copy-to-clipboard): Which crate replaces copy-to-clipboard (used by 1 unit)?

> Research it against primary sources into rust/research/copy-to-clipboard.md before porting what uses it

**D543** (dependency css-tree): Which crate replaces css-tree (used by 1 unit)?

> Research it against primary sources into rust/research/css-tree.md before porting what uses it

**D544** (dependency cssesc): Which crate replaces cssesc (used by 1 unit)?

> Research it against primary sources into rust/research/cssesc.md before porting what uses it

**D545** (dependency destr): Which crate replaces destr (used by 1 unit)?

> Research it against primary sources into rust/research/destr.md before porting what uses it

**D546** (dependency elkjs): Which crate replaces elkjs (used by 1 unit)?

> Research it against primary sources into rust/research/elkjs.md before porting what uses it

**D547** (dependency fontoxpath): Which crate replaces fontoxpath (used by 1 unit)?

> Research it against primary sources into rust/research/fontoxpath.md before porting what uses it

**D548** (dependency franc): Which crate replaces franc (used by 1 unit)?

> Research it against primary sources into rust/research/franc.md before porting what uses it

**D549** (dependency gifenc): Which crate replaces gifenc (used by 1 unit)?

> Research it against primary sources into rust/research/gifenc.md before porting what uses it

**D550** (dependency hono-rate-limiter): Which crate replaces hono-rate-limiter (used by 1 unit)?

> Research it against primary sources into rust/research/hono-rate-limiter.md before porting what uses it

**D551** (dependency idb): Which crate replaces idb (used by 1 unit)?

> Research it against primary sources into rust/research/idb.md before porting what uses it

**D552** (dependency jison): Which crate replaces jison (used by 1 unit)?

> Research it against primary sources into rust/research/jison.md before porting what uses it

**D553** (dependency jsep): Which crate replaces jsep (used by 1 unit)?

> Research it against primary sources into rust/research/jsep.md before porting what uses it

**D554** (dependency jsondiffpatch): Which crate replaces jsondiffpatch (used by 1 unit)?

> Research it against primary sources into rust/research/jsondiffpatch.md before porting what uses it

**D555** (dependency jspdf): Which crate replaces jspdf (used by 1 unit)?

> Research it against primary sources into rust/research/jspdf.md before porting what uses it

**D556** (dependency mdast-util-gfm): Which crate replaces mdast-util-gfm (used by 1 unit)?

> Research it against primary sources into rust/research/mdast-util-gfm.md before porting what uses it

**D557** (dependency mdast-util-to-string): Which crate replaces mdast-util-to-string (used by 1 unit)?

> Research it against primary sources into rust/research/mdast-util-to-string.md before porting what uses it

**D558** (dependency mediabunny): Which crate replaces mediabunny (used by 1 unit)?

> Research it against primary sources into rust/research/mediabunny.md before porting what uses it

**D559** (dependency micromark-extension-gfm): Which crate replaces micromark-extension-gfm (used by 1 unit)?

> Research it against primary sources into rust/research/micromark-extension-gfm.md before porting what uses it

**D560** (dependency nodemailer): Which crate replaces nodemailer (used by 1 unit)?

> Research it against primary sources into rust/research/nodemailer.md before porting what uses it

**D561** (dependency opencc-js): Which crate replaces opencc-js (used by 1 unit)?

> Research it against primary sources into rust/research/opencc-js.md before porting what uses it

**D562** (dependency package-manager-detector): Which crate replaces package-manager-detector (used by 1 unit)?

> Research it against primary sources into rust/research/package-manager-detector.md before porting what uses it

**D563** (dependency partial-json): Which crate replaces partial-json (used by 1 unit)?

> Research it against primary sources into rust/research/partial-json.md before porting what uses it

**D564** (dependency pptxgenjs): Which crate replaces pptxgenjs (used by 1 unit)?

> Research it against primary sources into rust/research/pptxgenjs.md before porting what uses it

**D565** (dependency qrcode): Which crate replaces qrcode (used by 1 unit)?

> Research it against primary sources into rust/research/qrcode.md before porting what uses it

**D566** (dependency rbush): Which crate replaces rbush (used by 1 unit)?

> Research it against primary sources into rust/research/rbush.md before porting what uses it

**D567** (dependency svg2pdf.js): Which crate replaces svg2pdf.js (used by 1 unit)?

> Research it against primary sources into rust/research/svg2pdf.js.md before porting what uses it

**D568** (dependency tinyexec): Which crate replaces tinyexec (used by 1 unit)?

> Research it against primary sources into rust/research/tinyexec.md before porting what uses it

**D569** (dependency tinykeys): Which crate replaces tinykeys (used by 1 unit)?

> Research it against primary sources into rust/research/tinykeys.md before porting what uses it

**D570** (dependency unifont): Which crate replaces unifont (used by 1 unit)?

> Research it against primary sources into rust/research/unifont.md before porting what uses it

**D571** (dependency unist-util-visit): Which crate replaces unist-util-visit (used by 1 unit)?

> Research it against primary sources into rust/research/unist-util-visit.md before porting what uses it

**D572** (dependency unplugin-vue-components): Which crate replaces unplugin-vue-components (used by 1 unit)?

> Research it against primary sources into rust/research/unplugin-vue-components.md before porting what uses it

**D573** (dependency vite-plugin-pwa): Which crate replaces vite-plugin-pwa (used by 1 unit)?

> Research it against primary sources into rust/research/vite-plugin-pwa.md before porting what uses it

**D574** (dependency vue-stream-markdown): Which crate replaces vue-stream-markdown (used by 1 unit)?

> Research it against primary sources into rust/research/vue-stream-markdown.md before porting what uses it

**D575** (dependency woff2-encoder): Which crate replaces woff2-encoder (used by 1 unit)?

> Research it against primary sources into rust/research/woff2-encoder.md before porting what uses it

**D576** (dependency workbox-core): Which crate replaces workbox-core (used by 1 unit)?

> Research it against primary sources into rust/research/workbox-core.md before porting what uses it

**D577** (dependency workbox-precaching): Which crate replaces workbox-precaching (used by 1 unit)?

> Research it against primary sources into rust/research/workbox-precaching.md before porting what uses it

**D578** (dependency workbox-routing): Which crate replaces workbox-routing (used by 1 unit)?

> Research it against primary sources into rust/research/workbox-routing.md before porting what uses it

**D579** (dependency y-indexeddb): Which crate replaces y-indexeddb (used by 1 unit)?

> Research it against primary sources into rust/research/y-indexeddb.md before porting what uses it

**D580** (dependency @better-auth/core): Which crate replaces @better-auth/core (declared, no unit imports it)?

> Research it against primary sources into rust/research/@better-auth-core.md before porting what uses it

**D581** (dependency @better-auth/utils): Which crate replaces @better-auth/utils (declared, no unit imports it)?

> Research it against primary sources into rust/research/@better-auth-utils.md before porting what uses it

**D582** (dependency @earendil-works/pi-tui): Which crate replaces @earendil-works/pi-tui (declared, no unit imports it)?

> Research it against primary sources into rust/research/@earendil-works-pi-tui.md before porting what uses it

**D583** (dependency @iconify/vue): Which crate replaces @iconify/vue (declared, no unit imports it)?

> Research it against primary sources into rust/research/@iconify-vue.md before porting what uses it

**D584** (dependency @tailwindcss/vite): Which crate replaces @tailwindcss/vite (declared, no unit imports it)?

> Research it against primary sources into rust/research/@tailwindcss-vite.md before porting what uses it

**D585** (dependency happy-dom): Which crate replaces happy-dom (declared, no unit imports it)?

> Research it against primary sources into rust/research/happy-dom.md before porting what uses it

**D586** (dependency vue-router): Which crate replaces vue-router (declared, no unit imports it)?

> Research it against primary sources into rust/research/vue-router.md before porting what uses it

**D587** (dependency es-toolkit): es-toolkit maps to std, itertools only in part (used by 271 units; Only the simple helpers have a std counterpart; merge, get, template, debounce and isEqual have none). Use it?

> Use std, itertools, and record cases for the behavior it does not cover

**D588** (dependency valibot): valibot maps to serde, garde only in part (used by 213 units; Schemas become types plus validation; error messages will differ). Use it?

> Use serde, garde, and record cases for the behavior it does not cover

**D589** (dependency hono): hono maps to axum only in part (used by 23 units; Middleware ports by hand). Use it?

> Use axum, and record cases for the behavior it does not cover

**D590** (dependency citty): citty maps to clap only in part (used by 11 units; clap is strict; minimist and yargs accept what clap rejects: record the argument shapes your CLI really gets). Use it?

> Use clap, and record cases for the behavior it does not cover

**D591** (dependency typescript): typescript maps to oxc only in part (used by 4 units; Parsing is covered. Type checking has no Rust equivalent). Use it?

> Use oxc, and record cases for the behavior it does not cover

**D592** (dependency yaml): yaml maps to saphyr, serde_yaml_ng only in part (used by 3 units; Parsing is covered. No crate rewrites YAML while keeping comments and layout). Use it?

> Use saphyr, serde_yaml_ng, and record cases for the behavior it does not cover

**D593** (dependency fuse.js): fuse.js maps to nucleo, fuzzy-matcher only in part (used by 1 unit; Scores and ranking order differ). Use it?

> Use nucleo, fuzzy-matcher, and record cases for the behavior it does not cover

**D594** (tangled units): packages/cloud/src/contract/, packages/cloud/src/contract/admin/ import each other (1802 lines). Port them as one piece?

> Yes: one piece in wave 0, no glue between its parts

**D595** (tangled units): src/theme/, src/theme/paint/, src/theme/panel/field/ import each other (796 lines). Port them as one piece?

> Yes: one piece in wave 0, no glue between its parts

**D596** (tangled units): packages/design-jsx/src/component-properties.ts, packages/design-jsx/src/overrides/, packages/design-jsx/src/paints.ts, packages/design-jsx/src/props-overrides.ts, packages/design-jsx/src/schema.ts, packages/design-jsx/src/tree.ts, packages/design-jsx/src/variables/ import each other (2259 lines). Port them as one piece?

> Yes: one piece in wave 1, no glue between its parts

**D597** (tangled units): packages/dom-css/src/behaviours/, packages/dom-css/src/behaviours/states/, packages/dom-css/src/export/, packages/dom-css/src/export/components/, packages/dom-css/src/export/components/react/, packages/dom-css/src/export/storybook/, packages/dom-css/src/tokens/, packages/dom-css/src/types.ts import each other (8063 lines). Port them as one piece?

> Yes: one piece in wave 1, no glue between its parts

**D598** (tangled units): packages/fig/src/node-change/, packages/fig/src/node-change/derived-text/, packages/fig/src/node-change/export/, packages/fig/src/node-change/export/assignments/, packages/fig/src/node-change/generated/, packages/fig/src/node-change/style/, packages/fig/src/node-change/text/, packages/fig/src/node-change/variable/, packages/fig/src/node-change/vector/ import each other (8483 lines). Port them as one piece?

> Yes: one piece in wave 1, no glue between its parts

**D599** (tangled units): packages/mcp/src/skill/, packages/mcp/src/tool/ import each other (1414 lines). Port them as one piece?

> Yes: one piece in wave 1, no glue between its parts

**D600** (tangled units): packages/cloud/src/admin/, packages/cloud/src/admin/api/, packages/cloud/src/admin/audit/, packages/cloud/src/admin/email/, packages/cloud/src/admin/enrollment/, packages/cloud/src/admin/operations/, packages/cloud/src/admin/users/, packages/cloud/src/server/, packages/cloud/src/server/account/, packages/cloud/src/server/ai/, packages/cloud/src/server/api/, packages/cloud/src/server/auth/, packages/cloud/src/server/cleanup/, packages/cloud/src/server/collaboration/, packages/cloud/src/server/collaboration/relay/, packages/cloud/src/server/config/, packages/cloud/src/server/db/, packages/cloud/src/server/db/migrations/, packages/cloud/src/server/documents/, packages/cloud/src/server/documents/versions/, packages/cloud/src/server/email/, packages/cloud/src/server/internal/, packages/cloud/src/server/invitations/, packages/cloud/src/server/pictures/, packages/cloud/src/server/policy/, packages/cloud/src/server/profiles/, packages/cloud/src/server/quota/, packages/cloud/src/server/rate-limit/, packages/cloud/src/server/sharing/, packages/cloud/src/server/sharing/capabilities/, packages/cloud/src/server/sharing/grants/, packages/cloud/src/server/sharing/invitations/, packages/cloud/src/server/workspaces/ import each other (14760 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

**D601** (tangled units): packages/core/src/canvas/, packages/core/src/canvas/gradients/, packages/core/src/canvas/guides/, packages/core/src/canvas/images/, packages/core/src/canvas/issues/, packages/core/src/canvas/labels/, packages/core/src/canvas/node-edit/, packages/core/src/canvas/noise/, packages/core/src/canvas/overlays/, packages/core/src/canvas/overlays/ai/, packages/core/src/canvas/renderer/, packages/core/src/canvas/renderer/chunks/, packages/core/src/canvas/renderer/retained-backing/, packages/core/src/canvas/renderer/tiles/, packages/core/src/canvas/shaders/, packages/core/src/canvas/shadows/, packages/core/src/canvas/strokes/, packages/core/src/canvas/text/, packages/core/src/canvas/text/emoji/, packages/core/src/canvas/text/layout/, packages/core/src/canvas/text/paragraph/, packages/core/src/canvas/text/preparation/, packages/core/src/canvaskit.ts, packages/core/src/clipboard.ts, packages/core/src/clipboard/, packages/core/src/constants.ts, packages/core/src/design-jsx/, packages/core/src/design-jsx/preview/, packages/core/src/design-memory/, packages/core/src/editor/, packages/core/src/editor/alignment/, packages/core/src/editor/bridges/, packages/core/src/editor/clipboard/, packages/core/src/editor/clipboard/paste/, packages/core/src/editor/components/, packages/core/src/editor/components/authoring/, packages/core/src/editor/components/behaviours/, packages/core/src/editor/components/slots/, packages/core/src/editor/components/variants/, packages/core/src/editor/connectors/, packages/core/src/editor/history/, packages/core/src/editor/history/snapshot/, packages/core/src/editor/pages/, packages/core/src/editor/play/, packages/core/src/editor/read-only/, packages/core/src/editor/scale/, packages/core/src/editor/selection/, packages/core/src/editor/shaders/, packages/core/src/editor/shapes/, packages/core/src/editor/state/, packages/core/src/editor/structure/, packages/core/src/editor/structure/group/, packages/core/src/editor/text/, packages/core/src/editor/variations/, packages/core/src/editor/views/, packages/core/src/figma-api/, packages/core/src/figma-api/accessors/, packages/core/src/figma-api/accessors/text/, packages/core/src/figma-api/fonts/, packages/core/src/figma-api/text/, packages/core/src/figma-api/variables/, packages/core/src/geometry/, packages/core/src/geometry/handles/, packages/core/src/icons/, packages/core/src/icons/material-symbols/, packages/core/src/icons/sf-symbols/, packages/core/src/icons/svg/, packages/core/src/io/, packages/core/src/io/formats/, packages/core/src/io/formats/code/, packages/core/src/io/formats/design-tokens/, packages/core/src/io/formats/design-tokens/css/, packages/core/src/io/formats/design-tokens/plan/, packages/core/src/io/formats/design-tokens/sync/, packages/core/src/io/formats/drawio/, packages/core/src/io/formats/fig/, packages/core/src/io/formats/fig/export/, packages/core/src/io/formats/fig/export/patch/, packages/core/src/io/formats/html/, packages/core/src/io/formats/mermaid/, packages/core/src/io/formats/pdf/, packages/core/src/io/formats/pen/, packages/core/src/io/formats/pptx/, packages/core/src/io/formats/raster/, packages/core/src/io/formats/svg/, packages/core/src/io/formats/svg/text/, packages/core/src/io/formats/video/, packages/core/src/kiwi/fig/node-change/, packages/core/src/kiwi/fig/node-change/font/, packages/core/src/kiwi/fig/parse/, packages/core/src/kiwi/fig/population/, packages/core/src/kiwi/fig/session/, packages/core/src/kiwi/fig/session/archive/, packages/core/src/layout.ts, packages/core/src/layout/, packages/core/src/library/, packages/core/src/library/builtin/, packages/core/src/lint/, packages/core/src/lint/rules/, packages/core/src/pairdraw-api/, packages/core/src/prototype/, packages/core/src/prototype/smart-animate/, packages/core/src/rpc/, packages/core/src/text/, packages/core/src/text/font/, packages/core/src/text/path/, packages/core/src/text/requirements/, packages/core/src/text/resolver/, packages/core/src/text/web-font/, packages/core/src/tools/, packages/core/src/tools/analyze/, packages/core/src/tools/analyze/diff/, packages/core/src/tools/analyze/eval/, packages/core/src/tools/analyze/overlaps/, packages/core/src/tools/analyze/responsive/, packages/core/src/tools/codegen/, packages/core/src/tools/create/, packages/core/src/tools/css/, packages/core/src/tools/describe/, packages/core/src/tools/image-ai/, packages/core/src/tools/modify/, packages/core/src/tools/read/, packages/core/src/tools/registry/, packages/core/src/tools/script/, packages/core/src/tools/stock-photo/, packages/core/src/tools/structure/, packages/core/src/tools/styles/, packages/core/src/tools/styles/archetypes/, packages/core/src/tools/variables/, packages/core/src/tools/vector/, packages/core/src/vector/, packages/core/src/vector/vectorize/, packages/core/src/vector/vectorize/svg/ import each other (106053 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

**D602** (tangled units): packages/fig/src/document/, packages/fig/src/document/bindings/, packages/fig/src/instance-overrides/, packages/fig/src/instance-overrides/bindings/, packages/fig/src/instance-overrides/occurrence/, packages/fig/src/instance-overrides/scale/, packages/fig/src/instance-overrides/style/, packages/fig/src/record-patch/ import each other (5245 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

**D603** (tangled units): packages/mermaid/src/flowchart/, packages/mermaid/src/label.ts import each other (520 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

**D604** (tangled units): packages/scene-graph/src/agent-notes/, packages/scene-graph/src/ancestor-turn.ts, packages/scene-graph/src/arrow-caps.ts, packages/scene-graph/src/behaviours/, packages/scene-graph/src/bindings.ts, packages/scene-graph/src/browser-node/, packages/scene-graph/src/buffered-events.ts, packages/scene-graph/src/canvas-layout.ts, packages/scene-graph/src/color/, packages/scene-graph/src/comments/, packages/scene-graph/src/components/, packages/scene-graph/src/connectors/, packages/scene-graph/src/constants.ts, packages/scene-graph/src/coordinate.ts, packages/scene-graph/src/copy.ts, packages/scene-graph/src/design-memory/, packages/scene-graph/src/effects.ts, packages/scene-graph/src/empty-values.ts, packages/scene-graph/src/events.ts, packages/scene-graph/src/fields/, packages/scene-graph/src/figjam/, packages/scene-graph/src/generated/, packages/scene-graph/src/geometry.ts, packages/scene-graph/src/graph.ts, packages/scene-graph/src/grid-values.ts, packages/scene-graph/src/guides.ts, packages/scene-graph/src/hit-test.ts, packages/scene-graph/src/hit-test/, packages/scene-graph/src/icons/, packages/scene-graph/src/index.ts, packages/scene-graph/src/instances/, packages/scene-graph/src/layout/, packages/scene-graph/src/node-defaults.ts, packages/scene-graph/src/parse-path.ts, packages/scene-graph/src/plugin-data/, packages/scene-graph/src/polygon.ts, packages/scene-graph/src/preview.ts, packages/scene-graph/src/resize.ts, packages/scene-graph/src/scaling/, packages/scene-graph/src/shaders/, packages/scene-graph/src/shape-with-text/, packages/scene-graph/src/shared-styles.ts, packages/scene-graph/src/slots/, packages/scene-graph/src/source-metadata.ts, packages/scene-graph/src/statuses/, packages/scene-graph/src/strokes.ts, packages/scene-graph/src/text/, packages/scene-graph/src/token-sources/, packages/scene-graph/src/types.ts, packages/scene-graph/src/variables/, packages/scene-graph/src/variables/formula/, packages/scene-graph/src/variations/, packages/scene-graph/src/vector-network.ts import each other (20204 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

**D605** (tangled units): packages/cloud/src/client/, packages/cloud/src/client/auth/, packages/cloud/src/client/portal/ import each other (1822 lines). Port them as one piece?

> Yes: one piece in wave 3, no glue between its parts

**D606** (tangled units): packages/design-jsx/src/connectors.ts, packages/design-jsx/src/elements.ts, packages/design-jsx/src/export/, packages/design-jsx/src/shapes-with-text.ts import each other (2390 lines). Port them as one piece?

> Yes: one piece in wave 3, no glue between its parts

**D607** (tangled units): packages/dom-css/src/import/, packages/dom-css/src/runtime/, packages/dom-css/src/runtime/headless/ import each other (2601 lines). Port them as one piece?

> Yes: one piece in wave 3, no glue between its parts

**D608** (tangled units): packages/cli/src/commands/export/, packages/cli/src/commands/export/storybook/ import each other (983 lines). Port them as one piece?

> Yes: one piece in wave 4, no glue between its parts

**D609** (tangled units): packages/pen/src/annotations.ts, packages/pen/src/icons.ts, packages/pen/src/nodes.ts, packages/pen/src/slots.ts import each other (617 lines). Port them as one piece?

> Yes: one piece in wave 5, no glue between its parts

**D610** (tangled units): packages/cloud/src/runtime/node/, packages/cloud/src/runtime/node/ai-relay/ import each other (586 lines). Port them as one piece?

> Yes: one piece in wave 6, no glue between its parts

**D611** (tangled units): src/app/ai/agents/acp/auth/, src/app/ai/agents/host/ import each other (646 lines). Port them as one piece?

> Yes: one piece in wave 11, no glue between its parts

**D612** (tangled units): src/app/ai/providers/, src/app/ai/providers/bedrock/, src/app/ai/providers/chatgpt/, src/app/ai/providers/vertex/ import each other (1036 lines). Port them as one piece?

> Yes: one piece in wave 11, no glue between its parts

**D613** (tangled units): src/app/automation/, src/app/automation/bridge/ import each other (2096 lines). Port them as one piece?

> Yes: one piece in wave 11, no glue between its parts

**D614** (tangled units): src/app/cloud/integration/, src/app/integrations/storage/, src/app/integrations/storage/cloud/, src/app/integrations/storage/s3/ import each other (1782 lines). Port them as one piece?

> Yes: one piece in wave 11, no glue between its parts

**D615** (tangled units): src/app/editor/clipboard/, src/app/editor/clipboard/system/ import each other (581 lines). Port them as one piece?

> Yes: one piece in wave 11, no glue between its parts

