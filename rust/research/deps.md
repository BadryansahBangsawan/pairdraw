# Runtime dependencies → Rust crates

## Question

Which Rust crate (or port) replaces each runtime npm dependency that the kept Pairdraw code uses? How close is its output to what the TS code records, and which dependencies have no good Rust equivalent?

Scope: non-dev `dependencies` and `peerDependencies` of `package.json` and `packages/*/package.json` at TS reference commit `003ed1ce49`. Versions come from `bun.lock`. Crate versions are crates.io `max_stable_version`, read 2026-12-09. Uses are cited as `path:line` (the import or call site).

## Verdict

1. **Most kept deps map to a mature crate or a small port.** Crates to pin: `sha1 =0.11.0`, `imagesize =0.15.0`, `base64 =0.23.1` (also pinned by `fig-format.md`), `html5ever =0.40.1`, `roxmltree =0.21.2`, `oxc_parser`/`oxc_ast`/`oxc_transformer =0.162.0`, `rmcp =3.12.1`, `axum =0.8.9`, `tokio-tungstenite =0.30.0`, `clap =4.6.10`, `reqwest =0.13.5`, `rstar =0.14.0`, `saphyr =0.4.1`, `icu_plurals`/`icu_decimal`/`icu_datetime =2.4.0`, `jiff =1.1.1`, `pulldown-cmark =0.13.6`, `cssparser =0.38.0`, `htmlize =1.1.0` (decode only), `itertools =0.15.0`. Confidence: medium-high.
2. **Port these in-house with recorded cases. No crate gives the same output.** culori subset, svgpath, pixelmatch 7.2.0, fuse.js scoring, postcss-value-parser, cssesc, entities escaping, jsep, jsondiffpatch (array LCS + delta format), jsdiff `createTwoFilesPatch`, @iconify/utils `iconToSVG`, twirlwind, agentfmt, package-manager-detector, esrap's TS/TSX printer, valibot messages and its JSON Schema output, the nanostores-i18n `params`/`count` formatter, and the opencc `TSCharacters` lookup (embed the same dictionary). Each is small to medium (100 to 3,000 lines) and permissively licensed. Confidence: high that the crates differ, medium on effort.
3. **SVG import:** port Pairdraw's own walker (`core/src/icons/svg*.ts`, `core/src/vector/vectorize/svg/*`) on `roxmltree`, plus a port of svgpath. **Do not use usvg.** usvg normalizes the tree (shapes become paths, `use` is resolved, groups are flattened or removed), so the recorded scene graph would change. Confidence: high.
4. **PDF:** no crate can reproduce jsPDF's bytes. Keep today's pipeline shape: Pairdraw SVG export (ported), then **`krilla =0.8.2` + `krilla-svg =0.8.1`**, the successor of typst's svg2pdf. The `svg2pdf` crate 0.13.0 (2025-03-04) is stale on usvg 0.45. Fallback: skia-safe's `pdf` module, which is already in the prebuilt archives (`renderer.md`). Compare PDFs by rasterized pages and by the `PDFExportResult` report, never by bytes. Confidence: medium.
5. **Blockers for the owner (no Rust equivalent, and v1 forbids a JS engine):**
   - (a) **Design JSX `render`** evaluates arbitrary JavaScript with `new Function` (`packages/design-jsx/src/render.ts:235`), and the agent skill tells agents to use `.map`, `Array.from`, and `const` statements (`skills/pairdraw/references/design-authoring.md:46`).
   - (b) **Tailwind v4 `compile()`** in HTML/JSX import (`packages/dom-css/src/import/tailwind.ts:15`).
   - (c) **elkjs** (already flagged by `layout.md`).
   - (d) **HTML import in the app uses the browser's CSS cascade** (`packages/dom-css/src/runtime/index.ts:9-11`). A Rust port can only replicate the headless runtime, which the CLI uses.

   Recommendation: allow one embedded engine (`rquickjs =0.15.0` or `boa_engine =0.22.0`), scoped to design JSX, Tailwind compile, and ELK, or explicitly drop or limit those features. See Open questions.

## Evidence: the table

Fit: **same** = same output for the recorded cases; **close** = same semantics, but edge cases or formatting differ; **different** = a rewrite or normalization is needed; **none** = no crate.

### A. Scene graph, color, geometry, engine (kept)

