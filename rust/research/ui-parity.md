# Research: proving UI and render parity between the TS app and the native Rust app

Date: 2026-12-09. Worktree `rust/rewrite` at TS reference `003ed1ce49`. Paths are repository-relative unless they are URLs.

## Question

`rust-anything` proves headless behaviour unit by unit (record, port, diff, gate). It does not prove that the native Rust app *behaves* (same document after the same user actions) or *renders* (same pixels for the same document) like the TS app. How do we prove both, on macOS, Windows and Linux, in CI, given the owner's decisions: native Rust UI (GPUI or Slint, `rust/research/ui-framework.md`, `rust/research/shape.md`), skia-safe renderer (`rust/research/renderer.md`, `rust/research/text.md`), all three OSes tested from the start, checkpoints only at big milestones?

## Verdict

Split parity into two harnesses with one shared fixture and reference store under `rust/parity/`.

1. **Render parity (the bigger, more mechanical half).** Reference PNGs come from the TS CLI headless export (`pairdraw export <file> -f png -s 1|2`) with offline fonts. I ran it twice on 5 small fixtures at scale 1 and once more at scale 2: **all outputs were byte-identical between runs** (SHA-256 below). The Rust side renders the same document through skia-safe's **CPU raster surface** and compares with pixelmatch semantics: a per-pixel `threshold` plus a per-fixture-class maximum share of differing pixels. Compare text on Linux first, because only there does stock rust-skia use FreeType like CanvasKit (`renderer.md`), until the `freetype-alongside-native` build from `text.md` is in.
2. **Interaction parity.** A declarative **flow file** (YAML, one file per flow) with semantic steps (`command`, `tool`, `key`, `pointer` in scene coordinates, `type`, `menu`, `save`/`reopen`/`export`) and checkpoints (`doc`, `canvas`, `file`). Two drivers run it:
   - **TS:** a Playwright interpreter in the existing app harness (`tests/e2e/fixtures.ts`, `?test&no-chrome&no-rulers`), which records `doc.json` (canonical scene dump), `canvas.png` (canvas-only CPU export of the viewport) and output files once, as references.
   - **Rust:** an in-process interpreter on the UI framework's own test harness. For GPUI that is `#[gpui::test]` + `VisualTestContext` (deterministic scheduler, `simulate_keystrokes`, `simulate_mouse_*`, `dispatch_action`, `capture_screenshot`) for CI, plus GPUI Kit's `driver` (`GPUI_KIT_DRIVER=stdin`) for a real-window smoke pass. For Slint it is `i-slint-backend-testing` `=1.19.1` (`ElementHandle::find_by_accessible_label`, mock time).
   - Compare **documents**, not UI pixels. The UI chrome is a different toolkit, so its pixels are never compared against the Vue app. Canvas pixels come from our own renderer and are compared with the render-parity metric.
3. **No OS-level input (enigo, AccessKit clients) for the parity suite.** It needs a focused real window, macOS Accessibility permission and a display on Linux, and it is not deterministic. Keep it only for a small native acceptance set, the analogue of today's 15 `tests/e2e/native/**` WebdriverIO specs.
4. **CI:** `macos-15` (arm64, M1, 3 CPU), `windows-2025` (x64) and `ubuntu-24.04` (x64) standard runners. All parity pixels come from the skia CPU raster, so no GPU is needed. In-process UI tests need no display on any OS (GPUI `TestPlatform`). Only the real-window smoke needs a display, which means Xvfb on Linux.

**Pins (proposed):** skia-safe as `renderer.md`/`text.md` decide; `gpui-pre =0.3.16` + `gpui-component` 0.13.0 (feature `test-support`, plus `driver` in debug builds) if GPUI; `i-slint-backend-testing =1.19.1` if Slint; `pixelmatch` 0.1.x Rust port or a 40-line YIQ port of the JS algorithm (see traps); `serde_yaml_ng` for flows; `image` for PNG I/O; `insta` is not needed.

**Estimated share of the 415 app e2e specs that become parity cases mechanically: about 20% render-only plus 38% as flows, so roughly 55-60%. A further ~14% become native UI tests rewritten by hand, and ~29% do not transfer (AI chat, browser- or WebKit-specific, gated features).** This is an estimate from a 42-spec sample (table below).

