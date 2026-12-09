# Research: the shape of the Rust app

Date: 2026-12-09. Worktree `rust/rewrite` at `003ed1ce49`. Paths are repository-relative.

## Question

Which shape should the Rust app take?

- **A, Tauri hybrid first.** Keep Tauri and the Vue UI. Move the core to Rust either in the Tauri Rust process behind IPC (**A1**) or as wasm in the webview through rust-anything's wasm bridge (**A2**). Draw the canvas natively (skia-safe on Metal) in a surface composited with the webview, or keep CanvasKit (A2). Port the UI later.
- **B, native Rust UI.** Headless crates first (same waves), then a native Rust app with no webview, built screen by screen. The TS app stays the product until parity, then cutover.
- **Or a staged variant.**

## Verdict

**Staged B ("headless first, native UI second, no hybrid core").** Confidence: **medium-high** on dropping A1 and the native-canvas-in-Tauri idea; **medium** on the exact staging.

1. Port the headless waves (formats, scene graph, core, layout, text, renderer as an offscreen raster) as Rust crates, proven unit by unit with `napi` bridges against the TS tests and recordings.
2. Ship the first Rust benefit as a **native Rust CLI** (file mode: inspect, convert, export, `tool call`, lint), held to the recorded TS CLI. It needs no UI and no Tauri.
3. Optionally, and only where `rust-anything bench` shows a gain, ship **leaf units as wasm inside the current app** (byte-in/data-out codecs: Kiwi, `.fig` archive decode, `.pen` parse). This is A2 restricted to leaves, with near-zero glue. Do **not** move the scene graph or editor into wasm or IPC while the Vue UI stays.
4. Build the native Rust app screen by screen on the Rust core; the TS app stays the product; cutover at parity (render PNGs + flow list), with the IndexedDB recovery/draft migration.

Why not A: the Vue UI reads the core's live JS object graph synchronously everywhere (§3), so moving the core out of the JS heap needs a large facade-plus-mirror layer that is thrown away at the UI port; A1 makes it asynchronous on top. A native canvas beside the webview needs Tauri's `unstable` multiwebview, has no click-through for transparent webviews (open issue), has open macOS input bugs under `unstable`, and does not work on Wayland (§1). In A2 the canvas must stay CanvasKit anyway because skia-safe cannot target `wasm32-unknown-unknown` (§4), so A2 delivers no renderer progress either.

## Evidence

### 1. Tauri v2 and native surfaces beside the webview

