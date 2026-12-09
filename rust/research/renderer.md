# Renderer for the Rust rewrite

## Question

Which renderer should the Rust app use to replace CanvasKit 0.41.1: skia-safe, vello (with wgpu), or tiny-skia (femtovg and others only where relevant)? At which version? The owner wants render parity: the same documents exported to PNG by the old and new renderers, compared with a per-pixel tolerance.

## Verdict

**skia-safe `=0.158.0`** (Skia milestone m158, released 2026-11-25), with features `textlayout`, `svg`, `webp`, plus `ganesh` and `metal` on macOS, and `ganesh` and `vulkan` on Windows and Linux. Pin it exactly, because every rust-skia minor release moves to a new Skia milestone. **Confidence: high** for the choice of library. **Medium** for the version: before the version is frozen, a parity spike should also measure skia-safe `0.99.0` (m150, the release nearest to CanvasKit's m149) as a reference (see Parity).

Why:
- Pairdraw uses SkParagraph (variable fonts, OpenType features, half leading, text height behaviour, max lines with ellipsis, RTL, placeholders, hit testing), SkPathOps, SkSL runtime shaders and blenders, Skia image filters, mask filters, `drawVertices`, and picture recording. skia-safe binds every one of those groups (table below). vello has no path booleans, no SkSL or user shader hook, no paragraph layout, and implements only 4 of its filter primitives. tiny-skia has no text, no filters, no GPU and no path booleans.
- Parity is only achievable when both sides run the same rasterizer code. CanvasKit is Skia compiled to WASM, so the old and new renderers share Skia's raster pipeline, gradient, blur and path code. vello or tiny-skia would mean re-tuning every effect against Skia's output by eye.
- Every target the owner ships has prebuilt binaries with the needed feature set, so no Skia source build is needed in CI (Practicalities).

The deciding trap: rust-skia's macOS and Windows builds do not use FreeType (`skia-bindings/build_support/platform/macos.rs:11-13`, `windows.rs:8-10` at tag 0.158.0 return `uses_freetype() = false`). Glyphs are rasterized by CoreText or DirectWrite there, while CanvasKit always uses FreeType. **Text pixel parity can only be measured on Linux** (`linux.rs:9-11` returns `true`), unless Skia is built from source with FreeType on macOS (not verified as possible through rust-skia's build options).

## CanvasKit API inventory (what Pairdraw calls)

Counts are `ck.*` occurrences across `packages/core/src`, `packages/scene-graph/src` and `src` (tests excluded). Methods called on objects (paragraph, canvas, path, picture) were grepped by name. GPU surface setup lives in `packages/vue/src/canvas/surface/gl-surface.ts`.