**Confidence:** high that the TS headless export is a deterministic reference on one machine (measured); high on the GPUI test API surface (read from source); medium on the flow design (not built); medium on the thresholds (no Rust renderer yet to calibrate against); low on whether GPUI's headless screenshot works on Linux (no `render_to_image` in `gpui_linux`/wgpu found, not verified).

## Evidence

### 1. How the TS app is tested today

- **Suite size.** 451 `*.spec.ts` under `tests/e2e`: 415 app specs, 21 Storybook, 15 native (counted with `find`). Areas: canvas 104, chat 44, properties 38, app 27, settings 23, editor 13, and smaller groups.
- **Config** (`playwright.config.ts`): `toHaveScreenshot`/`toMatchSnapshot` use `maxDiffPixelRatio: 0.01, threshold: 0.3` (`:30-38`); viewport 1280×800, `deviceScaleFactor: 2`, dark colour scheme (`:70-72`); Chromium runs WebGL on SwiftShader through `--enable-unsafe-swiftshader` (`:75-84`); `workers: 1` (`:92`); a WebKit project runs a subset (`:103-118`).
- **Baselines:** 514 PNGs in `*-snapshots` folders, **262 `-darwin.png` and 252 `-linux.png`**. Baselines are per OS, so they are not cross-platform today. There are no Windows baselines. CI runs the app suite only on `ubuntu-latest` in 4 shards (`.github/workflows/app-e2e.yml:46-71`) and has a job that rewrites the Linux baselines (`app-e2e.yml:28-37`).
- **Snapshot kinds:** 111 app specs take snapshots; 87 of them use `CanvasHelper.screenshotCanvasRegion` (`tests/helpers/canvas.ts:158-172`), a page screenshot clipped to the canvas box. The rest are panel, settings or brand UI snapshots.
- **How a visual spec builds its scene:** through a driver that imports a TS scene builder over `SceneGraph` inside the page, e.g. `shadowSilhouetteDriver` → `tests/helpers/canvas/effects/scene.ts` (`tests/helpers/canvas/effects/driver.ts:22-35`), then snapshots the canvas (`tests/e2e/canvas/shadow-silhouette-visual.spec.ts:8-13`). **These builders are plain functions over the scene graph, so they can run headless, save the result as `.pen`/`.fig`, and feed render parity directly.**
- **Automation surface:** specs reach the editor through `window.pairdraw.getStore()` (`tests/helpers/canvas.ts:84,111,125`), typed as `PairdrawWindowAPI` (`src/global.d.ts:32`); 266 of 415 specs touch it. Test mode comes from URL flags: `test`, `no-chrome`, `no-rulers`, `renderer=` (`src/app/runtime/config.ts:59-80`). `testing.md` calls global digging migration debt and wants named drivers and probes (`packages/docs/development/testing.md:42-74`).
- **Signals over all 415 app specs** (grep counts): store access 266, role/label/text locators 231, `keyboard.press` 190, snapshots 111, raw mouse 92, file I/O or downloads 42, network `route()` 29, clipboard 17, app menu (`openAppMenu`, `tests/helpers/menu.ts:9-16`) only 15.
- **Menus and shortcuts:** `src/app/shell/menu/schema.ts` (675 lines) declares 139 menu entries (`id:`), 58 bound to an `EditorCommandId` (`command:`) and 48 with a `shortcut`. Each entry has `shortcut`/`shortcutMac`, `accelerator`/`acceleratorMac` and a `target` of `all|browser|native` (`schema.ts:44-60`). `src/app/shell/keyboard/registry.ts` (589 lines) builds the tinykeys map from command metadata, align, opacity, zoom and sibling bindings (`registry.ts:67-292`), and has focus rules for when a field keeps a key (`registry.ts:236-280`). `packages/docs/reference/keyboard-shortcuts.md` documents them. **The menu schema plus the command IDs is the natural, data-driven list of "every menu item and shortcut" flows.**
- **Pixel compare helper:** `comparePNGs` wraps pixelmatch with default `threshold 0.1`, `diffMask: true`, and returns `null` when the sizes differ (`packages/core/src/io/formats/raster/compare.ts:21-44`). pixelmatch's default `includeAA: false` means anti-aliased pixels are detected and not counted.

