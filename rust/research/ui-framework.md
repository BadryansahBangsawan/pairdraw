# UI framework for a native Rust Pairdraw

Researched 2026-12-09. Versions are what crates.io and the repos showed on that day.

## Question

If the owner picks a native Rust UI instead of keeping the Vue webview, which framework should carry the ~700-file, ~180k-line UI? That covers the properties panel, layers tree, toolbar, dialogs, menus, settings, home and tabs, multi-window, the native macOS menu bar, two themes and 10 languages. The hard constraint: a region whose pixels come from our own skia-safe Metal surface, with no CPU copy per frame.

## Verdict

| Rank | Framework | Confidence | One-line reason |
|---|---|---|---|
| 1 | **GPUI** (Zed), consumed as `gpui-pre` 0.3.16 + **GPUI Kit** (`gpui-component`) 0.13.0 | Medium | The only candidate that composites a raw macOS `NSView` (our `CAMetalLayer`) into its scene with UI overlays drawn above it [G3][G4]. It also has native menus, AccessKit, IME, multi-window, a headless test harness, an in-process driver, and a 75+ component kit with dock, tree, table, color picker and code editor [G1][G6][K1][K2][K3]. Its weak points: pre-1.0 with frequent breaking changes [G2], and native-view hosting is **macOS-only** [G3]. |
| 2 | **Slint** 1.19.1 | Medium | Stable 1.x. It has a documented zero-copy path on all three OSes (import a `wgpu::Texture` into `slint::Image`, rendered by Metal, D3D12 or Vulkan) [S2][S3], AccessKit [S5], native `muda` menus [S6] and translations [S8]. Costs: a separate `.slint` DSL, no ready-made editor widgets (dock, tree, inspector), the GPLv3 or royalty-free-with-attribution license [S9], the skia-safe version lock described below, and a UI-testing product that is a paid add-on [S10]. |
| 3 | **egui** 0.38.0 | Low | Mature, with AccessKit, `egui_kittest` and a wgpu paint callback for the canvas [E1][E2]. But it is immediate mode, has a custom non-macOS look and no native menu bar. A Figma-class panel set is possible (Rerun does it [E1]), but it fights the retained, reactive model the Vue UI is written in. |