| Group | Pairdraw usage (path:line) |
|---|---|
| Paragraph / font collection | `ck.FontCollection.Make` `packages/core/src/text/font/collection.ts:42`; `ParagraphBuilder.MakeFromFontCollection` `collection.ts:47`; `TypefaceFontProvider` `packages/core/src/canvas/renderer/fonts.ts:109`; `Typeface.MakeFreeTypeFaceFromData` `fonts.ts:120,155`; `FontMgr.FromData` `fonts.ts:176`; `fontFeatures`/`fontVariations`/`letterSpacing`/`heightMultiplier`/`halfLeading`/`locale` in TextStyle `packages/core/src/canvas/text/paragraph/index.ts:213-229`; `TextHeightBehavior` `paragraph/index.ts:104-122`; `maxLines` + ellipsis `paragraph/index.ts:53-60`; `TextDirection.RTL` `paragraph/index.ts:352`; `addPlaceholder` `paragraph/index.ts:289`; `getRectsForRange` `packages/core/src/canvas/text/layout/index.ts:350,362`; `getGlyphPositionAtCoordinate` `layout/index.ts:328,340`; `getShapedLines` `packages/core/src/canvas/text/index.ts:120`, `canvas/labels/paragraph-cache.ts:95`; `getLineMetrics` `canvas/text/layout/lines.ts:86`; `drawParagraph` `canvas/labels/draw.ts:93`; `TextAlign.*` incl. Justify; `RectHeightStyle`/`RectWidthStyle`; `Affinity`; `ck.Font` (9, labels/rulers) |
| Paths | `PathBuilder` (58); `Path.MakeFromOp` Union/Difference/Intersect/XOR `canvas/boolean.ts:55,210,454` (XOR = EXCLUDE, `boolean.ts:20-25`), `canvas/shapes.ts:74`, `canvas/strokes.ts:374,430`, `canvas/scene.ts:1020`; `makeStroked` `canvas/strokes.ts:155`, `canvas/boolean.ts:202`; `ContourMeasureIter` `canvas/strokes/outlined-dashes.ts:95,158`; `PathEffect.MakeDash` (10) `canvas/overlays/outline.ts:29`; `toSVGString` `io/formats/stroke-outline.ts:45`, `io/formats/boolean-path.ts:25`; `toCmds` `outlined-dashes.ts:194`; verbs MOVE/LINE/QUAD/CONIC/CUBIC/CLOSE; FillType EvenOdd/Winding |
| Shaders | `Shader.MakeLinearGradient` `canvas/fills.ts:483`; `MakeRadialGradient` `fills.ts:498`; `MakeSweepGradient` `fills.ts:509`; `MakeVertices` + `drawVertices(…, BlendMode.Modulate)` `fills.ts:347,352`; picture shaders `picture.makeShader` `fills.ts:357,398`; TileMode Clamp/Repeat/Decal (`canvas/images/sampling.ts:56`) |
| SkSL runtime effects | `RuntimeEffect.Make`: diamond gradient `canvas/gradients/diamond.ts:22`, noise `canvas/noise/render.ts:34`, image adjustments `canvas/images/adjustments.ts:180`, user GLSL translated to SkSL `canvas/shaders/compile.ts:157`, pixel grid `canvas/overlays/pixel-grid.ts:57`; `makeShaderWithChildren` `adjustments.ts:202`, `noise/render.ts:87`, `shaders/effect.ts:142`, `shaders/draw.ts:96`; `RuntimeEffect.MakeForBlender` (linear dodge/burn) `canvas/blend.ts:81` |
| Image filters | `ImageFilter.MakeBlur` (Decal) `canvas/effects.ts:41,50`; `MakeDropShadowOnly` `canvas/shadows.ts:115`, `effects.ts:32`; `MakeDilate`/`MakeErode` (shadow spread) `shadows.ts:93-94`; `MakeShader` + `MakeDisplacementMap` (texture) `canvas/texture.ts:111-112`; backdrop blur through `saveLayer(undefined, rect, blur, undefined, TileMode.Clamp)` `effects.ts:83` |
| Mask / color filters | `MaskFilter.MakeBlur` `effects.ts:58`; `ColorFilter.MakeLuma` (luminance masks) `canvas/masks.ts:66`; `ColorFilter.MakeBlend` `shadows.ts:292-293` |
| Layers, clips, blend modes | `saveLayer` (19) `masks.ts:80-97`, `scene.ts:202,473,490,1203`, `shadows.ts:127-332`; `clipPath`/`clipRRect` with ClipOp Intersect/Difference; all 16 separable and non-separable blend modes plus SrcIn/DstIn/DstOut/Src/Plus/Modulate `canvas/blend.ts:31-61` |
| Pictures | `PictureRecorder` (6) `fills.ts:248,345`; `picture.serialize()` `canvas/text/index.ts:248`; `ck.MakePicture(bytes)` `scene.ts:1303` |
| Images and encoding | `MakeImageFromEncoded` (7) `io/formats/raster/pixels.ts:34`, `raster/adjusted-images.ts:79`; `MakeImage` (raw RGBA, e.g. emoji) `canvas/text/emoji/raster.ts:19`; `encodeToBytes` PNG/JPEG/WEBP `io/formats/raster/render.ts:125,244`; JPEG/WEBP return null in this CanvasKit build and fall back to a browser canvas (`render.ts:247`, `canvas/renderer.ts:843-855`); `readPixels` `render.ts:69,128` |
| Color spaces | `ColorSpace.SRGB` / `DISPLAY_P3` `canvas/renderer/colors.ts:20`; premultiplied document surfaces `colors.ts:27-40`; RGBA_F16 target for P3 on screen `canvas/color-space.ts:63` |
| Surfaces | CPU: `MakeSurface` `io/formats/raster/headless.ts:30`, `raster/region.ts:31`; `MakeRasterDirectSurface` `raster/render.ts:158,200`. GPU: `GetWebGLContext` + `MakeGrContext` + `MakeOnScreenGLSurface` `packages/vue/src/canvas/surface/gl-surface.ts:224,240,250` |
| Outside CanvasKit | Emoji rasterized by the browser's 2D canvas (`OffscreenCanvas`) `canvas/text/emoji/raster.ts:34`; PDF via jsPDF (not Skia) |