### 2. The TS headless export as the render reference (measured)

The export path loads the document, prepares the graph, applies the font policy (default `warn`; `strict` exits non-zero on substitution) and renders headless with CanvasKit in Bun (`packages/cli/src/commands/export/index.ts:218-296`, `font-policy.ts:12-31`). Scale is checked to 0.01-16 (`index.ts:212`).

What I ran (copies in a scratch folder, MCP discovery and socket redirected there, one export at a time):

```
bun --preload ./tests/helpers/fonts/offline.ts packages/cli/src/index.ts export <copy> -f png -s <1|2> -o <scratch>/<name>.png
```

| Fixture | Scale | Size | Run A = Run B (SHA-256 prefix) |
|---|---|---|---|
| `tests/fixtures/slots.fig` | 1 | 341×130 | yes, `5fe76387…` |
| `packages/docs/public/examples/design-system.fig` | 1 | 320×313 | yes, `35aca6ba…` |
| `design-system.fig` | 2 | 640×626 | yes, `820dcc83…` |
| `tests/fixtures/circle-text.fig` | 1 | 482×494 | yes, `bb9f0bd1…` |
| `tests/fixtures/pencil_simple.pen` | 1 | 1440×268 | yes, `915040d0…` |

- All exits were 0 with no font-substitution warning. The first two runs took 96 s and 56 s, later ones 0-14 s. The CPU time of the first run was under 1.2 s, so the wall time was cold start (module transform and disk), not rendering.
- **Not tested:** determinism across machines or OSes (CanvasKit WASM should be platform-independent, but not verified), the large fixtures (`material3.fig` 57 MB, `nuxtui.fig` 86 MB, excluded by the brief), `gold-preview.fig` (550 KB, skipped for time), and documents with images, emoji or web fonts. Emoji goes through a browser 2D canvas in the app (`renderer.md`, `canvas/text/emoji/raster.ts:34`), so headless emoji output may differ from the app's.

### 3. UI framework test harnesses

**GPUI** (source `zed-industries/gpui` at `32011782`, 2026-12-09; GPUI moved out of the Zed repo, which now checks it out from there in `.github/workflows/publish_gpui.yml`):
- `#[gpui::test]` expands to a normal `#[test]` under a deterministic test dispatcher; `SEED`/`ITERATIONS` reproduce interleavings (Zed `.agents/skills/gpui-test/SKILL.md`, zed `2b464f8c`).
- `TestAppContext`: `add_window`, `add_window_view`, `simulate_keystrokes`, `simulate_input`, `dispatch_action`, `run_until_parked`, `simulate_new_path_selection`, `simulate_path_prompt_response`, `simulate_prompt_answer`, `simulate_window_resize`, `simulate_window_scale_factor_change` (`crates/gpui/src/app/test_context.rs:298-682`). `VisualTestContext` adds `simulate_mouse_move/down/up`, `simulate_click`, `simulate_modifiers_change`, `simulate_event`, `draw` (`test_context.rs:887-1107`). Path prompts and message dialogs are scriptable, which covers Save As and Open.
- `VisualTestAppContext::capture_screenshot` "renders the scene to a Metal texture and reads the pixels directly", with the note that the visual test platform is "macOS-only for now" (`crates/gpui/src/app/visual_test_context.rs:380-387`, `crates/gpui/src/platform/visual_test.rs:1-6`).
- `HeadlessAppContext` is a "cross-platform headless app context" on `TestPlatform` that takes a real text system (DirectWrite, CoreText) and an optional renderer for `capture_screenshot` (`crates/gpui/src/app/headless_app_context.rs:1-9,177-180`). `render_to_image` is implemented in `gpui_apple/metal_renderer.rs` and `gpui_d3d11/directx_renderer.rs` (GitHub code search); **no Linux implementation was found**, so headless UI screenshots on Linux are not verified.
- **GPUI Kit** (`longbridge/gpui-component` `67b36e11`, 2026-12-09): UI integration tests find elements by `ElementId`, role and label, and dispatch real GPUI events; "Element snapshots do not inspect pixels" (`website/docs/test.md:41-42`). The in-process `driver` reads one command per line from stdin or a Unix socket (`click label:Name`, `key secondary-s`, `drag`, `type`, `find role:…`, `screenshot`, `resize`, `appearance`). Each input command replies after the frame it caused is drawn. It runs only with debug assertions and the `driver` feature; `secondary-` means cmd on macOS and ctrl elsewhere; `GPUI_KIT_DRIVER_SIZE` fixes the window size (`website/docs/driver.md`, command table and "Windows and the foreground"). The socket mode is a Unix domain socket; stdin works everywhere.

