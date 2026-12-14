# UI framework for a native Rust Pairdraw

Researched 2026-12-09. Versions are what crates.io and the repos showed on that day.

## Question

If the owner picks a native Rust UI instead of keeping the Vue webview, which framework should carry the ~700-file, ~180k-line UI? That covers the properties panel, layers tree, toolbar, dialogs, menus, settings, home and tabs, multi-window, the native macOS menu bar, two themes and 10 languages. The hard constraint: a region whose pixels come from our own skia-safe Metal surface, with no CPU copy per frame.

## Verdict

> **Superseded on 2026-12-09.** The owner decided that macOS, Windows and Linux are all built and tested from the start, and that an embedded webview stays. Under those decisions **Slint is now first and GPUI second**. The current verdict and evidence are in "Addendum: three platforms and webview (owner decisions 2026-12-09)" at the end of this file. The original macOS-first ranking below is kept for the record.

Original ranking (macOS-first assumption):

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

## Addendum: three platforms and webview (owner decisions 2026-12-09)

The owner decided:
1. macOS, Windows and Linux are all built and tested from the start.
2. The built-in browser stays, as an embedded webview next to the canvas on all three OSes. Image AI, stock photos and vectorize stay as HTTP calls plus image UI.
3. There is no embedded JS engine in v1. AI chat, Cloud and the web/PWA build are dropped.

Dropping the web build removes GPUI's and Slint's WebAssembly targets as a factor. Image AI, stock photos and vectorize are ordinary image UI in every candidate and do not affect the ranking.

**New fact found today.** GPUI moved out of the Zed monorepo into its own repository on 2026-12-09: Zed commit 2b464f8, "gpui: Use GPUI from the zed-industries/gpui repository (#68052)". Zed now pins `gpui` by git rev [A1]. The new repo's README calls GPUI pre-1.0 with breaking changes and lists Metal, DirectX 11 and wgpu as its backends [A2]. Below, GPUI source paths refer to github.com/zed-industries/gpui at 96e71a5 (2026-12-09).

### Revised verdict

| Rank | Framework | Confidence | Why, under the new decisions |
|---|---|---|---|
| 1 | **Slint** 1.19.1 (winit backend, wgpu renderer) | Medium | The only candidate with a **documented** zero-copy texture path on all three OSes: `slint::Image::try_from(wgpu::Texture)` on Metal, D3D12 and Vulkan, so Wayland and X11 both work [S2][S3][S4]. AccessKit and IME come through winit 0.30 and accesskit_winit 0.34 on Windows, X11 and Wayland [A9][A10]. A cross-platform headless test backend finds elements by accessible label [A12]. If the webview must also sit under overlays or run on Wayland without XWayland, the same texture import can show an offscreen CEF view (option B below). Costs carried over from above: the DSL, few editor widgets, the license, and the one-Skia lock. |
| 2 | **GPUI** + GPUI Kit | Low-medium | Best component kit and best macOS story. But on **Windows and Linux there is no external-texture path at all**: `attach_native_view` returns `None` outside macOS [A3], and the D3D11 renderer's `draw_surfaces` is an empty function [A4]. The canvas would need a CPU round-trip per frame or a maintained patch to GPUI's D3D11 and wgpu renderers. The webview runs on Linux only under X11, and covers GPUI popovers on Windows and gpui-pre [K4]. Pixel tests have no Windows headless renderer [A13]. Only the experimental `gpui-fast` fork composites native content under overlays on all three OSes [A5]. |
| 3 | **egui** 0.38.0 | Low | Same wgpu, winit and AccessKit plumbing as Slint, so the canvas and offscreen-webview paths match Slint's [E2][A11]. `egui_kittest` is a strong AccessKit-based harness [A14]. It stays third for the reasons above: immediate mode, non-native look, no menu bar. |

Re-checked and still out:
- **Iced 0.14**: its canvas path is as good as Slint's (raw wgpu in `shader::Primitive` [I3]) and it has `iced_test` [A15], but there is still no accessibility in any release [I2].
- **Blitz**: beta [D1].
- **Makepad**: no external-texture path is documented, and it renders on DX11 and OpenGL rather than wgpu [M2].

None of these changes rank with the new decisions.

### (a) Hosting the skia-safe canvas on Windows and Linux