## API mapping

skia-safe names verified in rust-skia source at tag `0.158.0` (`skia-safe/src/...`); docs.rs pages follow `https://docs.rs/skia-safe/0.158.0/skia_safe/...` (individual pages not fetched). vello names verified in the linebender/vello repo at tag `sparse-strips-v0.5.0` (vello_cpu 0.5.0 / vello_gpu 0.5.0 / vello_common 0.5.0); vello 0.12.1 is the compute renderer, now under `research/`. tiny-skia per its README (0.12.0).

| API group | CanvasKit usage | skia-safe 0.158.0 | vello (vello_cpu/vello_gpu 0.5.0) | tiny-skia 0.12.0 |
|---|---|---|---|---|
| Paragraph layout, hit testing, line metrics | `paragraph/index.ts:213-352`, `layout/index.ts:328-362` | `textlayout::{FontCollection, ParagraphBuilder, TypefaceFontProvider}`; `Paragraph::{get_rects_for_range, get_glyph_position_at_coordinate, get_line_metrics, get_rects_for_placeholders, visit, extended_visit}` (`modules/paragraph/paragraph.rs`); `TextStyle::{add_font_feature, set_font_arguments, set_half_leading, set_height, set_locale}`; `ParagraphStyle::{set_max_lines, set_ellipsis, set_text_height_behavior, set_text_direction, set_replace_tab_characters, set_apply_rounding_hack}` | Missing. Workaround: `parley` 0.14.0 (shaping/layout) + `glifo` (glyph runs). Behaviour differs from SkParagraph (line height, half leading, ellipsis) | Missing (README "Out of scope: Text rendering") |
| `getShapedLines` | `text/index.ts:120` | Not in C++ Skia; CanvasKit builds it from `ParagraphImpl` lines. Rebuild from `Paragraph::visit`/`extended_visit` + `get_line_metrics` | parley line iteration | — |
| Path booleans | `boolean.ts:55,454` | `pathops::op`, `Path::op`, `OpBuilder` (`pathops.rs:34,102,118`) | Missing. `linesweeper` 0.5.0 or `i_overlay` 9.2.1 (results differ from SkPathOps; segment ordering and curve fitting) | Missing ("Advanced Bézier path operations") |
| Stroke to path | `strokes.ts:155` | `path_utils::fill_path_with_paint` (`core/path_utils.rs`), `StrokeRec` | `kurbo::stroke` 0.13.1 | `Path::stroke` |
| Dash, contour measure | `outlined-dashes.ts:95`, `outline.ts:29` | `PathEffect::dash`, `ContourMeasureIter` (`core/path_effect.rs`, `core/contour_measure.rs`) | `kurbo::dash`, `kurbo::ParamCurveArclen` | `StrokeDash`; no contour measure |
| SVG path string, commands | `stroke-outline.ts:45`, `outlined-dashes.ts:194` | `utils::parse_path` (to/from SVG string), `Path::iter` | `kurbo::BezPath::{to_svg, from_svg}` | — |
| Conics | verbs in `outlined-dashes.ts` | native | No conics (convert to quads) | No conics (README) |
| Linear/radial/sweep gradients | `fills.ts:483-509` | `shaders::linear_gradient`, `radial_gradient`, `sweep_gradient` | peniko gradients (linear, radial, sweep) | linear, radial, sweep (`src/shaders/`) |
| Mesh gradients (`drawVertices`) | `fills.ts:347-352` | `Vertices`, `Canvas::draw_vertices` (`core/vertices.rs`) | Missing (tessellate into paths or CPU image) | Missing |
| Picture shader | `fills.ts:357,398` | `Picture::to_shader` (`core/picture.rs`) | Image paint from a pre-rendered pixmap | `Pattern` from a pixmap |
| SkSL shaders (diamond, noise, adjustments, user GLSL) | `diamond.ts:22`, `noise/render.ts:34`, `adjustments.ts:180`, `compile.ts:157` | `RuntimeEffect::make_for_shader`, `make_shader` (`effects/runtime_effect.rs`); the same SkSL sources carry over | Missing: no custom shader hook. Port each to Rust CPU code producing an image, or a custom wgpu pass outside vello. User GLSL shaders have no path | Missing |
| Custom blenders | `blend.ts:81` | `RuntimeEffect::make_for_blender`, `make_blender` | Missing | Missing |
| Blend modes | `blend.ts:31-61`, `fills.ts:352` (Modulate) | all `BlendMode`s | peniko `Mix`/`Compose`: all 16 separable/non-separable + Porter-Duff + Plus; **no Modulate** | all Skia blend modes |
| Gaussian blur, drop shadow | `effects.ts:32-50`, `shadows.ts:115` | `image_filters::{blur, drop_shadow, drop_shadow_only}` | `FilterPrimitive::{GaussianBlur, DropShadow, DropShadowOnly}` implemented; filters unsupported in multi-threaded vello_cpu (vello_cpu README "Current state") | Missing |
| Dilate/erode, displacement map, shader filter | `shadows.ts:93-94`, `texture.ts:111-112` | `image_filters::{dilate, erode, displacement_map, shader}` | `Morphology`, `DisplacementMap` declared but hit `unimplemented!` (`vello_common/src/filter/mod.rs:106-110`) | Missing |
| Backdrop blur (`saveLayer` with backdrop) | `effects.ts:83` | `canvas::SaveLayerRec::backdrop` | Not verified (`FilterSource::BackgroundImage` declared) | Missing |
| Mask filter blur | `effects.ts:58` | `MaskFilter::blur` (`core/mask_filter.rs`) | Blur filter on a layer | Missing |
| Luma color filter, blend color filter | `masks.ts:66`, `shadows.ts:292` | `luma_color_filter`, `color_filters::blend` (`effects/luma_color_filter.rs`) | Luminance masks: `vello_common/src/mask.rs` (luminance/alpha mask) | `Mask` (alpha/luminance) |
| Layers, clips | `masks.ts`, `scene.ts:473` | `Canvas::save_layer`, `clip_path`, `clip_rrect` | `push_layer`, `push_clip_path` (changed semantics in Unreleased, vello_cpu CHANGELOG) | Mask-based clip only |
| Picture record, serialize, load | `fills.ts:248`, `text/index.ts:248`, `scene.ts:1303` | `PictureRecorder`, `Picture::{serialize, from_data, playback}` | Missing (retain your own display list) | Missing |
| Decode images | `pixels.ts:34` | `Image::from_encoded` (BMP, GIF, ICO, JPEG, PNG, WBMP; WEBP with `webp-decode`) per skia-safe README "Codecs" | `image` crate | PNG only |
| Encode PNG/JPEG/WEBP | `render.ts:125` | `encode_` PNG and JPEG; WEBP with `webp-encode` (`skia-safe/src/encode_/`) | `image`/`png` crates | PNG only |
| Color spaces sRGB/Display P3, F16 | `colors.ts:20`, `color-space.ts:63` | `ColorSpace::new_srgb`, `new_rgb` (P3 gamut), `ColorType::RGBAF16` | peniko color spaces; output color management not verified | No ICC/color spaces (README) |
| GPU surface | `gl-surface.ts:240-250` | Ganesh Metal / Vulkan / GL / D3D, Graphite Metal/Vulkan, experimental wgpu (skia-safe README "Features") | vello_gpu: wgpu or WebGL2, no compute required; vello 0.12.1: compute-capable GPU, experimental | None (CPU only) |
| Color emoji | `emoji/raster.ts:34` (browser) | COLR/sbix/CBDT typefaces through the font manager (FreeType on Linux, CoreText on macOS) | glifo color glyph support not verified | — |
| PDF (jsPDF today) | — | `pdf` module in every prebuilt archive | — | — |