**Slint** 1.19.1: `i-slint-backend-testing` is an "internal crate" that "does not follow the semver convention" and must be pinned with `=x.y.z`. It offers `init_no_event_loop`, `init_integration_test_with_mock_time`, `mock_elapsed_time`, and `ElementHandle::find_by_accessible_label`/`find_by_element_id`/`invoke_accessible_default_action`/`single_click` (docs.rs/i-slint-backend-testing/1.19.1). The Rust API has no screenshot call; screenshots appear only through Slint's embedded MCP server tool `take_screenshot`, which needs a display or `SLINT_BACKEND=headless` (same page). The commercial "Slint UI Testing" add-on is paid (`ui-framework.md` [S10]).

**egui** (only as a reference design): `egui_kittest` 0.38.0 finds nodes through AccessKit (`get_by_label`), and its snapshot test uses a per-pixel `threshold` (default 0.6, YIQ distance) plus `max_failed_pixels`, with per-OS overrides in `kittest.toml` (docs.rs/egui_kittest/0.38.0). That per-OS threshold file is a good pattern to copy.

### 4. Interaction parity design

**Options compared**

| Option | macOS | Windows | Linux | CI | Determinism | Verdict |
|---|---|---|---|---|---|---|
| A. Both apps through MCP tools (`/rpc` on TS, same tool names on Rust) | yes | yes | yes | yes | high | Good for tool-level behaviour, already covered by rust-anything recordings of the 157 Core tools. Does not exercise pointer, keyboard, menus or panels, so it is not UI parity. Use it for setup and for `doc` checkpoints. |
| B. TS via Playwright, Rust via its framework's in-process harness, one flow file | yes | yes | yes | yes | high (GPUI seeded scheduler; Playwright `workers: 1`) | **Recommended.** |
| C. OS-level input (enigo, AccessKit client) against both real apps | needs Accessibility (TCC) permission and a foreground window | yes | needs X11/Xvfb; Wayland blocks synthetic input | flaky | low | Only for a small native acceptance set. |
| D. Framework harness only, with no TS run | yes | yes | yes | yes | high | Proves nothing about parity on its own. B records the TS side once and reuses it. |

**Flow file** (`rust/parity/flows/<area>/<name>.yaml`):

```yaml
id: shapes/draw-rect-move-undo
fixture: empty            # or a .pen/.fig under rust/parity/fixtures
id_session: 7             # fixed ID session on both sides (trap 1)
viewport: { width: 1280, height: 800, scale: 2, pan: [0, 0], zoom: 1 }
steps:
  - key: r                                      # tool shortcut
  - pointer: { drag: [[100, 100], [300, 220]] } # scene coordinates, not screen
  - expect: doc                                  # canonical dump checkpoint
  - key: secondary-z
  - key: secondary-shift-z
  - pointer: { drag: [[200, 160], [260, 200]], mods: [shift] }
  - command: align-left                          # an EditorCommandId, as in menu/schema.ts
  - menu: [Edit, Duplicate]                      # by label path, as openAppMenu does
  - type: "Hello"                                # only after a step that starts text editing
  - save: { as: out.pen }                        # path prompt answered by the driver
  - reopen: out.pen
  - export: { format: png, scale: 2 }
  - expect: [doc, canvas, file]
```