| Framework | Windows | Linux (Wayland and X11) | Evidence |
|---|---|---|---|
| Slint | Zero-copy. Use wgpu on D3D12, `texture.as_hal::<Dx12>()`, wrapped by skia-safe's `d3d` feature, the same code Slint's own renderer uses | Zero-copy. Use wgpu on Vulkan through `as_hal::<Vulkan>()`, which works under both Wayland and X11 | [S2][S3]; `internal/renderers/skia/wgpu_31_surface/{dx12,vulkan}.rs` [S4] |
| egui / Iced | Zero-copy in principle, through the same `as_hal` route inside `CallbackTrait` or `shader::Primitive` | Same | [E2][I3]; Skia interop not verified |
| GPUI | **No path.** The D3D11 `draw_surfaces` body is `Ok(())` [A4]. `surface()` is macOS/iOS-only [G8]. `NativeView` is macOS-only [A3]. skia-safe's GPU backend on Windows is D3D12 while GPUI renders with D3D11, so even a patch needs a D3D12→D3D11 shared handle (not verified) | **No path.** Linux renders through `gpui_wgpu` with no external-texture API (searched; none found [A4]) | [A3][A4] |
| GPUI fallback cost | Per frame: GPU→CPU readback of the Skia surface, then upload into GPUI's image atlas | Same | estimate below |

**Estimate (arithmetic, not measured).** One 4K BGRA frame is 3840 × 2160 × 4 B = 33.2 MB. At 60 fps that is about 2.0 GB/s of readback plus about 2.0 GB/s of upload. That is roughly 3 ms each way per frame at a sustained ~12 GB/s on a discrete GPU, plus a GPU→CPU sync stall that breaks pipelining. In total it is likely 5-10 ms of an 16.7 ms frame on mid-range hardware. Whether GPUI's atlas reuses a slot for a per-frame image or allocates a new one each frame was not verified.

### (b) Embedding a webview on all three OSes

**wry 0.58.2 facts [A6]:**
- `build_as_child` makes a child HWND on Windows and an `NSView` subview on macOS. On Linux it makes a child window **on X11 only: "This method won't work on Wayland."**
- On Linux it also requires `gtk::init` and pumping the GTK loop.
- For Wayland it requires `build_gtk` inside a GTK container (`gtk::Fixed`).

No candidate's window is a GTK widget, so **no candidate can host wry on native Wayland**. The choices are to run the whole app on XWayland, or to use an offscreen engine. GPUI Kit's docs state the same limit for GPUI [K4].

Overlay behaviour: a native child webview sits above the GPU swapchain. Popovers, menus and tooltips drawn by the toolkit cannot appear over it. This is documented for GPUI on Windows and gpui-pre [K4] and applies the same way to Slint, egui and Iced child windows (not verified per toolkit). Exceptions:
- upstream GPUI `NativeView` on macOS only [G3][A3];
- `gpui-fast`'s opt-in composition (WebView2 composition on Windows, a subsurface on Wayland, a child window plus a blended overlay window on X11), self-described as "experimental" at v0.1.0 [A5].

Focus and IME inside the webview: a child WebView2, WKWebView or WebKitGTK handles IME itself through the OS. Open wry issues to plan around:
- #1908: Windows IME candidate window loses caret position when switching between windows of the same app [A7].
- #1836: requests exposing WebView2 `AllowHostInputProcessing`, i.e. host shortcuts not reaching the app while WebView2 has focus [A7].
- #1761: a host `WH_KEYBOARD_LL` hook gets no keys while WebView2 is focused [A7].
- #1875: `set_bounds` parent-relative positioning is undocumented on Windows [A7].
- #1197: the multiwebview example does not support Wayland [A7].
- #1474: request to move from GTK3 to gtk4/webkit6 [A7].

GPUI Kit's wry wrapper hands focus back with `focus_parent()` [A8].

**Option A, wry child webview.**
- Works on macOS, Windows and Linux under X11/XWayland with every candidate that exposes a raw window handle.
- On Linux the app must force X11 for all its windows; for GPUI this is stated in [K4].
- Popovers cannot overlap the browser pane.
- Cheapest to build.