| npm (version) | Pairdraw use | Rust | Fit | Trap |
|---|---|---|---|---|
| culori 4.0.2 | color parse/convert/gamut, `packages/scene-graph/src/color/management.ts:35-41`, `profile.ts:7-11`, `okhcl.ts:24-28`, `contrast.ts:1`; tokens `core/src/io/formats/design-tokens/css/values.ts:225-230` | **port subset** (`palette 0.7.7` and `color 0.3.3` only as references) | different → port | See §1 |
| svgpath 2.6.0 | path normalize (`unarc`, `unshort`, `abs`, transform, `toString`) `packages/scene-graph/src/parse-path.ts:159`, `core/src/vector/vectorize/svg/transform.ts:54-101` | **port** (svgtypes 0.16.2 or kurbo 0.13.1 parse only) | different → port | §3 |
| postcss-value-parser 4.2.0 | CSS value AST `packages/scene-graph/src/css/values.ts:1`, `css/grid.ts:1`, `css/gradient.ts:1`, `dom-css/src/tokens/expression.ts:1` | **port** (~400 lines); `cssparser 0.38.0` tokenizer as an alternative | close→port | §5 |
| @noble/hashes 2.4.0 | SHA-1 image/asset keys `packages/scene-graph/src/images.ts:15`, `asset-keys.ts:1` | `sha1 0.11.0` + `hex` | same | Lowercase hex, as `bytesToHex` produces |
| image-size 2.0.4 | image header dims/type `packages/scene-graph/src/images.ts:3`, `drawio/src/embedded.ts:2` | `imagesize 0.15.0` | close | Type set and EXIF orientation handling differ. Record every placed format (PNG, JPEG, WebP, GIF, AVIF, SVG) |
| nanoevents 9.1.0 | emitters `core/src/editor/create.ts:2`, `scene-graph/src/buffered-events.ts:1` | std (Vec of callbacks) | same | nanoevents calls listeners in subscription order and copies the list during emit: keep both |
| es-toolkit 1.52.0 | 503 imports; top: isEqual, uniq, pick, compact, omit, isEmptyObject, isPlainObject, uniqBy, groupBy, mapValues, clamp, sumBy, sortBy, camelCase/kebabCase/pascalCase/upperFirst | std + `itertools 0.15.0` + small helpers | close | §8 |
| valibot 1.5.0 (+ @valibot/to-json-schema 1.8.0) | 378 imports; tool args `core/src/tools/schema.ts:240-263`; MCP schemas `packages/mcp/src/tool/registration.ts:11`; CLI `packages/cli/src/commands/tool.ts:2` | `serde` + hand-written checks; JSON Schema: commit generated schemas or hand-port the generator | different | §7 |
| js-base64 3.9.3 | 51 imports, e.g. `drawio/src/embedded.ts:3` | `base64 0.23.1` with a custom engine | close | §9 |
| rbush 4.0.1 | renderer chunk spatial index `core/src/canvas/renderer/chunks/index.ts:1` | `rstar 0.14.0` | close | Query result order differs from rbush. Sort the hits wherever order reaches drawing or output |
| jsep 1.4.0 | `calc` tool parser `core/src/tools/calc/expression.ts:1` (Pairdraw's own evaluator) | **port** jsep (~1k lines, MIT) | different with `evalexpr 14.0.0` | Operator precedence table and error messages are user-visible in tool results |
| jsondiffpatch 0.7.6 | `diff_*` tools: `objectHash`, `detectMove` `core/src/tools/analyze/diff/projection.ts:84-91` | **port** the array LCS, move detection, and delta format | none | `json-patch 5.0.0` emits RFC 6902, a different format. The delta shape is the tool output |
| diff 8.0.4 | `createTwoFilesPatch` `core/src/tools/analyze/diff/jsx.ts:16` | `similar 3.2.1`, or port jsdiff | close | jsdiff writes an `=====` header line, and its Myers tie-breaking picks different hunks than `similar` in ambiguous cases (hypothesis, not measured). Record outputs |
| fontoxpath 3.34.0 | XPath 3.1 over the scene graph, `query_nodes` `core/src/xpath.ts:1`, `core/src/tools/read/query.ts` | `xee-xpath 0.1.5` (XPath 3.1, over `xot`), or keep a subset | different | xee is 0.1.x (last release 2025-08-21). Function coverage and error text differ. Owner: keep XPath? |
| opencc-js 1.4.2 | Traditional→Simplified table for font fallback `core/src/text/fallbacks.ts:2` | embed the same `TSCharacters` data plus a lookup | same if the data is the same | `ferrous-opencc 0.4.0` may ship another OpenCC dictionary revision |
| @internationalized/date 3.12.3 | date formatting `src/app/i18n/date.ts:6` | `jiff 1.1.1` + `icu_datetime 2.4.0` | close | JSC `Intl` uses ICU from the OS. ICU4X data versions differ, so wording can differ |
| pathe 2.0.3 | paths, e.g. `src/app/document/io/save/targets.ts:1` | std `Path` / `camino 1.2.6` | close | pathe always uses `/`. Windows output differs |
| dedent 1.7.2 | prompt and example text `design-jsx/src/reference/examples.ts:1`, codegen `dom-css/src/export/components/react/index.ts:3` | `indoc 2.0.8` (literals), `textwrap 0.16.4` `dedent` (runtime) | close | dedent also trims the first and last line and handles `${}` interpolation. Compare outputs |

### B. Covered by sibling research (verdicts referenced, not redone)

| npm | Verdict file | Crate |
|---|---|---|
| canvaskit-wasm 0.41.1 | `renderer.md` | skia-safe =0.158.0 |
| harfbuzzjs 1.6.4, woff2-encoder 2.0.0 (`core/src/text/font/woff2.ts:15`), unifont 1.0.3 (`core/src/text/web-font/providers.ts:7`) | `text.md` | skia textlayout, harfrust/skrifa/read-fonts, `wuff =0.2.10`, own `reqwest` client for the 4 unifont providers |
| yoga-layout (grid fork), elkjs 0.12.0 | `layout.md` | own Yoga C++ binding; ELK **has no crate** (kept in JS per `layout.md`, which conflicts with the "no JS engine" rule) |
| fflate 0.8.3, @hpcc-js/wasm-zstd 1.16.2 | `fig-format.md` | flate2 1.1, zip, zstd 0.13.3, serde_json + ryu-js 1.0.4 |
| idb 8.0.3, @tauri-apps/plugin-fs (watch) | `persistence.md` | files under app data, `notify`, `keyring` |
| vue, reka-ui, @vueuse/core, tailwind-variants, tailwind-merge, motion-v, @floating-ui/vue, vue-router, @unhead/vue, vee-validate, @atlaskit/pragmatic-drag-and-drop(-hitbox), nanostores, @nanostores/vue, tinykeys, copy-to-clipboard, @codemirror/*, @lezer/highlight | `ui-framework.md` | replaced by the Rust UI (GPUI + gpui-component 0.13.0 top pick). Clipboard: `arboard 3.7.0` or the framework's own. A code viewer and formula editor are still needed (the codegen view `src/components/code-editor/CodeViewer.vue`, the formula field `src/components/variables/formula-field/`) |

### C. Import/export formats and codegen (kept)

| npm (version) | Pairdraw use | Rust | Fit | Trap |
|---|---|---|---|---|
| @xmldom/xmldom 0.9.12 | SVG parse `core/src/io/formats/svg/document.ts:9-13`; icons `core/src/icons/svg.ts:2`; draw.io `drawio/src/read.ts:1`, `write.ts:1` | `roxmltree 0.21.2` (read); `quick-xml 0.42.0` (draw.io write) | close | §2 |
| parse5 8.0.1 | HTML import `dom-css/src/import/html.ts:1`; headless runtime `dom-css/src/runtime/headless/runtime.ts:5`; bundle serialize `dom-css/src/export/bundle.ts:2`; Mermaid/draw.io labels `mermaid/src/label.ts:2`, `core/src/io/formats/drawio/label.ts:2` | `html5ever 0.40.1` (+ a small own DOM; `markup5ever_rcdom` is "unofficial") | close | §2 |
| entities 8.0.0 | `escapeText`/`escapeAttribute` `dom-css/src/export/html.ts:1`, `emit/src/vue.ts:1`; `escapeUTF8` `core/src/io/formats/svg/node.ts:1`; `decodeHTML` `mermaid/src/label.ts:1` | port the escape functions (a few lines each); `htmlize 1.1.0` for the decode table | close | `html-escape 0.3.1` escapes a different character set. Recorded HTML/SVG strings would differ |
| @acemir/cssom 0.9.31 | style attributes and stylesheets `dom-css/src/import/style-attribute.ts:1`, `runtime/headless/styles.ts:12`, `tokens/cssom-validator.ts:4` | `cssparser 0.38.0` + port the CSSOM pieces Pairdraw uses | different | `lightningcss` is still `1.0.0-alpha.72` and normalizes values when printing. Avoid its printer for recorded output |
| css-tree 3.2.1 | custom properties, `@media`/`@supports` conditions `dom-css/src/tokens/custom-properties.ts:7`, `conditions.ts:2` | `cssparser 0.38.0` + port | different | Error recovery and AST differ |
| cssesc 3.0.0 | selector escaping `dom-css/src/behaviours/states/css.ts:7` | **port** (~100 lines) | close | `cssparser::serialize_identifier` escapes non-ASCII characters and quotes differently |
| tailwindcss 4.3.3 | `compile()` of class lists, HTML/JSX import `dom-css/src/import/tailwind.ts:1,15,24` | **none**. `encre-css 0.21.1` is "TailwindCSS-compatible" but not v4 | none | §6. Owner decision |
| twirlwind 0.4.1 | style → Tailwind classes on export `dom-css/src/export/html.ts:2`; theme namespaces `dom-css/src/tokens/names.ts:3` | **port** (124 KB dist) | none | Class order and arbitrary-value fallback are the exported text |
| sucrase 3.35.1 | TS+JSX → JS for design JSX `design-jsx/src/transform.ts:2,31`; JSX import AST `dom-css/src/import/jsx/source/ast.ts:36` | `oxc_transformer 0.162.0` (JSX pragma `__h`, TS strip) | close | Line mapping: `__source.lineNumber` feeds warning lines (`transform.ts:13-17`). oxc output differs textually, which only matters if a JS engine runs it |
| acorn 8.18.0 | JSX import evaluator `dom-css/src/import/jsx/source/evaluate.ts:1-15`; design-JSX return check `design-jsx/src/transform.ts:1`; emit `emit/src/estree.ts:2` | `oxc_parser 0.162.0` | close | §10 (UTF-16 vs UTF-8 offsets, ESTree vs oxc AST, error text) |
| @lezer/common 1.5.2, @lezer/javascript 1.5.4 | `design-jsx/src/attributes.ts:1`; streaming parse `design-jsx/src/streaming/index.ts:1-2`, used only by `src/app/ai/preview/controller.ts` | `oxc_parser` for `attributes.ts`; streaming is dropped with AI chat | close | `attributes.ts` relies on lezer's error-tolerant tree for partial source. oxc recovers differently |
| esrap 2.3.13 + @sveltejs/acorn-typescript 1.0.13 | print codegen AST `emit/src/jsx.ts:125,145` (`tsx({quotes:'double'})`, indent 2); parse TS `emit/src/estree.ts:12,31` | `oxc_ast` builder + **port of esrap's printer** (~2.9k lines in `src/languages/ts`); `oxc_codegen 0.162.0` only as a fallback | different | §11 |
| @iconify/utils 3.1.4 | `iconToSVG`, `getIconData` `core/src/icons/provider.ts:1`, `core/src/icons/svg.ts:1` | **port** the 2 functions | none | viewBox, rotate/flip transforms and number formatting go into the SVG text |
| yaml 2.9.0 | Mermaid front matter `mermaid/src/source.ts:2`, `flowchart/builder.ts:2` | `saphyr 0.4.1` (YAML 1.2, Value tree) | close | yaml npm defaults to the 1.2 core schema. **Avoid `serde_yaml_ng`** (libyaml, YAML 1.1: `yes`/`no` become booleans). Error messages differ |
| jspdf 4.2.1 + svg2pdf.js 2.8.1 + happy-dom 20.14.6 | PDF: SVG export → svg2pdf on a DOM `core/src/io/formats/pdf/export.ts:117`, `pdf/dom.ts:1,136-165`, `prepare.ts:49` | `krilla 0.8.2` + `krilla-svg 0.8.1` | different | §4 |
| pixelmatch 7.2.0 | `compare` and visual diff `core/src/io/formats/raster/compare.ts:32-35`, `core/src/tools/analyze/diff/visual.ts:122` | **port** (~250 lines, ISC) | same after port | §12 |
| gifenc 1.0.3, mediabunny 1.66.2 | GIF and WebCodecs video export `core/src/io/formats/video/gif.ts:3`, `webcodecs.ts:10` | `gif 0.14.2`; video: owner decision (no WebCodecs natively) | different | Video export is neither kept nor dropped in the brief (`export_video` exists). gifenc's quantizer ≠ `gif`/`color_quant` NeuQuant, so palettes differ |
| pptxgenjs 4.0.1 | PPTX | — | dropped (PPTX export) | — |

### D. CLI, MCP, network (kept)

| npm (version) | Pairdraw use | Rust | Fit | Trap |
|---|---|---|---|---|
| @modelcontextprotocol/server 2.0.0 | `packages/mcp/src/server.ts:5`, `tool/registration.ts:9` | `rmcp 3.12.1` (features `server`, `transport-io`, `transport-streamable-http-server`, `-session`) | close | Record `initialize` (negotiated `protocolVersion`, capabilities), `tools/list` (schema JSON, see §7) and error shapes. The SDKs' defaults differ (not verified field by field) |
| hono 4.13.13 + @hono/node-server 1.19.17 | MCP HTTP `packages/mcp/src/server/lifecycle.ts:8` | `axum 0.8.9` | close | Middleware, CORS and 404 bodies are ported by hand |
| ws 8.21.3 | app bridge socket `packages/mcp/src/server.ts:7`, `server/connections.ts:1` | `tokio-tungstenite 0.30.0` | close | In a native app the bridge to the webview disappears. Keep it only for external clients |
| package-manager-detector 1.8.0 | install-command hint `packages/mcp/src/server/install-command.ts:1-2` | **port** (lockfile and env sniffing) | close | Output strings (`bunx`, `npx`, …) appear in the setup text |
| citty 0.1.6 | CLI arguments `packages/cli/src/index.ts:2` (42 imports) | `clap 4.6.10` (derive) | close | citty accepts `--no-x`, unknown flags and repeated flags that clap rejects. Record the real argument shapes (analyze also flags this) |
| agentfmt 0.1.3 | CLI output `packages/cli/src/format.ts:17`, `commands/tree.ts:1` | **port** (12 KB dist) | same after port | The output text is the contract |
| ofetch 1.5.1, destr 2.0.5 | Iconify API `core/src/icons/api.ts:2`; stock photos `core/src/tools/stock-photo/providers.ts:1`, `requests.ts:1` | `reqwest 0.13.5` + `serde_json 1.0.157` | close | `destr` returns the raw string on invalid JSON and maps `"true"`/`"null"` itself. ofetch retries GET once by default (not verified for 1.5.1). Replicate both |
| @nanostores/i18n 1.3.3 | `createI18n` `packages/vue/src/i18n/create.ts:19`; `params('…{name}')`, `count({one,many})` `packages/vue/src/i18n/messages/panels.ts:30-32`; 10 locales of JSON | own formatter + `icu_plurals 2.4.0`; numbers `icu_decimal 2.4.0` (`src/app/i18n/number.ts:10`) | close | §13 |
| mdast-util-from-markdown, vue-stream-markdown | comment text `src/components/comments/CommentMessage.vue:6` (markdown); chat uses are dropped | `pulldown-cmark 0.13.6` (GFM options) or `comrak 1.4.0` | close | Autolinks and GFM task lists differ at the edges. Comments are display-only |

### E. Dropped (no crate needed)

| Decision | npm |
|---|---|
| In-app AI chat, providers, ACP, Pi | ai, @ai-sdk/* (anthropic, deepseek, google, openai, valibot, vue, harness, harness-pi, sandbox-just-bash), @openrouter/ai-sdk-provider, @agentclientprotocol/sdk, @earendil-works/pi-tui, amaro, partial-json, knap, @stream-markdown/code, micromark-extension-gfm, mdast-util-gfm, mdast-util-to-string; `ai` in the CLI agent run (`packages/cli/src/agent/run.ts:4-6`) |
| Cloud (server, portal, client, PostgreSQL, email, S3) | @aws-sdk/*, @smithy/fetch-http-handler, better-auth, @better-auth/*, kysely, pg, nodemailer, @vue-email/*, hono-rate-limiter, @openfeature/server-sdk, jose, smol-toml, bowser, ufo, qrcode, @tanstack/vue-table, @noble/hashes (cloud uses only) |
| P2P rooms and voice | yjs, y-protocols, y-indexeddb, lib0, @trystero-p2p/mqtt. **Presence does not need them**: `src/app/presence/*` imports only Vue, VueUse and valibot. yjs Awareness is used only to publish presence into a room (`src/app/collab/local-awareness.ts:2-15`) |
| Web/PWA, WebMCP, embed, extensions, Storybook, Vue SDK, external MCP client | workbox-*, webmcp-types, @modelcontextprotocol/client, vite, @tauri-apps/plugin-updater (UI side), storybook |
| No JS engine in v1 (eval, scripts, plugins) | acorn use in `core/src/tools/analyze/eval/wrap.ts:1` |
| PPTX, draw.io export | pptxgenjs; @xmldom write path `drawio/src/write.ts` (the reader is kept) |
| Shaders "later" | `shaders` 4.0.4 (`packages/vue/src/canvas/surface/shader/stage.ts:2`). Its codegen mention `dom-css/src/export/components/shaders.ts:70` is only an import string in emitted code |
| Transitive only | htmlparser2 (via cheerio ← webdriverio, a test dependency, `bun.lock:2997,5057`), not used by kept code |

## Depth on the risky ones

### §1 culori: exact float output

- Used functions: `parse`, `formatHex/formatHex8/formatRgb/formatCss`, `converter` for rgb, lrgb, p3, oklab, oklch, hsl, hwb, lab and lch, `toGamut('rgb'|'p3','oklch')`, `inGamut`, `clampGamut`, `clampRgb`, `differenceEuclidean('rgb')`, `wcagContrast` (imports at `scene-graph/src/color/{index,profile,management,okhcl,contrast}.ts`).
- `toGamut` is the CSS Color 4 gamut-mapping algorithm: a binary search on chroma in OKLCH, with `delta = differenceEuclidean('oklch')` and `jnd = 0.02`, returning the destination white or black when L reaches the range ends (culori 4.0.2 `src/clamp.js:190-240`, installed).
- `palette 0.7.7` has DisplayP3 and Oklch, but no CSS gamut mapping and no CSS parser. `color 0.3.3` (linebender) parses CSS colors and has DisplayP3, Oklch and `clip`, but no `toGamut` equivalent (docs.rs `all.html` has no gamut-mapping item; not verified beyond the item list). The matrix constants are spelled differently: culori uses `0.412221469470763`, … in `src/oklab/convertLrgbToOklab.js` and the CSS Color 4 values in `src/p3/convertP3ToXyz65.js`. So last-digit agreement needs the **same constants in the same operation order**.
- **Recommendation: port culori's conversion graph for these modes (~600 lines).** Keep `undefined` components (missing / `none`) as `Option<f64>`, because culori treats them specially (`toGamut` fills `l`/`c` with 0).
- Float trap: culori calls `Math.cbrt` and `Math.pow(x, 2.4)`. The recorder runs on JavaScriptCore (Bun, and WebKit in Tauri on macOS). JSC forwards these to the platform libm (hypothesis, not verified in the JSC source). Rust `f64::cbrt`/`powf` also call the platform libm, so record and replay **on the same OS**. Do not use the `libm` crate (0.2.16), whose musl-derived results may differ in the last ulp.

### §2 HTML and XML parsing

- **parse5 → html5ever.** Both implement the WHATWG tree builder, so the same input should give the same tree. Pairdraw uses no `sourceCodeLocation` (searched `dom-css/src`, `mermaid/src`, `core/src`: no hits). Traps:
  - Pairdraw walks parse5's default tree adapter node shapes (`DefaultTreeAdapterTypes`), so the walkers are rewritten against an own `TreeSink` DOM.
  - `serialize` (`dom-css/src/export/bundle.ts:2`) must match parse5's serializer: attribute quoting and void elements. html5ever's serializer is close, but not proven identical (not verified).
  - html5ever 0.40.x is maintained by Servo, while `markup5ever_rcdom` is published as `0.40.1+unofficial`. Write the small DOM ourselves.
- **@xmldom/xmldom → roxmltree.** Pairdraw uses xmldom as a read-only DOM for SVG and draw.io. Traps:
  - xmldom rejects a leading BOM, which Pairdraw strips itself (`svg/document.ts:6-7`).
  - xmldom throws on `error`/`fatalError` but **ignores warnings** (`svg/document.ts:10-12`). roxmltree is strict about well-formedness but has no "warning" tier, so malformed-but-accepted SVGs need recorded cases.
  - roxmltree does not support entity declarations beyond the basics (DTD-heavy SVGs from Illustrator; not verified).
  - draw.io *writing* is dropped, so `quick-xml` is needed only if the owner keeps it.

### §3 SVG import: usvg vs porting Pairdraw's parser

- Today's path: `parseSVGDocument` (xmldom) → `extractSVGContent` (`core/src/icons/svg.ts`, its own presentation-attribute cascade in `icons/svg/presentation.ts`, scopes, text) → `svgToVectorPaths` (`core/src/vector/vectorize/svg/to-vectors.ts`) → svgpath transforms → `parseSVGPath` into a `VectorNetwork` (`scene-graph/src/parse-path.ts:159`) → `createPlacedVector` (`core/src/io/formats/svg/import.ts:1-40`). About 1,350 lines plus the vectorize folder (606 lines).
- usvg 0.51.0 resolves CSS, converts every shape to a path, removes invisible elements, resolves `use`, and flattens groups and transforms into a normalized tree. That changes node count, names, grouping, and which elements become vectors versus text. The recorded scene graph cannot survive it. **Port Pairdraw's walker onto roxmltree.**
- svgpath semantics to port exactly: `unarc()` (arc → cubic, a2c), `unshort()`, `abs()`, `scale/translate/transform`, and `toString()`, which re-serializes JS numbers. Pairdraw round-trips path strings through `toString()` (`transform.ts:54-58`, `to-vectors.ts:253-256`), so number printing must be ECMAScript `Number#toString`. Use `ryu-js 1.0.4`, as `fig-format.md` already chose. kurbo's arc-to-cubic and svgtypes' parser give different segment splits and floats.

### §4 PDF export

- Today: each page is Pairdraw's own SVG (`renderNodesToSVG`/`renderRegionSVG`, `pdf/export.ts:5-10`), parsed into a DOM (happy-dom outside the browser, `pdf/dom.ts:133-165`) and drawn by svg2pdf.js into jsPDF (`export.ts:117`). Fonts are embedded per face, with HarfBuzz static instancing (`text.md` §"Static instancing for PDF").
- Options:

| Option | Version | Same pipeline shape? | Fonts | Notes |
|---|---|---|---|---|
| **krilla + krilla-svg** | 0.8.2 / 0.8.1 (2026-06-04) | Yes: SVG → PDF, like svg2pdf.js | own subsetter; fonts come through usvg's fontdb | Successor of the `svg2pdf` crate (typst). Depends on usvg/resvg 0.47 |
| svg2pdf | 0.13.0 (2025-03-04) | Yes | usvg 0.45 | Stale. Superseded by krilla-svg |
| skia-safe `pdf` | =0.158.0 | No: draws the scene directly | Skia subsets with HarfBuzz | Already in the prebuilt archives (`renderer.md`). Effects that PDF cannot express get rasterized, which jsPDF does not do |
| printpdf / pdf-writer | 0.13.1 / 0.15.0 | No: low level | manual | Would mean re-implementing svg2pdf |

- Recommendation: krilla-svg, because it keeps the "our SVG is the PDF's source" contract. Every SVG export test then also covers PDF. Confidence medium: usvg (inside krilla-svg) and svg2pdf.js support different SVG subsets (filters, masks, text on path). A spike must render a set of exported SVGs both ways.
- Parity check: bytes will never match. Compare page count, sizes and labels, the `PDFFontReport`, and pages rasterized at a fixed DPI (e.g. with `hayro 0.10.0` or pdfium), diffed with the pixelmatch port.

### §5 CSS values (postcss-value-parser, css-tree, cssom, cssesc)

`scene-graph/src/css/*` walks postcss-value-parser's node model (`word`, `string`, `function`, `space`, `div`, with `before`/`after` raw text). The cssparser tokenizer unescapes, splits numbers into dimension tokens, and drops raw whitespace, so a direct switch changes behaviour for odd input. Port postcss-value-parser (MIT, ~400 lines) and keep the node model. Use cssparser 0.38.0 underneath the css-tree and CSSOM ports, where Pairdraw only needs rules, declarations and conditions.

### §6 Tailwind in dom-css

- Import: `compileTailwindCSS` calls Tailwind v4's JS `compile(css).build(classes)` (`dom-css/src/import/tailwind.ts:11-24`, default `@import "tailwindcss";` at line 9). Tailwind's Rust "oxide" engine only scans for candidates; CSS generation is JS (not verified in the 4.3.3 source).
- `encre-css 0.21.1` generates Tailwind-like CSS, but follows its own utility set and theme (v3-era naming, no CSS-first `@theme`). Imported styles would differ.
- Export (twirlwind) is plain data mapping, so it can be ported.
- **Import needs an owner decision:** (1) run Tailwind in an embedded JS engine, (2) port the subset of Tailwind v4 utilities that recorded cases use, with a generated table of default theme values, or (3) drop Tailwind class resolution on import.

### §7 valibot: messages and JSON Schema

- Messages reach users in two ways: Pairdraw's own rewording (`core/src/tools/schema.ts:244-263`, e.g. `Unknown argument "x". Accepted: …`) and the raw `issue.message` / `v.summarize` (`core/src/tools/structure/batch.ts:57`, `core/src/tools/vector/network.ts:64`). Valibot's default messages ("Invalid type: Expected string but received 123") must be reproduced by hand-written checks. garde 0.23.0 and validator 0.21.0 have their own wording. Use serde for shape, and a small `Issue` type with valibot's `kind`/`type`/`expected`/`received`/`path` to build the same strings.
- MCP `tools/list` input schemas come from `@valibot/to-json-schema` (`registration.ts:11`). `schemars 1.2.3` writes a different shape (draft 2020-12, `$defs`, different `anyOf` for options). Recommendation: generate the 157 tool schemas once from TS, commit them as fixtures, and have the Rust tool definitions either embed them or be checked against them in a test.

### §8 es-toolkit

Mostly std and itertools. Traps:
- `camelCase`/`kebabCase`/`pascalCase`/`upperFirst` split words with es-toolkit's own regex. `heck 0.5.0` splits `HTML5Parser`-style names differently (not measured). Port es-toolkit's `words`.
- `isEqual` is deep, treats `NaN` as equal to `NaN`, and compares key sets of plain objects. A derived `PartialEq` on f64 does not treat NaN as equal.
- `sortBy`/`orderBy` are stable. Use `sort_by` (stable), not `sort_unstable_by`.
- `uniq` keeps the first occurrence in order. Use `itertools::unique`, not a `HashSet` round trip.
- `groupBy` keeps insertion order. Use `IndexMap` (via `itertools::into_group_map` + order, or `indexmap`).

### §9 js-base64 vs base64

js-base64 3.9.3 `toUint8Array` maps `-_` to `+/`, then **strips every character outside `[A-Za-z0-9+/]`, including `=`**. It then decodes with `Uint8Array.fromBase64` when present (lenient last chunk), else `atob` (`base64.mjs:188-198`, installed). `isValid` strips whitespace and trailing `=` and accepts either alphabet (`:209-214`). Replicate it in Rust: the same pre-filter, then a `GeneralPurpose` engine with `decode_padding_mode(Indifferent)` and `with_decode_allow_trailing_bits(true)`. A length ≡ 1 mod 4 still fails. Encoding (`fromUint8Array`) is standard with padding, which matches `STANDARD`.

### §10 Parsing JS/TS/JSX (acorn, sucrase, lezer → oxc)

- `oxc_parser 0.162.0` parses TS+JSX. Traps:
  - Spans are **UTF-8 byte offsets**; acorn's are UTF-16 code units (analyze's "string-offsets" risk on `design-jsx/src/render.ts:72-95`).
  - The oxc AST is not ESTree, although `oxc_estree` serializes ESTree-compatible JSON.
  - Parse error messages differ, and they are shown to agents.
- dom-css's JSX import already uses a **hand-written evaluator** over acorn (`dom-css/src/import/jsx/source/evaluate.ts`, 300 lines). It can be ported over the oxc AST without a JS engine.
- Design JSX is **not** like that: see Open question 1.

### §11 esrap → printer

Codegen text is the recorded contract (React/Vue/HTML exporters). esrap's TSX printer decides line breaks (e.g. when JSX attributes wrap), quote style (`quotes:'double'`) and parentheses. `oxc_codegen` has its own formatting (minify or pretty-print), so every exported file would differ. Port esrap's `languages/ts` + `tsx` (~2.9k lines, MIT) over the oxc AST, or over Pairdraw's own small codegen AST, since emit builds nodes itself (`emit/src/estree.ts`, `jsx.ts`). `@sveltejs/acorn-typescript` parses TS snippets into ESTree before printing (`estree.ts:12-31`). Use oxc there.

### §12 pixelmatch

Pairdraw calls it with `threshold` (default 0.1), `diffColor`, and `diffMask: true` (`compare.ts:32-35`). Ports on crates.io are old: `pixelmatch 0.1.0` (2021-01-14) predates pixelmatch 6/7, and `dify 0.8.0` is "inspired by" pixelmatch, not a port (crate descriptions). Port pixelmatch 7.2.0 (ISC, ~250 lines: YIQ delta, anti-alias detection, output modes). The result (changed-pixel count and diff image) can then be byte-identical. The same port also serves the test harness (500 Playwright baselines use pixelmatch-style thresholds).

### Image codecs

- Decoding for rendering goes through CanvasKit `MakeImageFromEncoded` (`renderer.md` table, `io/formats/raster/pixels.ts:34`). Use skia-safe `Image::from_encoded`, which uses the same Skia codecs and so gives the same pixels.
- `image 0.25.10` would bring different JPEG and WebP decoders (zune-jpeg 0.5.15, image-webp 0.2.5), so rounding and upsampling would differ.
- AVIF is accepted for placing (`src/app/editor/place/files.ts:9`), but the check that it decodes uses the browser's `createImageBitmap` (`core/src/editor/clipboard/assets.ts:69-75`). Skia's prebuilt archives have no AVIF decoder (`renderer.md` codec list). If AVIF stays, decode it with `image` + `avif-native` (dav1d) into a raster Skia image. Whether CanvasKit renders AVIF today is not verified.
- Encode PNG with Skia and compare decoded pixels, not bytes. JPEG/WebP are not parity targets (`renderer.md` §Parity).

### fuse.js

`fuzzySearch` uses `threshold: 0.2, ignoreLocation: true` with weighted keys (`packages/vue/src/shared/search/fuzzy.ts:7-11`). It is used by the command palette, pickers and variables search (`packages/vue/src/primitives/CommandPalette/useCommandPalette.ts`, `src/components/ui/select/AppCombobox.vue`). Fuse uses Bitap scoring with field-length norm. `nucleo-matcher 0.3.1`, `frizbee 0.13.0` and `fuzzy-matcher 0.3.7` use fzf / Smith-Waterman scores, so which items match at threshold 0.2 and their order would differ. To keep behaviour, port Fuse's Bitap search and scorer (Apache-2.0, a few hundred lines for the options used). If the owner accepts a ranking change in UI-only search, use `nucleo-matcher`.

### §13 i18n message format

nanostores/i18n messages are `params('… {name}')` and `count({ one, few, many, … })`. Translations live in JSON per locale (`packages/vue/src/i18n/locales/*/index.ts`, `src/app/i18n/notifications/locales/*.json`). The Rust side needs: `{name}` substitution, plural form selection by `Intl.PluralRules` → `icu_plurals 2.4.0`, and nanostores' fallback when a form is missing. The source messages provide only `one` and `many` (`panels.ts:31`), so the fallback matters. Read nanostores/i18n 1.3.3's `count` source before porting (not verified here). Numbers: `Intl.NumberFormat(maximumFractionDigits: 2)` and `notation: 'compact'` (`src/app/i18n/number.ts:10,24`) → `icu_decimal 2.4.0`. Compact notation needs `icu_experimental` (not verified). Fluent (`fluent-bundle 0.16.0`) would need a different message syntax, so do not switch formats.

## Semantic traps for the port (summary)

1. Float printing: every place that turns numbers into strings (svgpath `toString`, codegen, SVG export, CSS values) needs ECMAScript `Number#toString` → `ryu-js` (`core/src/vector/vectorize/svg/transform.ts:54-58`).
2. libm: culori's `cbrt`/`pow` → same-OS record and replay (`scene-graph/src/color/*`).
3. String offsets: oxc byte spans vs acorn/JS UTF-16 indexes (`design-jsx/src/render.ts:72-95`, `dom-css/src/import/jsx/source/ast.ts`).
4. HTML import runs on the browser's cascade in the app and on the headless runtime in the CLI (`dom-css/src/runtime/index.ts:9-11`). Rust can only replicate headless, so record HTML import cases from the CLI path.
5. Ordering: rbush vs rstar query order (`canvas/renderer/chunks/index.ts`); es-toolkit `groupBy`/`uniq` insertion order.
6. Validation messages and tool JSON schemas are part of MCP output (`core/src/tools/schema.ts:244-263`, `packages/mcp/src/tool/registration.ts:11`).
7. Base64 leniency (§9). YAML 1.1 vs 1.2 (`mermaid/src/source.ts:2`).
8. Encoders: PNG/JPEG/WebP/GIF/PDF bytes all change. Compare decoded or rendered output only.

## Dependencies with no good Rust equivalent, and what each unit must do

| Dependency | Unit action |
|---|---|
| Design JSX evaluation (`new Function` over sucrase output) | **Ask the owner** (Q1). There is no crate path without a JS engine |
| tailwindcss 4 `compile` | **Ask the owner** (Q2) |
| elkjs | Per `layout.md`; conflicts with "no JS engine" (Q1) |
| Browser CSS cascade for HTML import | **Ask the owner** (Q3); port the headless runtime with recorded cases |
| fontoxpath (XPath 3.1) | Ask the owner whether `query_nodes` keeps XPath (Q4). If yes, `xee-xpath` + recorded cases |
| mediabunny / WebCodecs video | Ask the owner whether video export is kept (Q5) |
| culori subset, svgpath, pixelmatch, fuse.js, postcss-value-parser, cssesc, entities escapes, jsep, jsondiffpatch, jsdiff patch, @iconify/utils, twirlwind, agentfmt, package-manager-detector, esrap printer, valibot messages and JSON Schema, nanostores i18n formatter, opencc table | **Port the algorithm, with recorded cases** (rust-anything record → diff → gate) |
| @acemir/cssom, css-tree | Port the parts Pairdraw uses, on cssparser, with recorded cases |
| `shaders` (WebGL shader components) | Deferred with user shaders ("later"); would be rewritten in SkSL |

## Open questions for the owner

1. **Design JSX `render` needs a JavaScript engine.** The skill tells agents to write `.map`, `Array.from` and `const` statements (`skills/pairdraw/references/design-authoring.md:46`), and `render.ts:235` runs them with `new Function`. Options: (a) allow one embedded engine only for design JSX, plus Tailwind and ELK (`rquickjs 0.15.0` QuickJS bindings, or pure-Rust `boa_engine 0.22.0`); (b) a restricted interpreter over oxc (literals, `map`, `Array.from`, ternaries, `const`), which breaks some JSX agents write today. Recommendation: (a), scoped and sandboxed. This is the biggest decision in this file.
2. Tailwind classes on HTML/JSX import: engine, port a subset, or drop?
3. HTML import in the app: should Rust replicate today's headless (CLI) results, or use the kept built-in webview to compute styles, as the browser runtime does today?
4. Keep XPath in `query_nodes`, or replace it with `find_nodes`-style filters (issue #16 consolidation)?
5. Video/GIF export: kept or dropped? It is not in either list.
6. PDF: accept krilla-svg (same SVG pipeline), or switch to Skia's PDF backend (fewer moving parts, but different behaviour for effects)? This also decides whether the HarfBuzz instancer FFI from `text.md` is needed.
7. Fuzzy search: keep Fuse's exact ranking (port), or accept a nucleo ranking in UI search?

## Sources

- Pairdraw at `003ed1ce49` in the worktree: manifests `package.json`, `packages/*/package.json`, `desktop/Cargo.toml:28-87`, `bun.lock` (versions); call sites cited inline.
- Installed npm sources (main checkout `node_modules/.bun/…`): culori 4.0.2 `src/clamp.js`, `src/oklab/convertLrgbToOklab.js`, `src/p3/convertP3ToXyz65.js`; js-base64 3.9.3 `base64.mjs`; esrap 2.3.13 `src/languages/{ts,tsx}`; package.json descriptions of twirlwind 0.4.1, agentfmt 0.1.3, fontoxpath 3.34.0, jsep 1.4.0, pixelmatch 7.2.0, svgpath 2.6.0, opencc-js 1.4.2, unifont 1.0.3.
- crates.io API (`/api/v1/crates/<name>`, read 2026-12-09) for every crate version above, plus dependency lists: `svg2pdf 0.13.0` (usvg ^0.45, pdf-writer ^0.12), `krilla-svg 0.8.1` (krilla ^0.8.2, usvg/resvg ^0.47), and the feature list of `rmcp 3.12.1`.
- docs.rs: `color 0.3.3` `all.html` and `AlphaColor`; `palette 0.7.7` `all.html`.
- Crate descriptions on crates.io: pixelmatch (dfrankland/pixelmatch-rs), dify (jihchi/dify), encre-css, xee-xpath, ferrous-opencc, color (linebender/color).
- Sibling verdicts: `rust/research/renderer.md`, `text.md`, `layout.md`, `fig-format.md`, `persistence.md`, `ui-framework.md`.
- rust-anything analyze: `scratchpad/analyze-summary.txt` (partial/none rows, blocked units `core/src/io/formats/pdf/`, `design-jsx/src/render.ts`).

DONE