- **Coordinates are scene coordinates.** Each driver maps them through its own viewport, as `CanvasHelper.screenPositionOf` does today (`tests/helpers/canvas.ts:135-150`). Screen positions differ between a Vue and a native layout, while scene coordinates do not.
- **Keys use the GPUI Kit spelling** (`secondary-shift-z`), which matches Playwright's `ControlOrMeta` (`tests/helpers/canvas.ts:25-26`) and the GPUI driver; the TS interpreter translates.
- **Panel steps** (`field: { region: Design, label: W, value: 120 }`, `click: { role: button, label: "Add fill" }`) address controls by role and label, the same rule `tests/AGENTS.md:18` sets. The Rust UI must expose the same accessible names; that requirement becomes part of the UI port.
- **Checkpoints:** `doc` = canonical JSON dump (below); `canvas` = the renderer's CPU raster of the current viewport with chrome off (`?no-chrome&no-rulers` on TS); `file` = byte or semantic comparison of saved and exported files (`.pen` as JSON, `.fig` decoded through the Kiwi codec, PNG through the render metric).
- **Canonical document dump:** use `pairdraw tree --json` and `node --json` (`packages/cli/src/commands/tree.ts:31,54`, `node.ts:21,38`), extended to every property, or the `.pen` writer output, normalised: IDs remapped in creation order, floats rounded to 1e-4, keys sorted, timestamps removed. The Rust CLI must produce the same dump, which the CLI/MCP milestone already proves.
- **Drivers:** the TS interpreter is one Playwright spec that loads every flow file (`test.describe` per file) and writes `rust/parity/recordings/<flow>/{doc-N.json,canvas-N.png,files/}`. The Rust interpreter is one `#[gpui::test]` per flow (generated by a build script, or one data-driven test with `libtest-mimic`) on `VisualTestContext`. Path prompts use `simulate_new_path_selection`/`simulate_path_prompt_response`. Canvas checkpoints call the editor's own raster export, not `capture_screenshot`, so the comparison stays OS-independent.
- **Autosave:** autosave writes in place after 3 s (plan "Key facts"). The TS side needs real or faked timers; the Rust side advances GPUI's test clock (`background_executor().timer(...)`, gpui-test skill). Flow step `wait: autosave`. Recovery drafts live in IndexedDB (`persistence.md`), so "reopen after crash" is a Rust-only flow plus a migration test, not a parity flow.

### 5. How much of the e2e suite transfers (sample)

Sample: every 10th app spec from the sorted list (42 files). Category = what the spec needs to pass.

| Category | Count | Specs (paths under `tests/e2e/`) | Becomes |
|---|---|---|---|
| R. Render: a scene built by script, canvas snapshot | 8 | `canvas/boolean-visual`, `canvas/dashed-containers-visual`, `canvas/label-anatomy`, `canvas/occurrence-text-visual`, `canvas/prototype-connections-visual`, `canvas/shadow-silhouette-visual`, `canvas/sticky-visual`, `properties/effects` | Render fixture, mechanically: run the builder headless, save `.pen`, export the reference |
| F. Canvas or doc interaction (pointer, keys, undo, viewport) | 10 | `canvas/frame-creation-preview` (its renderer-internal counters do not transfer), `canvas/text/path-visual`, `canvas/vector/bend-transform`, `comments/comments`, `components/instance-child-resize`, `design/icon-content`, `editor/auto-layout/undo`, `keyboard/nudging`, `text/aligned-selection`, `viewport/zoom/tool` | Flow file, semi-mechanical (store setup becomes fixture or `tool` steps) |
| I. File I/O, clipboard, export | 4 | `app/document-drop`, `app/opened-documents`, `clipboard/tauri-plugin-routing`, `export/basic` | Flow with `file` checkpoints |
| P. Panel UI with a document effect | 2 | `layers/reorder`, `properties/bound/visibility` | Flow with role/label steps |
| U. UI chrome only (tabs, settings, panel visuals) | 6 | `app/tabs/rename`, `fonts/settings`, `panels/on-demand`, `properties/panel/hierarchy`, `properties/typography-panel`, `settings/theme` | Native UI tests, rewritten by hand; panel screenshots re-recorded natively |
| X. Does not transfer | 12 | `chat/agent-session-controls`, `chat/edit-notice-document`, `chat/markdown`, `chat/reasoning`, `chat/streaming/reply.webkit`, `collab/voice/blocked` (gated), `dom-css/agent-html` (browser CSS engine), `settings/ai-setup`, `settings/mcp/failure`, `toolbar/hud` (mobile layout), `ui/tooltips.webkit`, `code/plugin-pointer` (JS plugin sandbox, depends on the plugin decision) | Dropped, or rewritten when the feature is ported |