**Option B, offscreen CEF.** `cef` crate 158.1.0, tauri-apps/cef-rs, 2026-12-06 [A16].
- CEF's `OnAcceleratedPaint` hands over a shared GPU texture: a D3D11/D3D12-openable `HANDLE` on Windows, an `IOSurface` on macOS, dmabuf plane fds on Linux [A17].
- That texture can be imported into wgpu and shown with `slint::Image::try_from` (or the egui/Iced hooks), so the browser becomes an ordinary element: overlays work and native Wayland works.
- The cost: we forward input and IME ourselves (`OnImeCompositionRangeChanged` gives caret bounds [A17]), and we ship Chromium (about 100+ MB, not verified).
- GPUI cannot take this path on Windows or Linux, for the same missing-texture reason as (a).
- The Slint Servo example does the same with Servo but is "experimental and not ready for production use" [A18].

### (c) IME and accessibility on Windows and Linux

| Framework | Windows IME | Linux IME | AccessKit Windows / Linux | Quality |
|---|---|---|---|---|
| GPUI | IMM32 (`ImmSetCompositionWindow`, `ImmSetCandidateWindow`), not TSF [A19] | Wayland `zwp_text_input_v3` and X11 XIM via Zed's `xim-rs` fork [A19] | `accesskit_windows` (UIA) and `accesskit_unix` (AT-SPI) adapters wired into the Windows and Linux windows [A19] | Zed ships on all three, so the IME paths are used daily. Screen-reader coverage of Kit components: Kit has a11y tests [K3]; Narrator and Orca quality not verified |
| Slint | winit 0.30.2 (Windows IME) [A9] | winit Wayland `text_input` and X11 `ime` modules [A9][A20] | accesskit_winit 0.34 with `accesskit_unix` enabled; `accessibility` is a default feature [S5][A9] | Not verified with Narrator or Orca |
| egui | winit 0.30.13 [A11] | same winit modules [A20] | accesskit_winit 0.34.2 [A11] | README claims Windows and macOS for AccessKit [E1]; Linux not verified |
| Iced | winit, "input method support" since 0.14 [I1] | same | none [I2] | n/a |

### (d) Headless UI test harness on three OSes

| Framework | Interaction tests (no display) | Pixel / screenshot tests | Evidence |
|---|---|---|---|
| GPUI + Kit | `#[gpui::test]` / `TestAppContext` on the in-process test platform. Kit runs its interaction and layout suite on macOS, Linux and Windows CI; find by role, label or `ElementId`, click, type, resize, scale. IME tests cover handler logic only: "platform candidate windows, focus routing and OS IME integration still need native tests" | `HeadlessAppContext::capture_screenshot` / `render_to_image` on **macOS (Metal) and Linux (wgpu, lavapipe OK) only**. "No Windows headless renderer", so Windows pixel checks are skipped. GPUI's `VisualTestPlatform` is macOS-only | [K3][A13][A21] |
| Slint | `i-slint-backend-testing` 1.19.1: `init_no_event_loop` / `init_integration_test_with_mock_time` mock the windowing system; `ElementHandle::find_by_accessible_label` / `find_by_element_id`, `single_click`, `invoke_accessible_default_action`. Pure Rust, any OS | `SLINT_BACKEND=headless` with the software renderer plus the embedded MCP server's `take_screenshot` (marked unstable). The paid "Slint UI Testing" add-on drives real apps from Python | [A12][S10] |
| egui | `egui_kittest::Harness`, queries over the AccessKit tree (`get_by_label`, `click`), any OS | Snapshot tests through wgpu (needs an adapter; WARP or lavapipe in CI not verified) | [A14] |
| Iced | `iced_test` 0.14.0: headless emulator, `Selector`, `click` / `typewrite`, `Simulator::snapshot` | renderer for snapshots not stated | [A15] |

### Revised semantic traps (in addition to the list above)