Not recommended: **Iced** 0.14.0 has no AccessKit in any release (the a11y PR #1849 slipped from 0.13 to 0.14 and never shipped [I2]), no native menus, and no release in the year since 2025-12-07 [I1]. **Dioxus native / Blitz** is "currently in a beta state" with "many bugs and missing features" [D1]. **Makepad** has had no crates.io release since 1.0.0 (2025-05-13) [M1], its README does not mention accessibility or IME [M2], and it renders through its own Metal/DX11/GL backends with no published external-texture path (not verified). **Xilem/Masonry** 0.5.0 (2026-12-03) is Vello + AccessKit and still alpha-grade 0.x [X1]. It is worth watching but too young for 180k lines.

### Canvas-hosting path for GPUI (top pick), step by step

GPUI's `NativeView` landed upstream on 2026-11-22 in Zed PR #67311, "Composite native views into the scene on macOS" [G4]. The `gpui-pre` 0.3.16 snapshot is of zed@344bcda, dated 2026-12-06 [G5], so it includes that PR.

1. **Make the view.** Create an `NSView` subclass with `wantsLayer = YES` whose backing layer is a `CAMetalLayer`: `BGRA8Unorm`, the same `MTLDevice` Skia will use, `contentsScale` = the window backing scale.
2. **Attach it.** Call `unsafe NativeView::new(view_ptr, window, cx)` [G3] and use the returned handle as an element in the editor layout, for example a flex-1 child between the side panels. GPUI then owns the view's frame, its visibility and its z-order among native views [G3].
3. **Overlays.** "Elements painted after it cover it like they would cover any other element" [G3]. GPUI popovers, context menus, tooltips and the command palette therefore draw over the canvas. The `native_view.rs` example shows a palette opening across a `WKWebView` edge [G7].
4. **Skia context.** Build skia-safe (feature `metal`, current 0.158.0 [K5]) with `gpu::mtl::BackendContext::new(device, queue)` and then `gpu::direct_contexts::make_metal(...)`. GPUI does not use Skia, so nothing pins our skia-safe version.
5. **Per frame.** Call `layer.nextDrawable()`, wrap `drawable.texture` with `BackendRenderTarget::new_metal` and `gpu::surfaces::wrap_backend_render_target`, draw the scene, call `flush_and_submit()`, then present the drawable through a Metal command buffer. All of this stays on the GPU, so no CPU copy. Drive frames on demand from our own `CADisplayLink` or GPUI's `on_next_frame`.
6. **Resize.** When the element's bounds change, update `drawableSize` (bounds × scale). GPUI moves the view through the platform compositor, so for "a frame or two" after a move or resize part of the element can be uncovered. `NativeView::set_background(color)` fills that strip [G3].
7. **Input.** Mouse input over the view goes to the view unless a GPUI element painted later blocks it. The view takes keyboard input directly while its `FocusHandle` is focused, and keys it leaves go on to GPUI key bindings. `reserve_action` keeps chosen shortcuts away from the view [G3]. So the NSView must forward `mouseDown`, `scrollWheel`, `magnifyWithEvent` and the rest to the Rust editor. For **in-canvas text editing with IME** the NSView must implement `NSTextInputClient` itself (see the open questions).
8. **Windows and Linux.** `NativeView::new` "fails on every other platform" [G3]. The other GPUI hook, `surface()`, is macOS/iOS-only and accepts only `kCVPixelFormatType_420YpCbCr8BiPlanarFullRange` (YUV 4:2:0 video frames) [G8]. Chroma subsampling makes it unusable for a design canvas. Nothing zero-copy exists there today. The options are (a) a GPU→CPU→GPU copy through `img()`, (b) patching `gpui_d3d11` / `gpui_wgpu`, or (c) the `gpui-fast` fork, which GPUI Kit says composites native surfaces on macOS and Linux [K4] (not verified).

Unverified point to settle in a spike: GPUI Kit's WebView docs still say "On gpui-pre, the native view is attached to the window directly … covers GPUI content … including popovers" [K4]. That contradicts upstream #67311 [G3][G4]. The text probably predates the 2026-11-22 merge, but only a 1-day spike proves it.

### Slint fallback path (if Windows/Linux zero-copy is a must for v1)

Select the wgpu backend with `BackendSelector::require_wgpu_30()`, take the `device`/`queue` from `set_rendering_notifier` (`GraphicsAPI::WGPU30`) [S2][S3], and create a `wgpu::Texture`. Get its native handle with `texture.as_hal::<Metal>()` (or `Dx12`, or `Vulkan`) and wrap it as a Skia render target, the same way Slint's own Skia-on-wgpu renderer does in `internal/renderers/skia/wgpu_31_surface/metal.rs` [S4]. Draw in `BeforeRendering`, then `slint::Image::try_from(texture)` puts it on an `Image` element [S2][S3]. The trap: `skia-bindings` declares `links = "skia"` [K6], so only one Skia can be linked. If Slint's Skia renderer is enabled, our skia-safe must equal Slint's pin. Today that is 0.157.0 [S4] while skia-safe is at 0.158.0 [K5]. Using Slint's FemtoVG-wgpu renderer for the chrome avoids the lock.

## Comparison

Markers refer to Sources. "nv" = not verified.

| Criterion | GPUI + GPUI Kit | Slint 1.19 | Iced 0.14 | egui 0.38 | Dioxus native (Blitz 0.3β) | Makepad 1.0 |
|---|---|---|---|---|---|---|
| 1 Text editing | Core `InputHandler` with marked-text ranges [G6]; Kit `Input` (multi-line, undo manager [K7]), code editor "stable at 200K lines" [K1] | `LineEdit`, `TextEdit` std-widgets [S7]; undo nv | `text_editor` since 0.12, `rich_text` 0.13 [I1] | `TextEdit` with undo (nv) | HTML form controls are a goal [D1] | nv |
| 2 IME | macOS `setMarkedText:`/`insertText:` implemented [G9]; Win/Linux nv | via winit (nv) | "Input method support" in 0.14 [I1] | via winit (nv) | not mentioned [D1] | not mentioned [M2] |
| 3 Accessibility | AccessKit 0.24 + accesskit_macos/windows/unix in upstream gpui [G2][G10]; Kit has a11y tests [K3]; Zed's own UI coverage nv | AccessKit via winit, default feature [S5] | none released [I2] | AccessKit on Windows and macOS [E1] | AccessKit in `blitz-shell`, planned overall [D1] | not mentioned [M2] |
| 4 Native menus | `set_menus`, `set_dock_menu` native [G6]; Kit `native_menu` AppKit/Win32 context menus [K4] | `MenuBar` native through `muda` 0.22 (`SLINT_NO_MUDA` turns it off) [S6] | none | none (use `muda` yourself) | nv | nv |
| 5 Multi-window, dialogs, DnD, clipboard | `open_window`, `prompt_for_paths`/`prompt_for_new_path` [G6]; `NSDraggingSource` drag-out [G9]; clipboard = String/Image/ExternalPaths, **no HTML** [G11] | multi-window yes; `DragArea`/`DropArea`, drops from other apps [S11]; file dialogs need `rfd` (nv) | multi-window since 0.12 [I1] | viewports (nv) | nv | nv |
| 6 macOS feel | custom-drawn; `window.appearance()` + observer for system dark mode [G6]; HiDPI | custom-drawn styles ("native" style nv) | custom | custom, non-native look | HTML/CSS look | custom |
| 7 Rendering, perf | Metal on macOS (`gpui_apple`), D3D11 on Windows, wgpu on Linux [G2]; no published benchmarks ("fastest IDE" is a marketing claim [G12]) | FemtoVG GL/wgpu, Skia GL/Metal/Vulkan/D3D, software [S1]; project claim "<300KiB RAM" runtime (embedded) [S12] | wgpu / tiny-skia | wgpu or glow [E1]; full layout every frame [E1] | Vello via AnyRender [D1] | Metal/DX11/GL/WebGL [M2] |
| 8 Skia Metal canvas, no CPU copy | **Yes on macOS** via `NativeView` (raw CAMetalLayer, overlays above) [G3][G4][G7]; no on Win/Linux [G3][G8] | **Yes on all OSes** via wgpu texture import + `as_hal` [S2][S3][S4]; one-Skia lock [K6] | Yes in principle: `shader::Primitive` gets `Device`/`Queue`/`RenderPass` [I3]; Skia interop nv | Yes in principle: `CallbackTrait` gets `Device`/`Queue`/`RenderPass` [E2] | wgpu texture example [D1] | nv |
| 9 Maturity | pre-1.0, "often breaking changes" [G2]; official crate stuck at 0.2.2 (2025-10-22), weekly `gpui-pre` snapshots pinned with `=` [G5][K2]; Zed $32M Series B (Aug 2025) [G13]; Longbridge Pro ships on Kit [K1] | 1.x, minor every ~2-3 months [S1]; SixtyFPS GmbH, commercial customers [S12] | 0.x, last release 2025-12-07 [I1], master active 2026-12-09 [I4] | 0.x, ~6-week minors [E3]; sponsored by Rerun [E1] | beta [D1]; dioxus 0.7.10 stable, 0.8 alpha [D2] | 1.0.0 2025-05-13, no release since [M1] |
| 10 License | Apache-2.0 (gpui-pre, Kit) [G5][K2] | GPL-3.0-only OR Royalty-free 2.0 OR commercial [S1][S9] | MIT [I1] | MIT OR Apache-2.0 [E3] | MIT OR Apache-2.0 [D3] | MIT OR Apache-2.0 [M1] |
| 11 Styling, components, i18n | Tailwind-like fluent style API; Kit 75+ components, dock, tree, table, color picker, themes [K1][K2]; i18n via `rust-i18n` 4.2 [K8] | `.slint` DSL, std-widgets, `@tr()`/gettext or bundled translations [S8] | themes, small widget set | small set; theming via `Style` | CSS | DSL + live edit [M2] |
| 12 Automation | `#[gpui::test]`/`TestAppContext`, headless app [G6]; Kit UI integration tests find by role/label, offscreen pixel renderer, in-process `driver` (stdin/socket: click, type, screenshot) [K3][K9] | free `testing` backend (experimental, nv); Slint UI Testing = paid add-on [S10] | nv | `egui_kittest` over AccessKit [E1] | nv | nv |

## Per-framework notes

**GPUI + GPUI Kit.**
- **Packaging.** Zed's own crates.io `gpui` is 0.2.2 from 2025-10-22 [G5]. The live channel is `gpui-pre`, published weekly by GPUI Kit's maintainer (huacnlee) as "gpui-pre snapshot of zed@344bcda" [G5]. GPUI Kit pins `gpui-pre =0.3.16` [K2]. Budget for an upgrade chore every bump, because the GPUI README warns of "often breaking changes" [G2].
- **AccessKit.** It is in upstream gpui now (accesskit 0.24, plus `accesskit_macos` in `gpui_macos`) [G2][G10]. GPUI builds the tree only while a screen reader is running [G10]. VoiceOver quality is not verified.
- **Platform services.** Native menu bar and dock menu [G6]. Drag-out to Finder through `NSDraggingSource` [G9].
- **Clipboard.** It carries text plus metadata, images and file paths, but **no HTML flavour** [G11]. Figma-compatible copy and paste (HTML with embedded Kiwi data) needs our own `NSPasteboard` code through objc2.
- **Shape of the kit.** It is a desktop-app kit (Longbridge Pro, a trading terminal) [K1], close in shape to Pairdraw's panels. Kit theme files map naturally from the current Tailwind tokens.

**Slint.**
- **Language and tooling.** The UI is written in `.slint` markup compiled to Rust. There is an LSP and a live preview, and it is reactive like Vue.
- **Canvas.** The wgpu texture import is documented and comes with an example (`examples/wgpu_texture`) [S3]. The `unstable-wgpu-*` features may change in minor releases [S2].
- **Menus and accessibility.** The menu bar is native on macOS through `muda` [S6]. AccessKit is a default feature [S5].
- **Missing pieces.** No dock, inspector-tree or color-picker components ship. Those would be custom `.slint` components.
- **License.**
  - Royalty-free 2.0 allows desktop, mobile and web apps, open or closed, with one condition: either show the `AboutSlint` widget in an About screen reachable from the top-level menu (or in the splash screen), or show the "Made with Slint" badge on a public web page, ideally the download page [S9].
  - Forbidden under it: distributing Slint alone, distributing an app that "exposes the Software's APIs", removing notices, and embedded use [S9].
  - GPLv3 makes the distributed app GPLv3. Pairdraw is MIT today, so that changes what forks can do.
  - Paid tiers (Startup & Individual, Small Enterprise, Enterprise) make attribution optional and impose no source obligation [S13].

**Iced.** Elm-architecture; the `Primitive::prepare/draw/render` hooks get raw wgpu [I3]. Missing accessibility and native menus are the blockers. Releases are rare (0.13 in 2024-09, 0.14 in 2025-12) [I1].

**egui.** Fastest to prototype, and the `CallbackTrait` canvas hook is simple [E2]. But a full re-layout every frame and ID-based state [E1] are a poor match for 40 property sections and big layer trees. Its look is not macOS.

**Dioxus native / Blitz.** It would keep an HTML/CSS mental model, which is attractive for porting the Vue templates. But it is still beta [D1].

**Makepad.** Custom shader DSL, its own GPU backends, and a single core maintainer listed [M2]. Recent commits are bulk drops by an "admin" account [M3]. Too risky.

## Semantic traps for the port

- **CSS layout and Tailwind.** About 700 Vue files use Tailwind utility classes and flex/grid. GPUI's style API is Tailwind-shaped (flex, gap, px/py) and maps most directly. In Slint it becomes `HorizontalLayout`/`GridLayout`, and in egui hand-written layout code.
- **Reka UI behaviours.** Pairdraw uses Popover (42 files), DropdownMenu (35), ContextMenu (25), Combobox (8) and Tree (46). Each must come from a kit or be rebuilt with focus trapping, typeahead, Escape and outside-click handling. GPUI Kit has popover, menu, combobox, tree and dialog [K2]. In Slint most are custom.
- **Transitions and motion** (47 files). GPUI has an animation element [G6] and Slint has `animate`. Exact easing parity needs work per component.
- **CodeMirror** (31 files: code panel, CSS/JSX view). GPUI Kit's code editor is the only drop-in replacement [K1]. Elsewhere it is a rewrite, or the code panel gets cut (the feature audit already lists it).
- **Canvas text editing with IME.** It lives inside our NSView under GPUI, so we must write `NSTextInputClient` ourselves. Pairdraw's current DOM text input gives this for free.
- **HTML clipboard** (Figma paste, web capture paste). No candidate exposes HTML pasteboard flavours natively in the APIs checked (GPUI verified [G11]). Plan a small platform clipboard module.
- **Overlay order over the canvas.** It works in GPUI on macOS by design [G3]. On Windows and Linux it depends on the chosen fallback.
- **The native menu schema.** `src/app/shell/menu/schema.ts` drives both the Tauri native menu and in-app menus today. The port needs one Rust menu model that feeds GPUI `set_menus` (or Slint `MenuBar`) and the in-window menus.
- **i18n.** The 10 locale JSON files under `src/app/i18n/**/locales` need converting to `rust-i18n` YAML (GPUI Kit) or gettext/bundled (Slint). Plurals and interpolation must be checked per key.
- **Interaction-parity tests.** The 447 Playwright specs drive the DOM today. GPUI Kit's role/label queries plus its driver [K3][K9] are the closest replacement; screenshot baselines would need re-recording from the offscreen renderer.

## Open questions for the owner

1. **Platforms.** Is v1 of the native app macOS-only? If yes, GPUI's `NativeView` path is clean. If Windows and Linux must ship at the same time with zero-copy, Slint moves to first place, or GPUI needs a platform patch or the `gpui-fast` fork.
2. **License.** Is an MIT app depending on a GPLv3 or attribution-licensed UI toolkit acceptable? This only matters if Slint is chosen.
3. **Churn.** Is tracking a pre-1.0 framework with weekly snapshots and breaking changes acceptable (GPUI), in exchange for the richest editor-style kit?
4. **Spike.** May we run a 1-2 day spike before committing? It would cover a GPUI window with a GPUI Kit side panel, a `NativeView` CAMetalLayer drawn by skia-safe, a popover over the canvas, an IME test (Japanese/Chinese) in a Kit `Input` and in the canvas view, and a VoiceOver pass.

## Sources

- [G1] GPUI Kit README, "75+ documented components", AccessKit, UI testing: https://github.com/longbridge/gpui-component (main, 2026-12-09)
- [G2] Zed `crates/gpui/README.md` ("still pre-1.0 … often breaking changes"); `crates/gpui/Cargo.toml` (accesskit, objc2-metal); root `Cargo.toml` (accesskit 0.24, accesskit_macos 0.26, gpui_apple/gpui_d3d11/gpui_wgpu crates): https://github.com/zed-industries/zed at c6e642ca (2026-12-09)
- [G3] `crates/gpui/src/window/native_view.rs` doc comments (`NativeView`, macOS-only, compositing, input, `set_background`, `reserve_action`): same commit
- [G4] Zed PR #67311 "gpui: Composite native views into the scene on macOS", merged 2026-11-22: https://github.com/zed-industries/zed/pull/67311 (follow-up #67316)
- [G5] crates.io `gpui` (0.2.2, 2025-10-22, Apache-2.0): https://crates.io/crates/gpui ; `gpui-pre` (0.3.16, 2026-12-07, "snapshot of zed@344bcda", publisher huacnlee): https://crates.io/crates/gpui-pre
- [G6] `crates/gpui/src/app.rs` (`open_window`, `prompt_for_paths`, `prompt_for_new_path`, `set_menus`, headless app), `platform.rs` (`set_dock_menu`, `InputHandler::replace_and_mark_text_in_range`), `window.rs` (`appearance`, `observe_window_appearance`), `elements/` (animation, canvas, surface), `app/test_context.rs` (`TestAppContext`): zed c6e642ca
- [G7] `crates/gpui/examples/native_view.rs` (WKWebView composited, palette over the page edge): zed c6e642ca
- [G8] `crates/gpui/src/elements/surface.rs` (CVPixelBuffer, macOS/iOS only) and `crates/gpui_apple/src/metal_renderer.rs` `draw_surfaces` (only `420YpCbCr8BiPlanarFullRange`): zed c6e642ca
- [G9] `crates/gpui_macos/src/window.rs` (`setMarkedText:selectedRange:replacementRange:`, `insertText:`, `NSDraggingSource`): zed c6e642ca
- [G10] `crates/gpui/src/_accessibility.rs` ("GPUI integrates with AccessKit"), `crates/gpui_macos/Cargo.toml` (accesskit_macos): zed c6e642ca
- [G11] `crates/gpui/src/platform.rs` `enum ClipboardEntry { String, Image, ExternalPaths }`: zed c6e642ca
- [G12] https://zed.dev/ ("The world's fastest IDE"; no fps or startup figures), fetched 2026-12-09
- [G13] https://zed.dev/blog/sequoia-backs-zed ($32M Series B, 2025-08-20)
- [K1] GPUI Kit README (code editor "stable at 200K lines", Longbridge Pro, dock, tables, themes): https://github.com/longbridge/gpui-component
- [K2] crates.io `gpui-component` 0.13.0 (2026-12-07, Apache-2.0, deps `gpui-pre =0.3.16`, optional `gpui-fast`): https://crates.io/crates/gpui-component ; component list from `crates/component/src` (popover, menu, native_menu, combobox, tree, table, dock, color_picker, dialog, input, virtual_list), repo main 2026-12-09
- [K3] GPUI Kit `website/docs/test.md` (UI integration tests, offscreen renderer) and `crates/kit/tests/integration/` (menu_a11y, popover_a11y, input, text_selection): repo main 2026-12-09
- [K4] GPUI Kit `website/docs/webview.md` (gpui-pre vs gpui-fast overlay behaviour) and `website/docs/native-extension.md` (native_menu AppKit/Win32 adapters): repo main 2026-12-09
- [K5] crates.io `skia-bindings` 0.158.0 (2026-11-25): https://crates.io/crates/skia-bindings
- [K6] rust-skia `skia-bindings/Cargo.toml` (`links = "skia"`): https://github.com/rust-skia/rust-skia/blob/master/skia-bindings/Cargo.toml
- [K7] GPUI Kit `crates/base/src/input/base/undo_manager.rs`, `crates/kit/tests/integration/input/history.rs`
- [K8] GPUI Kit `website/docs/i18n.md` (rust-i18n 4.2, component locales en/zh/it)
- [K9] GPUI Kit `website/docs/driver.md` (in-process driver: click, type, find by role/label, screenshot; debug builds only)
- [S1] crates.io `slint` 1.19.1 (2026-11-24), release history, license expression: https://crates.io/crates/slint ; renderer list in `docs/astro/.../backends_and_renderers.mdx` (slint master 2026-12-08)
- [S2] docs.rs `slint::GraphicsAPI` (WGPU29/WGPU30, unstable) and `slint::wgpu_30` (texture import, `Image::try_from`): https://docs.rs/slint/1.19.1/slint/wgpu_30/
- [S3] `examples/wgpu_texture/README.md`: https://github.com/slint-ui/slint/tree/master/examples/wgpu_texture
- [S4] `internal/renderers/skia/Cargo.toml` (skia-safe 0.157.0, wgpu-30/31 features) and `internal/renderers/skia/wgpu_31_surface/metal.rs` (`as_hal::<Metal>`, `mtl::TextureInfo`): slint master 2026-12-08
- [S5] `internal/backends/winit/Cargo.toml` (`accessibility = accesskit, accesskit_winit`); `accessibility` is a default crate feature: https://docs.rs/crate/slint/latest/features
- [S6] `docs/astro/.../backend_winit.md` (`SLINT_NO_MUDA`: "every MenuBar and Menu is drawn by Slint instead of natively"), winit backend `muda = 0.22`
- [S7] `docs/astro/.../reference/std-widgets/views/lineedit.mdx`, `textedit.mdx`
- [S8] `docs/astro/.../guide/development/translations.mdx` (gettext or bundled translations)
- [S9] LicenseRef-Slint-Royalty-free-2.0: https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md
- [S10] `docs/astro/.../guide/development/ui-testing.mdx` ("available as an add-on to your Slint license")
- [S11] `docs/astro/.../guide/development/drag-and-drop.mdx` (DragArea/DropArea, drops from other apps, `data-transfer`)
- [S12] https://slint.dev/ ("runtime fits in less than 300KiB RAM", customers, SixtyFPS GmbH), fetched 2026-12-09
- [S13] https://slint.dev/pricing (tiers, "Attribution to Slint is optional" on paid tiers), fetched 2026-12-09
- [I1] iced releases (0.14.0 2025-12-07 with input method support; 0.12 multi-window, shader widget, text_editor; 0.13 rich_text): https://github.com/iced-rs/iced/releases ; crates.io `iced` (MIT)
- [I2] iced PR #1849 (accessibility, moved from 0.13 to 0.14 milestone, not merged): https://github.com/iced-rs/iced/pull/1849 ; issue #552
- [I3] docs.rs `iced::widget::shader::Primitive` (`prepare(device, queue)`, `draw(render_pass)`, `render(encoder, target)`): https://docs.rs/iced/0.14.0/iced/widget/shader/trait.Primitive.html
- [I4] iced master commit 2603a80a (2026-12-09): https://github.com/iced-rs/iced/commits/master
- [E1] egui README (AccessKit on Windows/macOS, egui_kittest, wgpu/glow, immediate-mode downsides, Rerun): https://github.com/emilk/egui
- [E2] docs.rs `egui_wgpu::CallbackTrait` 0.38.0: https://docs.rs/egui-wgpu/0.38.0/egui_wgpu/trait.CallbackTrait.html
- [E3] crates.io `egui` 0.38.0 (2026-12-01), MIT OR Apache-2.0: https://crates.io/crates/egui
- [D1] Blitz README ("currently in a beta state", Vello via AnyRender, AccessKit in blitz-shell, wgpu_texture example): https://github.com/DioxusLabs/blitz
- [D2] crates.io `dioxus` (0.7.10 stable 2026-07-30, 0.8.0-alpha.4 2026-11-27): https://crates.io/crates/dioxus
- [D3] crates.io `blitz-dom` 0.3.0-beta.6 (2026-11-27), MIT OR Apache-2.0: https://crates.io/crates/blitz-dom
- [M1] crates.io `makepad-widgets` (1.0.0 2025-05-13, latest): https://crates.io/crates/makepad-widgets
- [M2] Makepad README (Metal/DX11/OpenGL/WebGL, DSL, no a11y/IME mention): https://github.com/makepad/makepad
- [M3] Makepad commits API (latest 2026-12-02, author "admin"): https://api.github.com/repos/makepad/makepad/commits
- [X1] crates.io `masonry` 0.5.0 (2026-12-03): https://crates.io/crates/masonry

Not verified: VoiceOver quality in any framework; IME on Windows/Linux for GPUI and Slint; Slint `TextEdit` undo; egui viewports and IME details; Makepad external-texture hosting; Blitz IME; `gpui-fast` composition claims; whether GPUI Kit's WebView docs reflect upstream #67311.

DONE