**Estimate (labelled as such):** R 19%, F+I+P 38%, U 14%, X 29%. Applied to 415 app specs that is about 80 render cases, about 160 flows, about 60 hand-written UI tests and about 120 that do not carry over. The sample matches the suite's area mix (canvas 10/42 = 24% vs 104/415 = 25%; chat 5/42 vs 44/415). The 87 canvas-region snapshot specs map to R or F.

### 6. Render-parity metric and calibration

Proposed pixelmatch-semantics thresholds (YIQ `threshold`, AA pixels excluded as in `compare.ts`) per fixture class, as starting values to calibrate, not final:

| Class | Examples | `threshold` | Max differing pixels | Why |
|---|---|---|---|---|
| Shapes, fills, strokes, gradients, booleans | `slots.fig`, `boolean-visual` scenes | 0.1 | 0.1% | Same Skia raster pipeline on both sides (`renderer.md`) |
| Effects (blur, shadow, backdrop, noise, SkSL) | `effects` scenes, shader gallery | 0.2 | 0.5% | Blur kernels and SkSL codegen can drift between m149 and m158 |
| Text | `circle-text.fig`, `intl-text-visual` | 0.2 | 1% on Linux; macOS/Windows only after FreeType-alongside-native | Shaping, ICU and FreeType versions moved (`text.md`) |
| Images (decode, filters, adjustments) | image-fill fixtures | 0.15 | 0.5% | Decoder and colour management differences |
| Interaction canvas checkpoints | flow `canvas` | same as the class of the drawn content | — | Overlays are drawn by our own renderer |