- **The browser pane cannot sit under popovers** with option A on any toolkit. Dropdowns from the toolbar or the properties panel next to the browser must not overlap it, or must close when the pointer enters it.
- **Linux session choice.** Option A forces XWayland for the whole app, which loses fractional scaling and Wayland-native IME (`text_input_v3` is replaced by XIM). Option B keeps Wayland but adds Chromium.
- **WebView2 swallows host shortcuts** while it has focus (#1836, #1761 [A7]). Menu accelerators such as Cmd/Ctrl+W need an explicit route back to the app.
- **One graphics API per OS.** With Slint, the UI, the canvas (Skia on wgpu's device) and an offscreen CEF texture must all share wgpu's device. That means D3D12 on Windows and Vulkan on Linux, and the Skia renderer stays off to avoid the `links = "skia"` lock: use Slint's FemtoVG-wgpu renderer for the chrome.

### Revised open questions for the owner

1. **Webview approach.** Is option A (wry child; XWayland on Linux; no popovers over the browser) acceptable, or is option B (offscreen CEF; overlays and native Wayland; ships Chromium, more input glue) worth it?
2. **Slint license**, now that Slint is first. GPLv3 makes the shipped app GPLv3. Royalty-free 2.0 needs an About-screen `AboutSlint` widget or a "Made with Slint" badge on the download page [S9]. A paid tier removes both conditions [S13].
3. **Spike, revised.** Before committing, may we run a 2-3 day spike on Windows, Linux (Wayland and X11) and macOS? It would cover a Slint window with a side panel, a skia-safe canvas imported as a wgpu texture, a wry child webview, an IME test (Japanese) in a `LineEdit` and in the webview, a Narrator/Orca/VoiceOver pass, and one `i-slint-backend-testing` test in CI on all three OSes.

### Addendum sources

- [A1] Zed commit 2b464f8 "gpui: Use GPUI from the zed-industries/gpui repository (#68052)", 2026-12-09; root `Cargo.toml` pins `gpui = { git = "https://github.com/zed-industries/gpui", rev = "72729192…" }`: https://github.com/zed-industries/zed/commit/2b464f8cac9596dbcd4179fdca4b08b61b1c5040
- [A2] GPUI README ("pre-1.0 … breaking API changes"; Metal, DirectX 11, wgpu): https://github.com/zed-industries/gpui at 96e71a5 (2026-12-09)
- [A3] `crates/gpui/src/platform.rs` default `attach_native_view` returns `None`; only `crates/gpui_macos/src/window.rs` implements it: gpui 96e71a5
- [A4] `crates/gpui_d3d11/src/directx_renderer.rs` `fn draw_surfaces` returns `Ok(())` without drawing; no external-texture import found in `crates/gpui_wgpu/src`: gpui 96e71a5
- [A5] gpui-fast README ("Opt-in composition supports macOS, Windows and Linux (Wayland and X11)"; "The project remains experimental"; v0.1.0): https://github.com/longbridge/gpui-fast
- [A6] docs.rs `wry::WebViewBuilder` 0.58.2 (`build_as_child`, `build_gtk`, Linux notes): https://docs.rs/wry/0.58.2/wry/struct.WebViewBuilder.html ; wry README Linux/GTK notes: https://github.com/tauri-apps/wry
- [A7] wry open issues #1908, #1836, #1761, #1875, #1197, #1474: https://github.com/tauri-apps/wry/issues (queried 2026-12-09 with `gh search issues`)
- [A8] gpui-wry 0.5.0 source (`focus_parent()`): https://docs.rs/gpui-wry/0.5.0/src/gpui_wry/lib.rs.html
- [A9] Slint `internal/backends/winit/Cargo.toml` (winit 0.30.2, accesskit 0.25, accesskit_winit 0.34 with `accesskit_unix`, muda 0.22): https://github.com/slint-ui/slint/blob/master/internal/backends/winit/Cargo.toml
- [A10] Slint wgpu backends per OS (Metal, D3D12, Vulkan) per `internal/renderers/skia/Cargo.toml` comments and `wgpu_31_surface/{metal,dx12,vulkan}.rs` [S4]
- [A11] egui workspace `Cargo.toml` (winit 0.30.13, wgpu 30, accesskit_winit 0.34.2) and `crates/egui-winit/Cargo.toml` (`accesskit = ["dep:accesskit_winit"]`): https://github.com/emilk/egui
- [A12] docs.rs `i-slint-backend-testing` 1.19.1: https://docs.rs/i-slint-backend-testing/1.19.1/
- [A13] GPUI Kit `website/docs/test.md` (headless renderers macOS Metal and Linux WGPU; "no Windows headless renderer"; CI matrix; IME test limits): https://github.com/longbridge/gpui-component/blob/main/website/docs/test.md
- [A14] `egui_kittest` README: https://github.com/emilk/egui/tree/main/crates/egui_kittest
- [A15] docs.rs `iced_test` 0.14.0: https://docs.rs/iced_test/0.14.0/iced_test/
- [A16] crates.io `cef` 158.1.0+158.0.7 (2026-12-06), tauri-apps/cef-rs, Apache-2.0 OR MIT: https://crates.io/crates/cef
- [A17] CEF `include/cef_render_handler.h` (`OnAcceleratedPaint` shared handle per OS, `OnPaint` CPU BGRA buffer, `OnImeCompositionRangeChanged`): https://github.com/chromiumembedded/cef/blob/master/include/cef_render_handler.h
- [A18] Slint `examples/servo/README.md` ("Servo is still experimental and not ready for production use"): https://github.com/slint-ui/slint/tree/master/examples/servo
- [A19] gpui `crates/gpui_windows/src/events.rs` (IMM32 calls, accesskit_windows), `crates/gpui_linux/src/linux/{wayland,x11}/` (`zwp_text_input_v3`, `xim`, `accesskit_unix::Adapter`), `crates/gpui_linux/Cargo.toml` (`xim` from zed-industries/xim-rs): gpui 96e71a5
- [A20] winit IME modules: `winit-wayland/src/seat/text_input`, `winit-x11/src/ime` (master) and `src/platform_impl/linux/{wayland/seat/text_input,x11/ime}` (v0.30.x): https://github.com/rust-windowing/winit
- [A21] gpui `crates/gpui/src/platform/visual_test.rs` ("real rendering (macOs-only for now)"): gpui 96e71a5

Addendum not verified: Narrator and Orca quality in any toolkit; Skia↔wgpu interop inside egui or Iced; a D3D12→D3D11 shared-texture patch for GPUI; GPUI atlas behaviour for per-frame images; whether Slint popups render inside the main window (relevant to overlap with a child webview); CEF binary size and dmabuf→Vulkan import through wgpu on Linux; WARP or lavapipe for egui snapshot CI.

DONE

## Spike result: the Slint canvas path on macOS (row 4.1, 2026-12-14)

Code: `rust/spikes/slint-canvas` (own workspace). Slint 1.19.1 on winit with the FemtoVG-wgpu
renderer (`require_wgpu_30`, wgpu 30.0.2 on Metal) and skia-safe at the ADR-013 pin (Skia m158,
features `ganesh` + `metal`).

- **Path, as ADR-017 planned.** In `RenderingSetup` the spike takes Slint's `wgpu::Device` and
  `Queue`, creates an `Rgba8Unorm` texture (`RENDER_ATTACHMENT | TEXTURE_BINDING`), gets the
  `MTLDevice`, `MTLCommandQueue` and `MTLTexture` through `as_hal::<Metal>()`
  (`raw_device`, `as_raw`, `raw_handle`), makes a Ganesh context with
  `direct_contexts::make_metal` on wgpu's own queue, and wraps the texture with
  `backend_textures::make_mtl` + `surfaces::wrap_backend_texture`. `slint::Image::try_from`
  shows the texture. Skia and Slint submit on the same queue, so their work is ordered without
  fences, and no pixel goes through the CPU.
- **Checked.** `check.sh` runs 180 frames of an animated scene, reads two texels back from the
  texture (Skia's background `245,245,245,255` and the rectangle's `13,153,255,255`) and writes
  Slint's own snapshot of the window, which shows the side panel, the Skia canvas and a Slint
  popover with a shadow drawn over it. Skia records and submits a frame in 0.64-0.76 ms p50 and
  0.84-0.88 ms p95 (CPU time, 1720×1400 texture); the first frame takes up to 90 ms on a cold
  pipeline cache.
- **Trap found: the one-Skia lock is wider than the renderer.** Slint's Skia renderer stays off,
  but `i-slint-renderer-skia` still enters the lockfile through optional and other-OS
  dependencies (`i-slint-backend-linuxkms`, `i-slint-backend-android-activity`; cargo resolves
  every target and optional `dep?/feature` edges), and its skia-safe 0.157 clashes with ours on
  `links = "skia"`. A `[patch.crates-io]` stand-in with the same name, version and features and no
  code removes it (ADR-041). The spike builds and runs with it, which also proves no enabled Slint
  crate compiles against that renderer.
- **Environment note.** A winit window needs the macOS GUI session: a process started from a
  shell outside it (Claude Code's; `launchctl managername` fails) runs its event loop but never
  gets a window or a timer. Run GUI checks through Herdr (`hc exec`, which reports `Aqua`).

Not covered yet: D3D12 (Windows) and Vulkan (Linux, Wayland and X11), which need those machines;
reallocating the texture on window resize and scale changes; IME, accessibility and the wry child
webview, which are part of rows 4.2 to 4.5.