femtovg 0.29.1 (GPU canvas on OpenGL/wgpu) was not mapped in detail: it is a canvas-2D-level API with no path booleans, SkSL or image filter graph, so it shares vello's gaps without vello's CPU path.

## Version and milestone analysis

- **CanvasKit 0.41.1 is Skia main at milestone 149.** The npm release commit is `3c68f3ffd7c9` "Release Canvaskit v0.41.1" (2026-04-07), where `include/core/SkMilestone.h` defines `SK_MILESTONE 149`. 0.41.0 (`cf5c36972b73`, 2026-03-18) was at 148. It was cut from `main`, not from a `chrome/m149` branch, so it sits between m148 and m149 builds. `node_modules/canvaskit-wasm/package.json` and `CHANGELOG.md` confirm 0.41.1. Pairdraw loads `canvaskit-wasm/full` for headless export (`io/formats/raster/headless.ts:21`).
- **rust-skia releases and milestones** (GitHub releases):

| skia-safe | Date | Skia milestone |
|---|---|---|
| 0.97.0 / 0.97.2 | 2026-04-30 / 05-26 | m148 |
| 0.99.0 | 2026-06-19 | m150 (m149 was merged on the way; there is no m149 release) |
| 0.153.2 / 0.153.3 | 2026-09 | m153 |
| 0.156.0 | 2026-10-26 | m156 |
| 0.157.0 | 2026-11-03 | m157 |
| **0.158.0** | 2026-11-25 | **m158** (latest; also cut 7.5 MB from `textlayout` binaries) |