- Size mismatch = failure (as `compare.ts:29`). Always write a diff mask and the Rust PNG next to the reference on failure.
- **Calibration step:** (1) export every reference twice on Linux and macOS and confirm byte equality (done for 5 fixtures on macOS); (2) build skia-safe `0.99.0` (m150, nearest to CanvasKit's m149) once, as `renderer.md` proposes, and render the full fixture set to measure the "pure port" floor; (3) render with the pinned m158 build to measure version drift; (4) set each class threshold at the measured m158 maximum plus a margin and record it in `rust/parity/thresholds.toml` with per-OS sections (the `kittest.toml` pattern). Any later loosening needs a written reason, matching `testing.md:92` ("Never relax tolerances … to turn a failed run green").

### 7. Cross-platform CI

| Job | Runner | GPU | Display | What runs |
|---|---|---|---|---|
| Render parity | `ubuntu-24.04`, `macos-15`, `windows-2025` | not needed: skia CPU raster | none | Rust renderer vs references; text thresholds strict on Linux |
| Flow parity | same three | not needed | none (GPUI `TestPlatform`, `ZED_HEADLESS=1`) | `cargo test -p pairdraw-parity` over all flows |
| UI smoke (real window) | same three | software is fine | Xvfb on Linux (`xvfb-run`); macOS and Windows runners have a session (not verified for windowed Metal on macOS) | GPUI Kit driver scripts, screenshots kept as artifacts only |
| TS reference refresh | `ubuntu-24.04` (+ local macOS) | SwiftShader, as today | Playwright | Re-record `recordings/` only when the TS reference commit moves |

- Standard runner sizes: public repos get 4 CPU/16 GB on Linux and Windows x64 and 3 CPU (M1)/7 GB on `macos-15`/`macos-latest`; private repos get 2 CPU/8 GB on Linux and Windows (docs.github.com, "GitHub-hosted runners"). GPU runners are a larger-runner feature for Team and Enterprise plans (same page). The larger-runner page says MPS and nested virtualization are unsupported on arm64 macOS because of Apple's Virtualization Framework (docs.github.com, "Larger runners"). So parity must not depend on a GPU.
- Pairdraw's current CI runs Playwright only on `ubuntu-latest` (`app-e2e.yml:46,89,125`), and only builds on macOS and Windows (`build.yml:119`). Testing all three OSes from the start is new work, about 3× the runner minutes per parity job.

## Semantic traps for the port

1. **Node IDs are random per process.** `generateId` returns `${idSession}:${n}` with a random session (`packages/scene-graph/src/ids.ts:10-35`). Flows must fix the session (`setIdSession`) on both sides, and the Rust app must expose the same hook, or the dumps must remap IDs.
2. **Per-OS baselines today.** The 514 PNGs are split darwin/linux; none is cross-platform and no Windows set exists. They cannot serve as Rust references directly. Regenerate references from the headless export, which also has no DOM chrome.
3. **Canvas-region screenshots include DOM overlays** drawn over the canvas (toolbar, popovers; `tests/helpers/canvas.ts:122,158-172`). Parity references must be taken with `no-chrome&no-rulers` (`src/app/runtime/config.ts:68-69`) or through the raster export, or they mix Vue pixels in.
4. **Screenshots run at `deviceScaleFactor: 2`** (`playwright.config.ts:71`). Record references at scale 2 for canvas checkpoints and at 1 and 2 for exports.
5. **Test mode changes behaviour:** `?test` turns off viewport motion and drafts (`config.ts:77-78`); the shared `storageState` sets accent blue, turns off chat animation and opens layers (`playwright.config.ts:49-68`); new documents get the light page colour in `useLightPage` (`canvas.ts:82-98`). The Rust test profile must reproduce these defaults or flows diverge at step 0.
6. **Text pixels:** CanvasKit always uses FreeType; stock rust-skia uses CoreText or DirectWrite on macOS and Windows (`renderer.md`, `text.md`). Until `freetype-alongside-native` is built, text parity is valid only on Linux.
7. **Emoji and JPEG/WEBP:** emoji are rasterized by the browser 2D canvas, and JPEG/WEBP encoding falls back to a browser canvas (`renderer.md`: `canvas/text/emoji/raster.ts:34`, `io/formats/raster/render.ts:247`). Headless CLI references may not match the app for these; keep them out of the first fixture set or record from the app.
8. **Platform shortcuts:** menu entries carry `shortcut` and `shortcutMac`, `accelerator` and `acceleratorMac`, and a `target` of `browser|native` (`src/app/shell/menu/schema.ts:44-60`). The flow list must be generated per platform, and browser-only items (`target: 'browser'`) are not parity items for a native app.
9. **Field focus keeps keys:** `fieldKeepsKey` and `shouldIgnoreShortcut` (`src/app/shell/keyboard/registry.ts:236-280`) decide when a shortcut is swallowed by an input. A flow that presses a key after a panel edit depends on this rule and on the focus state.
10. **pixelmatch semantics:** Pairdraw's helper uses threshold 0.1, `includeAA` false and returns null on a size mismatch (`compare.ts:21-44`); Playwright's config uses 0.3 plus a 1% ratio (`playwright.config.ts:30-38`). A Rust comparer must reproduce pixelmatch's YIQ distance and AA detection exactly, or the thresholds above mean something different. Port the JS algorithm and check it against `comparePNGs` on recorded pairs, as a rust-anything unit.
11. **Cold-start wall time:** the first headless export took 96 s, almost all of it waiting. Reference generation should run in one long-lived process (`pairdraw shell` or a Bun script that loops over the fixtures) rather than one CLI process per file.
12. **Renderer-internal assertions** (backing rebuild counts in `canvas/frame-creation-preview.spec.ts`, retained vs tiled renderer, `config.ts:60-62`) are implementation probes; drop them from flows and keep them as Rust renderer unit tests.

## What Phase 0 records now vs later

**Now (Phase 0, while the TS app is the reference):**
- `rust/parity/flows.md`: the flow list, generated from data rather than by hand: one row per menu entry in `schema.ts` (139, minus `target: 'browser'`), per shortcut in the registry and the shortcuts doc, per canvas tool, plus the core scenarios (create frame, draw each shape, select, multi-select, move, resize, rotate, edit text, undo/redo, group/ungroup, components, auto layout, save `.pen`/`.fig`, autosave, reopen, export PNG/SVG/PDF). Each row: id, steps summary, checkpoints, source spec it came from, platform notes.
- `rust/parity/fixtures/`: the small fixtures (`slots.fig`, `design-system.fig`, `circle-text.fig`, `gold-preview.fig`, `variable-override-precedence.fig`, the 5 `.pen` files) plus `.pen` dumps of the scene builders under `tests/helpers/canvas/**/scene.ts` (the R category).
- `rust/parity/references/`: PNG at scale 1 and 2 for each fixture and page, exported with `--font-policy strict` and offline fonts, with SHA-256 and the TS commit, recorded on Linux (CI image) and macOS; plus canonical `tree --json` dumps.
- The canonical dump format, and the fixed-ID-session hook, agreed and written down.

**Later:**
- The Playwright flow interpreter and the flow recordings: at the CLI/MCP milestone, once the canonical dump is final.
- Thresholds: at the renderer milestone, after the m150/m158 calibration.
- The Rust flow driver: at the UI milestone, after the GPUI/Slint decision (the flow format does not depend on it).
- Large fixtures (`material3.fig`, `nuxtui.fig`) as nightly render-parity jobs.

## Open questions for the owner

1. **References from Linux or macOS?** Text parity is only meaningful on Linux until FreeType-alongside-native is built. Should Linux be the authoritative reference OS for text, with macOS and Windows held to the looser thresholds until then?
2. **Accessible names as a hard requirement.** Flow panel steps need the Rust UI to expose the same role and label as the Vue UI. Accept that as a rule for the UI port?
3. **UI chrome visuals.** Panel and settings screenshots (about 14% of specs) cannot be compared with the Vue app. Accept native re-recorded baselines plus a one-time visual review instead?
4. **Runner minutes.** Three OSes on every PR for render and flow parity, or Linux on every PR and macOS/Windows nightly until the UI milestone?

## Sources

- Pairdraw (worktree `003ed1ce49`): `playwright.config.ts`, `tests/AGENTS.md`, `packages/docs/development/testing.md`, `tests/helpers/canvas.ts`, `tests/helpers/menu.ts`, `tests/helpers/canvas/effects/driver.ts`, `tests/e2e/**` (sample listed above), `src/app/runtime/config.ts`, `src/app/shell/menu/schema.ts`, `src/app/shell/keyboard/registry.ts`, `packages/docs/reference/keyboard-shortcuts.md`, `packages/core/src/io/formats/raster/compare.ts`, `packages/cli/src/commands/{export/index.ts,export/font-policy.ts,tree.ts,node.ts}`, `packages/scene-graph/src/ids.ts`, `.github/workflows/{app-e2e.yml,build.yml}`.
- Prior research in this worktree: `rust/research/{ui-framework.md,shape.md,renderer.md,text.md,persistence.md}`.
- GPUI: `zed-industries/gpui` at `320117824ed2411d371ee77cc94db0871a06ad56` (2026-12-09): `crates/gpui/src/app/test_context.rs`, `visual_test_context.rs`, `headless_app_context.rs`, `platform/visual_test.rs`, `platform/test/window.rs`; Zed `2b464f8cac95` `.agents/skills/gpui-test/SKILL.md` and `.github/workflows/publish_gpui.yml`.
- GPUI Kit: `longbridge/gpui-component` at `67b36e114e` (2026-12-09): `website/docs/test.md`, `website/docs/driver.md`.
- Slint: https://docs.rs/i-slint-backend-testing/1.19.1/i_slint_backend_testing/
- egui: https://docs.rs/egui_kittest/0.38.0/egui_kittest/
- GitHub runners: https://docs.github.com/en/actions/reference/runners/github-hosted-runners (fetched 2026-12-09); https://docs.github.com/en/enterprise-cloud@latest/actions/reference/runners/larger-runners (MPS / nested virtualization note, from search result, not fetched in full).
- Measurement: 10 headless exports run 2026-12-09 on the owner's Mac (macOS, Darwin 25.6.0), hashes in §2. Not verified: cross-OS determinism, Linux headless GPUI screenshots, windowed Metal on `macos-15` runners.

DONE