- `Window::add_child` ("Adds a new webview as a child of this window") **requires the `unstable` Cargo feature** and is desktop-only (docs.rs tauri 2.12.1, `tauri::window::Window`). `Window` implements `HasWindowHandle` (same page), so a wgpu/Metal surface can be created on the window.
- The Tauri maintainer's official answer to "Render WebView on top of native GPU content" is: enable `unstable`, render on the window, place child webviews on top; "limitation on X11 (see #9220)" (tauri-apps/tauri#8246, closed 2024-03-28; example repo FabianLars/tauri-v2-wgpu). #9220: webview and wgpu "fight for the surface resulting in flickering" on Linux; maintainers: "not in our hands to fix".
- Z-order: macOS puts the webview on top of the native surface ("The macOS behavior is the correct one"), iOS does not (tauri-apps/tauri#10155, open).
- wry 0.57.0 (the version in `desktop/Cargo.lock`) `WebViewBuilder::build_as_child`: macOS creates an `NSView` subview of the content view; Linux "only X11 is supported", not Wayland. The official wry `examples/wgpu.rs` draws wgpu with a transparent clear and a transparent child webview over part of it, and **panics on Wayland** ("This example doesn't support wayland!").
- **No click-through:** "I can't click through the overlay webview to the underlay webview … `set_ignore_cursor_events` [exists] for `Window`" but not for `Webview` (tauri-apps/tauri#10564, open). So a full-window transparent Vue UI over a native canvas would swallow every pointer event; the canvas would need either every pointer event forwarded over IPC, or webviews tiled around the canvas (no floating chrome over it).
- Pairdraw does have floating chrome over the canvas: the editor measures "where floating chrome covers the canvas" (`src/app/editor/session/create.ts:47-48`), plus popovers, context menus and text editing overlays in `packages/vue/src/canvas/**` (7.7k lines).
- **Input bugs under `unstable` on macOS:** double character input in child webviews (tauri-apps/tauri#8705, open; "still happens in latest tauri (but not in wry)"); arrow keys insert control characters under `unstable` (tauri-apps/tauri#10194, open; a later comment reports it in regular Tauri 2 as well and says the characters "persist to disk and silently corrupt saved user data"). A design editor is text-heavy (layer names, properties, canvas text through a hidden textarea, `packages/vue/src/canvas/text-edit/textarea.ts:17-24`).
- Tauri off-screen rendering is "not supported and probably won't ever be" for system webviews (tauri-apps/tauri#13740, maintainer, closed 2025-07-02). A first-class wgpu element "is not planned yet … once the `unstable` feature gets stabilized" (tauri-apps/tauri#15213, open, 2026-04).
- Transparency: `app.macOSPrivateApi` is "No-op in Tauri 2.12.1+ because the APIs are always enabled now" (v2.tauri.app/reference/config). A bundled-build transparency regression on macOS is reported in tauri-apps/tauri#13415 (not verified whether fixed).
- Pairdraw today: Tauri 2.12.1, wry 0.57.0 (`desktop/Cargo.lock`), no `unstable` feature (`desktop/Cargo.toml:29`), windows built with `WebviewWindowBuilder` (`desktop/src/system/window.rs:50`, `desktop/src/system/browser.rs:16`).

**Reading:** native canvas + webview UI works on macOS as a demo but rests on an unstable API, has no pointer pass-through, carries open macOS IME/keyboard bugs, and excludes Wayland. Not a base for a product phase that the owner will throw away later.

### 2. Tauri v2 IPC limits

- Commands use "a JSON-RPC like protocol under the hood"; "all arguments and return data must be serializable to JSON"; events "still utilize Commands" (v2.tauri.app/concept/inter-process-communication). IPC is "Asynchronous Message Passing" (same page).
- Return values are "serialized to JSON … This can slow down your application if you try to return a large data such as a file"; `tauri::ipc::Response` returns array buffers "in an optimized way"; commands can read `tauri::ipc::Request` with `InvokeBody::Raw` from an `ArrayBuffer`/`Uint8Array`; channels are "the recommended mechanism for streaming" and for "ordered, high-throughput data delivery" (v2.tauri.app/develop/calling-rust).
- Pushing array buffers through events is still a feature request (tauri-apps/tauri#13405, open).
- **No official latency or throughput numbers** were found in the docs or issues. Not verified.

**Reading:** IPC is fine for coarse commands (open, save, export, run a tool). It is asynchronous only, so it cannot serve the synchronous reads Vue does today (§3); per-pointer-move round trips (UI → Rust core → new graph state → redraw) at 60–120 Hz are unmeasured and would need a bench before anyone relies on them.

### 3. Coupling of the current UI to the core (measured in the worktree)

| Measure | `src/` | `packages/vue` |
|---|---|---|
| Non-test `.ts`/`.vue` files | 2,096 (665 `.vue`) | 783 (56 `.vue`) |
| Files importing `@pairdraw/core` (any subpath) | 374 (78 `.vue`) | 199 (9 `.vue`) |
| Files importing `@pairdraw/scene-graph` | 312 (117 `.vue`) | 235 (13 `.vue`) |
| Files importing either | 576 (174 `.vue`) | 312 (20 `.vue`) |

- 888 files in total import core or scene-graph; at least 534 of them have a value (non-`import type`) import (single-line grep; multi-line imports are missed, so this is a lower bound). `src/` imports `@pairdraw/vue` in 658 files.
- Direct graph reads `.graph.getNode|getChildren|nodes|getPages`: 705 uses in 151 files. Distinct `editor.<member>` names used by the UI: 393; distinct `store.<member>` names in `src/`: 255; total `editor.`/`store.` member uses: 4,398.
- **How state is shared:** the app creates the editor state as a Vue `shallowReactive` object (`src/app/editor/session/create.ts:45`) and passes it into Core's `createEditor` (`create.ts:50`; `packages/core/src/editor/create.ts:95`, `:148`). Core mutates that object directly, for example `state.selectedIds = ids` (`packages/core/src/editor/create.ts:183`), so Vue re-renders from Core's writes with no messages.
- The document is a plain JS object graph: `SceneGraph.nodes = new Map<string, SceneNode>()` (`packages/scene-graph/src/graph.ts:68`). Vue computed values subscribe through version counters and then read the graph synchronously, e.g. `layerTree` touches `state.sceneVersion` and calls `editor.getLayerTree()` (`src/app/editor/session/modules.ts:50-51`); `sceneVersion`/`canvasVersion` are bumped on every change (`packages/core/src/editor/types.ts:127`, `:132`).
- Rendering and input: the canvas is CanvasKit on a WebGL surface (`packages/vue/src/canvas/surface/gl-surface.ts:58`, `:250`); pointer, transform, pen, text-edit and overlays live in `packages/vue/src/canvas/**` (7.7k lines) calling Core synchronously.

**Glue a hybrid needs (estimate, not measured):**

- A facade exporting ~650 API members (393 editor + 255 store, overlapping) with Rust exports, serde types and TS wrappers: ~15–30 lines each → **~10k–20k lines**.
- A JS-side mirror of the scene graph and editor state, kept in sync from Rust change events, because 151 files read the graph synchronously and Vue reactivity needs JS objects: **~3k–6k lines**, plus double memory for large files (the `.fig` fixtures reach 86 MB compressed).
- Call-site rewiring in up to 888 files (mostly mechanical, but each touched).
- A1 adds async conversion of every read path; a native canvas adds pointer/keyboard forwarding and overlay coordination.
- **All of it is thrown away** when the UI is ported natively, because the native UI calls the Rust core directly. Rough total thrown away: **15k–30k lines** for A2 with CanvasKit, more for A1 or a native canvas.

### 4. Wasm inside WKWebView / WebView2 / WebKitGTK

- **skia-safe cannot target `wasm32-unknown-unknown`:** "`wasm32-unknown-unknown` is unsupported because it is fundamentally incompatible with linking C code"; the only wasm target is `wasm32-unknown-emscripten` with emscripten ≥ 5.0 (github.com/rust-skia/rust-skia README). So in A2 the canvas stays CanvasKit until the UI port, and the Rust renderer gets no in-app proof path. Mixing an emscripten Skia module with wasm-bindgen units in one page: not verified.
- **Memory:** wasm32 caps linear memory at 4 GB (v8.dev/blog/4gb-wasm-memory, Chrome). WebKit has reports of far less being reliably available and of the page being killed instead of `memory.grow()` failing (bugs.webkit.org 269777, 269937, 221530; current status not verified, and these are mostly Safari/iOS reports, not macOS WKWebView measurements).
- **Threads:** SharedArrayBuffer needs COOP/COEP. Tauri v2 can serve them: `app.security.headers` documents `Cross-Origin-Opener-Policy` and `Cross-Origin-Embedder-Policy` "to allow for the use of" SharedArrayBuffer (v2.tauri.app/reference/config). Pairdraw sets neither today (`desktop/tauri.conf.json:26-27` has only `"csp": null`). COEP would also constrain cross-origin images/fonts and iframes the app loads (not verified per resource).
- **Crossing cost:** wasm-bindgen's guide says serde-wasm-bindgen "requires a lot of calls back and forth … which can sometimes be slow" and JSON "can be anywhere from 2x to 0.2x the speed" depending on values (rustwasm.github.io/docs/wasm-bindgen, arbitrary data with serde). Returning a whole decoded document into a JS `SceneGraph` is a copy; whether a wasm leaf beats the JS original end-to-end must be benched per unit.
- WebView2 and WebKitGTK memory/thread specifics: not verified.

### 5. What the webview gives for free that a native app must replace

| Capability | Where today | A (hybrid) | B (native) |
|---|---|---|---|
| Emoji drawn by the browser 2D canvas | `packages/core/src/text/emoji.ts:18-21` (`OffscreenCanvas` check) | Kept | Needs native colour-emoji drawing; native Skia with the system font manager should draw Apple Color Emoji (not verified for skia-safe) |
| Video export via WebCodecs | `packages/core/src/io/formats/video/webcodecs.ts`; host encoder fallback "such as the CLI's ffmpeg" (`plan.ts:89`, `formats.ts:14`) | Kept | Must use the ffmpeg/host path or a native encoder (VideoToolbox); WebCodecs output parity lost |
| HTML/CSS import through the browser CSS runtime | `packages/dom-css/src/runtime/index.ts:9-10` picks the browser runtime when `document` exists, sandboxed in an iframe (`browser/runtime.ts:250-254`); a headless runtime (parse5 + cssom) exists (`runtime/headless/runtime.ts`) | Kept | Only the headless runtime: lower fidelity than real browser layout for imported pages |
| Code panel, script layers, plugin sandboxes (iframes/workers) | `src/app/runtime/sandbox-iframe.ts:10`, `src/app/code/sandbox/evaluate.ts`; analyze marks the sandbox workers `blocked` (dynamic code) | Kept | Needs an embedded JS engine or dropping the feature (feature-audit candidate) |
| IME for canvas text | hidden textarea (`packages/vue/src/canvas/text-edit/textarea.ts:17-24`) | Kept, but `unstable` child webviews have open macOS input bugs (#8705, #10194) | UI framework must provide IME (see `ui-framework.md`) |
| Accessibility | `aria-` in 354 `.vue` files | Kept | Needs AccessKit or equivalent |
| Spellcheck | browser default in text fields (disabled in a few: `src/components/ui/select/AppCombobox.vue:148`) | Kept | Needs platform spellchecker (minor) |
| Built-in browser + `browser_*` tools | `desktop/src/system/browser.rs` | Kept | Still needs a webview; a standalone wry window can host it (wry is usable without Tauri) |
| Recovery/drafts in IndexedDB | `pairdraw-recovery`, `pairdraw-cloud-local` (plan, Key facts) | Kept | One-time migration at cutover |

These costs are the real price of B. They are paid once, at the UI port, and several overlap feature-audit candidates (sandboxes, built-in browser, WebCodecs video).

### 6. Delivery: first Rust benefit and throwaway

- **A1:** the first in-app benefit arrives only after scene graph + editor (the tangled `@pairdraw/core` group, 110k lines with 88k `caution` in `analyze`) are ported and the facade, mirror and async rewiring are built. Latest first benefit, most throwaway.
- **A2 (core in wasm):** calls are synchronous, so better than A1, but the same facade and mirror are needed, memory is duplicated inside a 4 GB wasm32 heap with WebKit memory caveats, and the canvas stays CanvasKit. The benefit is limited to non-render core speed, and only after the core is ported.
- **A2 restricted to leaf units:** cheap (byte-in/data-out, a TS shim per unit), shippable within wave 1–2, near-zero throwaway (the shim is a few dozen lines per unit). Benefit only where benches show a gain.
- **Native canvas in Tauri:** blocked by §1 (unstable API, no click-through, Wayland, macOS input bugs).
- **B:** the first shippable Rust benefit is the native CLI after the headless waves (independent of UI); MCP tools can run headless in Rust at the same time (today they execute in the webview, plan Key facts). The app benefit comes at cutover. Throwaway: none beyond the `napi` recording bridges, which are test scaffolding, not product glue.

## Comparison

| | A1 core behind IPC | A2 core in wasm | Native canvas in Tauri | B native UI | **Staged B (recommended)** |
|---|---|---|---|---|---|
| First shippable Rust benefit | After full core port + async glue | After full core port + mirror | After renderer + input forwarding | Rust CLI after headless waves; app at cutover | Rust CLI after headless waves; optional wasm leaves in the current app from wave 1–2 |
| Throwaway glue (estimate) | 20k–35k lines (facade, mirror, async rewiring) | 15k–30k lines (facade, mirror) | +input/overlay forwarding on top of A1/A2 | ~0 product glue | ~0 + small per-leaf shims (dozens of lines each) |
| Risk | High: async breaks sync reads in 151+ files | High: memory duplication, WebKit wasm memory, no renderer progress | High: `unstable` API, #10564, #8705, #10194, Wayland | Medium-high: long native UI phase, webview features to replace (§5) | Medium: same as B, earlier value from CLI |
| Parity proof | Headless: rust-anything; app: none until UI port | Headless + in-app `shadow` possible; render stays TS | Render PNGs only | Headless: rust-anything; app: render PNGs + flow list | Same as B, plus in-app shadow for leaves |
| Effort | Core port + glue + later full UI port | Core port + glue + later full UI port | All of A + canvas integration + later UI port | Core port + full UI port | Core port + full UI port (+ small leaf shims) |

## Semantic traps for the port

- **Shared mutable reactive state:** Core writes into a Vue-owned `shallowReactive` object (`packages/core/src/editor/create.ts:148`, `:183`). A Rust core needs an explicit change-notification model (events or versions) that reproduces what Vue currently gets implicitly; the version counters (`sceneVersion`, `canvasVersion`, `renderVersion`, `packages/core/src/editor/types.ts:127-132`, `:252-253`) are the closest existing contract.
- **`sceneVersion` vs `canvasVersion` split:** changes that do not draw bump only `sceneVersion` "so the canvas keeps its recorded pictures" (`types.ts:129-131`). A port that bumps both loses picture caching; one that bumps neither leaves stale views.
- **Map insertion order:** `SceneGraph` uses JS `Map`s (`graph.ts:68-72`); iteration order is insertion order and leaks into output (layer order, export order, tool answers). Use `IndexMap`, not `HashMap`.
- **Synchronous reads after writes:** UI code reads the graph immediately after calling an editor action. Any async boundary (A1) changes observable ordering.
- **Emoji and font fallback:** today emoji come from the browser canvas when `OffscreenCanvas` exists, otherwise another path (`emoji.ts:19-21`); headless CLI output and app output already differ here. Record which path each recording used.
- **Video:** WebCodecs first, host ffmpeg second (`formats.ts:14`); byte output differs by encoder. Parity for video can only be "decodes to frames within tolerance", not bytes.
- **HTML import fidelity:** browser runtime in the app, headless runtime elsewhere (`runtime/index.ts:9-10`); recordings made in Bun use the headless one. A native app inherits headless fidelity.
- **Serialized Skia pictures on text nodes** (plan, Key facts): a non-Skia renderer cannot read them; CanvasKit 0.41.1 and skia-safe's Skia milestone must be checked for picture-format compatibility (not verified here; see `renderer.md`).
- **String offsets:** analyze flags UTF-16 offset risk in text-heavy units (`design-jsx/src/render.ts`, PDF DOM); a Rust core indexes UTF-8. Any API that crosses into the still-JS UI (A2) must convert offsets at the boundary.

## Open questions for the owner

1. Accept staged B: TS app stays the product until the native Rust app reaches parity, with the Rust CLI as the first shipped Rust piece?
2. Allow wasm leaf units inside the current app when a bench proves a gain (and the bridge kind `wasm` for those units, `napi` for the rest)?
3. Linux: is Wayland support required? (It rules out the native-canvas-in-Tauri path regardless.)
4. Which webview-only features from §5 are kept in the native app (code/script/plugin sandboxes need a JS engine; built-in browser needs a wry window; HTML import drops to headless fidelity; video export drops WebCodecs)? Overlaps the feature audit.
5. Is a long period where Rust gives no in-app benefit acceptable, or must the desktop app show a Rust gain before cutover (which would push toward the leaf-wasm step)?

## Sources

Official docs and repos (fetched 2026-12-09):
- Tauri `Window::add_child`, `HasWindowHandle`: https://docs.rs/tauri/2.12.1/tauri/window/struct.Window.html
- Tauri IPC concept: https://v2.tauri.app/concept/inter-process-communication/
- Tauri calling Rust (channels, raw bodies, `ipc::Response`): https://v2.tauri.app/develop/calling-rust/
- Tauri config (`macOSPrivateApi`, `security.headers` COOP/COEP): https://v2.tauri.app/reference/config/
- wry 0.57.0 `WebViewBuilder::build_as_child`, `with_transparent`: https://docs.rs/wry/0.57.0/wry/struct.WebViewBuilder.html
- wry 0.57.0 wgpu example: https://docs.rs/crate/wry/0.57.0/source/examples/wgpu.rs
- rust-skia README (wasm targets, Metal examples): https://github.com/rust-skia/rust-skia
- wasm-bindgen guide, serde data: https://rustwasm.github.io/docs/wasm-bindgen/reference/arbitrary-data-with-serde.html
- V8, 4 GB wasm memory: https://v8.dev/blog/4gb-wasm-memory

Issues (state as read 2026-12-09):
- tauri#8246 native GPU under webview (closed 2024-03-28): https://github.com/tauri-apps/tauri/issues/8246
- tauri#9220 wgpu + webview flicker on Linux (closed): https://github.com/tauri-apps/tauri/issues/9220
- tauri#10155 render order macOS vs iOS (open): https://github.com/tauri-apps/tauri/issues/10155
- tauri#10564 click-through for `Webview` (open): https://github.com/tauri-apps/tauri/issues/10564
- tauri#8705 double char input in multiwebview on macOS (open): https://github.com/tauri-apps/tauri/issues/8705
- tauri#10194 arrow keys insert characters under `unstable` (open): https://github.com/tauri-apps/tauri/issues/10194
- tauri#13740 custom renderer / OSR (closed 2025-07-02): https://github.com/tauri-apps/tauri/issues/13740
- tauri#15213 Tauri + wgpu (open, 2026-04): https://github.com/tauri-apps/tauri/issues/15213
- tauri#13405 array buffers through events (open): https://github.com/tauri-apps/tauri/issues/13405
- tauri#13415 transparency lost after bundling on macOS: https://github.com/tauri-apps/tauri/issues/13415
- WebKit wasm memory: https://bugs.webkit.org/show_bug.cgi?id=269777, https://bugs.webkit.org/show_bug.cgi?id=269937, https://bugs.webkit.org/show_bug.cgi?id=221530

Pairdraw code (worktree at `003ed1ce49`):
- `src/app/editor/session/create.ts:45`, `:47-48`, `:50`
- `src/app/editor/session/modules.ts:50-51`
- `packages/core/src/editor/create.ts:95`, `:148`, `:183`
- `packages/core/src/editor/types.ts:127-132`, `:252-253`
- `packages/scene-graph/src/graph.ts:68-72`
- `packages/vue/src/canvas/surface/gl-surface.ts:58`, `:250`
- `packages/vue/src/canvas/text-edit/textarea.ts:17-24`
- `packages/core/src/text/emoji.ts:18-21`
- `packages/core/src/io/formats/video/formats.ts:14`, `plan.ts:89`, `webcodecs.ts`
- `packages/dom-css/src/runtime/index.ts:9-10`, `browser/runtime.ts:250-254`, `headless/runtime.ts`
- `src/app/runtime/sandbox-iframe.ts:10`
- `desktop/Cargo.toml:29`, `desktop/Cargo.lock` (tauri 2.12.1, wry 0.57.0), `desktop/tauri.conf.json:26-27`, `desktop/src/system/window.rs:50`, `desktop/src/system/browser.rs:16`
- Import counts: grep over non-test `.ts`/`.vue` in `src/` and `packages/vue` (method in §3).
- Unit statuses and line totals: `rust-anything analyze` summary (scratchpad `analyze-summary.txt`).

DONE