- **SkPicture compatibility.** Skia reads only pictures whose version lies in `[kMin_Version, kCurrent_Version]` (comment and enum in `src/core/SkPicturePriv.h`). At CanvasKit's commit `kCurrent_Version = kWorkingColorSpaceOutput (109)`, `kMin_Version = 82`. On `chrome/m158`, `kCurrent_Version = kRuntimeImageFilterRestrictedOutput (110)`, min still 82. So skia-safe 0.158.0 **should accept** version-109 pictures from CanvasKit 0.41.1 (inferred from the version gate; not tested). Version acceptance is not a guarantee of identical playback: Skia makes no stability promise beyond that range, and images serialize as null by default unless `SkSerialProcs::fImageProc` is set (`include/core/SkPicture.h:188-190` at m158). How typefaces are embedded with default procs was not verified.
- **Are serialized text pictures persisted? No.** `SceneNode.textPicture` (`packages/scene-graph/src/types.ts:1317`) is a derived cache:
  - built by `buildTextPicture` (`packages/core/src/canvas/text/index.ts:219-251`) and invalidated on text edits (`packages/scene-graph/src/text/picture.ts:33-34`) and font changes (`canvas/renderer/fonts.ts:92`);
  - excluded from edit tracking (`scene-graph/src/source-metadata.ts:4`), from collab sync (`src/app/collab/node-codec.ts:23,94`), from library snapshots (`core/src/library/snapshot.ts:19`) and from draw.io (`io/formats/drawio/edges.ts:323`);
  - not written by the `.fig`, `.pen` or kiwi packages (no occurrence in `packages/fig/src`, `packages/kiwi/src`, `packages/pen/src`);
  - **the one cross-process carrier is the Pairdraw clipboard HTML**, which embeds it in Base64 (`core/src/clipboard/pairdraw.ts:284-286`, read back at `:229`). It is only drawn as a last resort when fonts are `exhausted` (`canvas/scene.ts:1301-1309`).

  Conclusion: the Rust app does not need to read CanvasKit pictures. It should drop `textPicture` from pasted clipboard data and rebuild text from the node's fields, so picture byte compatibility does not constrain the version choice.

## Pixel parity expectations

What runs where today:
- PNG export renders on CanvasKit **CPU raster** surfaces (`MakeSurface`/`MakeRasterDirectSurface`, `raster/headless.ts:30`, `raster/render.ts:158`), in WASM. The screen uses WebGL Ganesh. So the parity baseline is CPU-to-CPU: skia-safe raster surfaces (`surfaces::raster`) against CanvasKit raster surfaces. GPU output is not a parity target (Ganesh GPU and CPU differ in AA and blur).
- JPEG/WEBP exports from CanvasKit are encoded by the browser's canvas, not Skia (`render.ts:247`), and the CLI has no fallback (`renderer.ts:850`). **Compare PNG only.**

Known sources of difference:
1. **Milestone gap** (m149 main vs m158): 9 milestones of raster pipeline, gradient, blur and image-filter changes. Expect sub-unit (±1) differences on AA edges and gradients, and possibly larger ones in blurs if the blur implementation changed (not verified). Measuring 0.99.0 (m150) alongside 0.158.0 separates "milestone drift" from "port bugs".
2. **Glyph rasterizer**: CanvasKit = FreeType (bundled in the WASM). skia-safe = CoreText on macOS, DirectWrite on Windows, FreeType only on Linux (`platform/*.rs` above). Text parity is only meaningful on `x86_64-unknown-linux-gnu`, and even then the FreeType version and hinting/edging defaults may differ from CanvasKit's (not verified). Use the `ftembed` prebuilt or a pinned system FreeType so CI is reproducible.
3. **CPU architecture / SIMD**: WASM vs native NEON/AVX may pick different lowp/highp raster pipeline stages and round differently (not verified; expect ±1).
4. **Emoji**: today rasterized by the browser's platform emoji font into 160 px images (`emoji/raster.ts:6,34`). The Rust app must choose an emoji font and draw it itself, so emoji will never match exactly. Exclude them from strict comparisons or keep a separate fixture class.
5. **Color management**: both sides use Skia color spaces; P3 documents should match if the same surface `ColorSpace` and premultiplied alpha are used (`colors.ts:27-40`). Not verified.

Proposed tolerance (a starting point to calibrate with a spike, not a measured number):
- **Shapes, fills, gradients, strokes, booleans, images (non-text fixtures, Linux):** per-channel |Δ| ≤ 2 on 8-bit RGBA for ≥ 99.9 % of pixels, and no pixel with |Δ| > 32.
- **Blurs, shadows, filters, noise:** per-channel |Δ| ≤ 4 for ≥ 99.5 %, no pixel > 48.
- **Text (Linux only, same font files):** per-channel |Δ| ≤ 8 for ≥ 99 % of pixels, plus an exact-match check on layout geometry (line boxes, glyph positions from `get_line_metrics`/`visit`). Geometry catches real layout regressions that pixel tolerances hide.
- **Emoji:** excluded, or compared by bounding box only.
- Fail when the differing-pixel ratio exceeds the bound, and report the max Δ and a diff image.

Calibrate first: render about 30 fixture documents with CanvasKit, skia-safe 0.99.0 and skia-safe 0.158.0 on Linux, then set the bounds just above the 0.158.0 baseline noise.

## Practicalities (skia-safe)

- **Prebuilt binaries** come from `rust-skia/skia-binaries`, downloaded by `skia-bindings` `build.rs` with `curl` (README "Platform Support"). Release `0.158.0` has archives for all three targets with the needed feature set:
  - `aarch64-apple-darwin-ganesh-jpegd-jpege-metal-pdf-svg-textlayout-webpd-webpe` (15.7 MB compressed)
  - `x86_64-pc-windows-msvc-ganesh-jpegd-jpege-pdf-svg-textlayout-vulkan-webpd-webpe` (22.3 MB)
  - `x86_64-unknown-linux-gnu-ganesh-jpegd-jpege-pdf-svg-textlayout-vulkan-webpd-webpe` (19.0 MB)

  Only listed combinations are prebuilt. Adding `gl` or `d3d` to the Windows set, or `ftembed` to the Linux set together with Vulkan, may fall back to a source build. Pick the features to match an archive name exactly.
- **Platform floors:** Linux binaries need glibc ≥ 2.31 and GLIBCXX_3.4.28. The aarch64 Windows binaries need VS 2026 (README). Whether the x86_64 Windows binaries also need it was not verified.
- **Source build** (`FORCE_SKIA_BUILD=1`) needs LLVM/Clang, Python and Ninja (README "Building"). Build time and the size of the final binary were not measured. The archives above (13-24 MB compressed static libs) are an upper bound on what gets linked before dead-code stripping. The `wgpu` feature has no prebuilt binaries and needs network access to build (skia-safe README).
- **Text:** `textlayout` embeds filtered ICU data; `embed-icudtl` (default) avoids shipping `icudtl.dat` on Windows (skia-safe README).
- **Threads:** reference-counted Skia objects are `!Send` unless wrapped with `Sendable` at refcount 1 (skia-safe README "Multithreading"). This matters for background export and tiling.
- **Toolchain:** the workspace pins Rust 1.99.1 (`rust/rust-toolchain.toml`). No skia-safe MSRV conflict was found (not verified against its `rust-version`).

## vello status (for the record)

- Versions: `vello` 0.12.1 (2026-12-07) is the **compute renderer**, which the README now calls "experimental" and has moved under `research/`. `vello_cpu` 0.5.0 and `vello_gpu` 0.5.0 (Sparse Strips) are the user-facing renderers; the README calls vello_cpu "currently overall more mature". `vello_hybrid` 0.2.0 (2026-08) was its predecessor name.
- Gaps for Pairdraw:
  - no SkSL or custom shaders and no custom blenders;
  - no path booleans, no text layout, no picture serialization, no conics, no Modulate blend;
  - filters: only Flood, GaussianBlur, DropShadow(Only) and Offset are implemented; the rest `unimplemented!` (`vello_common/src/filter/mod.rs:106-110`);
  - "Complex filter graphs ... will panic. In multi-threaded mode, even simple filters are currently unsupported" (vello_cpu README);
  - clip semantics changed again after 0.5.0 (vello_cpu CHANGELOG, Unreleased).
- GPU: vello_gpu runs on wgpu or WebGL2 without compute shaders; the compute renderer needs compute-capable GPUs.
- Verdict for vello: a strong future option for a pure-Rust stack, but today it would mean rewriting several thousand lines of effects and still not matching Skia's pixels.

## Semantic traps for the port

1. **Text rasterizer differs per OS** (CoreText/DirectWrite vs FreeType). Screen text on macOS will look different from today's app. That may be welcome, but it breaks parity screenshots on macOS. Decide whether macOS must keep FreeType-look text.
2. **Font manager:** CanvasKit has no system fonts; Pairdraw registers all faces into a `TypefaceFontProvider` (`renderer/fonts.ts:109-176`). In skia-safe, `FontMgr::new()` is the system font manager. Use `TypefaceFontProvider` + `FontCollection::set_default_font_manager` with an empty or custom manager so system fonts never leak into fallback (`FontMgr::custom_empty()` returns `None` on non-FreeType platforms, `core/font_mgr.rs:169-174`).
3. **`getShapedLines` and `Path.toCmds`** are CanvasKit-only JS helpers. Their exact output (runs, glyph offsets, conic handling) must be re-derived from `Paragraph::visit` and `Path::iter`.
4. **Path immutability:** CanvasKit 0.41 made `Path` immutable with `PathBuilder` (CHANGELOG 0.41.0), and skia-safe at m158 has the same split (`core/path_builder.rs`). The port maps 1:1, but `PathOp` results can be `None`, just as `MakeFromOp` can return null.
5. **SkSL dialect drift** between m149 and m158 can reject the translated user GLSL (`shaders/translate.ts`, `shaders/compile.ts:157`). Re-run the shader translation tests against m158.
6. **Picture bytes** must not be read across versions; drop `textPicture` on paste (see above).
7. **Encoding:** skia-safe encodes JPEG/WEBP natively, so Rust JPEG/WEBP output will differ from today's browser-encoded files. Expected, but do not include them in parity.
8. **Emoji** move from the browser's 2D canvas to a Skia color font. Figma-matching baseline offsets (`emoji/raster.ts:6-14`) need re-measuring.
9. **Threading:** Skia handles are `!Send`. Export workers need their own surfaces and fonts per thread.
10. **P3 on screen:** today it depends on WebGL F16 support (`color-space.ts:63`). Natively it becomes a Metal/Vulkan swapchain color-space choice.

## Open questions for the owner

1. Is **Linux-only text parity** acceptable (CI on Linux), given that macOS/Windows skia-safe rasterizes glyphs with the OS rasterizer? The alternative is a custom FreeType source build on macOS, which is not verified to be possible and gives up prebuilt binaries.
2. Pin the **latest milestone (0.158.0)** and accept small drift, or pin **0.99.0 (m150)** for the closest parity with CanvasKit during the port and upgrade later? Recommendation: 0.158.0, with 0.99.0 used only in the calibration spike.
3. Are **emoji** excluded from parity checks?
4. Is the proposed tolerance (≤2 shapes, ≤4 effects, ≤8 text, set from a calibration spike) the right shape, or does the owner want a single number?
5. GPU backend on Windows: **Vulkan** (prebuilt with svg + textlayout + webp) or D3D (the d3d archives include svg + textlayout but no webp)?

## Sources

- Pairdraw code (worktree `rust/rewrite`): paths cited inline; `node_modules/canvaskit-wasm/package.json` and `CHANGELOG.md` (0.41.1, 0.41.0 Path immutability).
- Skia: commit `3c68f3ffd7c9bc781494cdb85e718ff1e6f49d84` (Release CanvasKit v0.41.1) and `cf5c36972b73…` (v0.41.0), `include/core/SkMilestone.h`; `src/core/SkPicturePriv.h` at that commit and at `chrome/m148`, `chrome/m150` and `chrome/m158`; `include/core/SkPicture.h` and `include/core/SkSerialProcs.h` at `chrome/m158` — https://github.com/google/skia
- rust-skia releases 0.91.0–0.158.0: https://github.com/rust-skia/rust-skia/releases ; README and `skia-safe/README.md` at tag 0.158.0; source at tag 0.158.0: `skia-safe/src/{pathops.rs, core/font_mgr.rs, core/path_utils.rs, core/picture.rs, effects/image_filters.rs, effects/runtime_effect.rs, modules/paragraph/*.rs, encode_/*}`, `skia-bindings/build_support/platform/{macos,windows,linux}.rs`
- skia-binaries 0.158.0 assets: https://github.com/rust-skia/skia-binaries/releases/tag/0.158.0
- docs.rs: https://docs.rs/skia-safe/0.158.0/skia_safe/ (module paths as above; individual pages not fetched)
- crates.io API (versions as of 2026-12-09): skia-safe 0.158.0, vello 0.12.1, vello_cpu 0.5.0, vello_gpu 0.5.0, vello_hybrid 0.2.0, tiny-skia 0.12.0, femtovg 0.29.1, parley 0.14.0, kurbo 0.13.1, linesweeper 0.5.0, i_overlay 9.2.1, peniko 0.6.1
- linebender/vello: README, `vello_cpu/README.md`, `vello_cpu/CHANGELOG.md`, `vello_common/src/filter_effects.rs`, `vello_common/src/filter/mod.rs` at `sparse-strips-v0.5.0` — https://github.com/linebender/vello
- linebender/peniko `peniko/src/blend.rs` — https://github.com/linebender/peniko
- linebender/tiny-skia README ("Out of scope"), `src/shaders/` — https://github.com/linebender/tiny-skia

DONE
