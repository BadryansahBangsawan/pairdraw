# Text shaping, layout and fonts for the Rust rewrite

## Question

Which crates should the Rust app use for text: shaping, paragraph layout, hit testing, font loading (bundled, web, system, WOFF2), variable-font instancing, glyph outlines, and color emoji? Which choice keeps the line breaks, glyph positions and pixels that CanvasKit 0.41.1 gives today? `rust/research/renderer.md` already picks skia-safe and flags the main trap: CanvasKit shapes and rasterizes every font with FreeType + HarfBuzz from font bytes, while stock rust-skia uses CoreText on macOS and DirectWrite on Windows.

## Verdict

**Use Skia's own text stack (SkParagraph through skia-safe `textlayout`) on a FreeType font manager on every OS.** Use the fontations crates for the jobs harfbuzzjs does today. Pin these versions:

| Need | Crate | Version | Notes |
|---|---|---|---|
| Paragraph layout, hit testing, drawing | `skia-safe` features `textlayout`, `freetype-alongside-native`, `freetype-woff2` (plus `embed-freetype` for Linux) | **git `rust-skia/rust-skia` at `c3c2677c` or later on master, until the release after 0.158.0 ships it** | `freetype-alongside-native` was merged on 2026-11-29, after 0.158.0 (2026-11-25). No prebuilt binaries, so macOS and Windows build Skia from source |
| Typeface creation | `FontMgr::custom_empty()` (FreeType) → `TypefaceFontProvider` → `FontCollection::set_default_font_manager` | same | Same pipeline as CanvasKit. Never `FontMgr::new()` for document text |
| Shaping and outlines outside paragraphs (text on a path, icons, coverage, measurement fallback) | `harfrust` + `skrifa` + `read-fonts` | `=0.16.2`, `=0.50.0`, `=0.47.0` (parley 0.14.0 pins the same set) | harfrust says it matches HarfBuzz 15.2.0; harfbuzzjs 1.6.4 is HarfBuzz 15.0.0 |
| Static instance of a variable font (PDF) | thin own `-sys` crate compiling HarfBuzz **15.0.0** `hb-subset` (C++) | HarfBuzz 15.0.0 | Same C code as `harfbuzz-subset.wasm` today. No Rust crate binds `hb_subset_input_pin_axis_location` safely, and `skera` has no instancer |
| WOFF2 → sfnt | `wuff` | `=0.2.10` | Pure Rust port of Google's woff2. Its README says the output is byte-identical to Google's decoder across google/fonts |
| System font catalog | `fontique` + `read-fonts` (already in `desktop/src/fonts`) | keep `0.11`/`0.41` while porting, then move to `0.14.0`/`0.47.0` | Keep handing **bytes** to the FreeType manager, as the desktop does now |
| Web fonts | own small client on `reqwest`, reimplementing the four `unifont` providers | — | `unifont` is JS only. Port its endpoints and request rules |

**Confidence:** high that SkParagraph on FreeType is the only option that can reproduce CanvasKit's line breaks and glyph positions; parley and cosmic-text cannot (table below). Medium that FreeType-on-macOS builds and behaves as the issue reports: a maintainer and the PR author both tested it, but I did not build it. Medium on exact geometry parity, because CanvasKit is Skia m149 and skia-safe would be m158, so SkParagraph, HarfBuzz, ICU and FreeType all moved between them.

## Evidence

### 1. FreeType + HarfBuzz on macOS and Windows with skia-safe

**What CanvasKit does today**
- Every typeface comes from bytes through FreeType. `_MakeTypefaceFromData` calls `SkTypeface_FreeType::MakeFromStream` (`modules/canvaskit/canvaskit_bindings.cpp:3016-3021` at `chrome/m149`). `TypefaceFontProvider._registerFont` registers that typeface (`paragraph_bindings.cpp:765-771`).
- Pairdraw registers every face in one `TypefaceFontProvider` and builds paragraphs from a shared `FontCollection` with `setDefaultFontManager(provider)` and `enableFontFallback()` (`packages/core/src/text/font/collection.ts:42-47`). Plain `ck.Font`s for labels use `Typeface.MakeFreeTypeFaceFromData` (`packages/core/src/canvas/renderer/fonts.ts:120,155`).
- System fonts reach CanvasKit as bytes too. The desktop's `load_system_font` returns a standalone sfnt read through fontique (`desktop/src/fonts/mod.rs:67-103`).

**Stock rust-skia 0.158.0 cannot do this on macOS or Windows**
- `uses_freetype()` returns `false` on macOS (`skia-bindings/build_support/platform/macos.rs:11-13`) and on both Windows variants (`windows.rs:8-10,82-84`). It returns `true` on Linux (`linux.rs:9-11`).
- With `false`, `skia_use_freetype=false` goes to GN (`build_support/skia/config.rs:210-232`). `embed-freetype` and `freetype-woff2` are dropped as redundant (`build_support/platform.rs:28-40`). `FontMgr::custom_empty()` then returns `None` (`skia-safe/src/core/font_mgr.rs:169-174`; C side `skia-bindings/src/bindings.cpp:2647-2653`).
- `SKIA_GN_ARGS` cannot override it. It is appended after rust-skia's own arguments (`config.rs:342-344`), and rust-skia's comment says GN rejects duplicate arguments (`config.rs:155-158`).
- Skia itself allows FreeType anywhere: `skia_use_freetype = is_android || is_linux || is_canvaskit` is only a default, and `skia_enable_fontmgr_custom_empty = skia_use_freetype && !is_canvaskit` (`gn/skia.gni:62,173` at `chrome/m158`).

**The fix exists on rust-skia master: feature `freetype-alongside-native`**
- Issue #1380 (opened 2026-11-22) states Pairdraw's exact use case: identical text to CanvasKit and Linux, with all fonts loaded through `FontMgr::custom_empty()`.
- PR #1388, merged 2026-11-29 as `c3c2677cb236ce57e5c587fee4544de48d9107c4`, builds and embeds FreeType next to CoreText or DirectWrite. `FontMgr::custom_empty()` then returns a FreeType manager, and `FontMgr::new()` stays native.
- The PR author tested on macOS 26.6 arm64. The maintainer reran the tests on `x86_64-pc-windows-msvc` and they passed. CI jobs `macos-freetype-alongside-native` and `windows-freetype-alongside-native` were added.
- The `skia-safe/README.md` section on master says no prebuilt binary includes the feature, so Skia builds from source. With `embed-freetype,freetype-woff2,freetype-alongside-native` you get FreeType with WOFF2 on every platform.
- It is **not in a release yet**. The newest release is 0.158.0 (2026-11-25), and the Milestone 159 PR (#1389) is still open.

**Shaping goes through HarfBuzz on every platform, but advances come from the scaler**
- `textlayout` always builds with `skia_use_harfbuzz=true` and ICU (`config.rs:188-201`).
- SkShaper's HarfBuzz font uses Skia's own glyph-advance callbacks, which call `SkFont::getWidths` (`modules/skshaper/src/SkShaper_harfbuzz.cpp:129-161,225-227,349`). So advances come from the typeface's scaler: CoreText, DirectWrite or FreeType. That is why a CoreText typeface can move line breaks, as #1380 reports ("Glyph advances from CoreText and from FreeType differ slightly").
- SkParagraph's defaults are the same in both builds: `kAntiAlias` edging, subpixel on, `kSlight` hinting (`modules/skparagraph/include/TextStyle.h:317-319`); `applyRoundingHack = true` (`ParagraphStyle.h:164`).

**What we lose**
- *System font fallback:* nothing compared with today. `TypefaceFontProvider::onMatchFamilyStyleCharacter` always returns `nullptr` (`modules/skparagraph/include/TypefaceFontProvider.h:50-54`). So `enableFontFallback()` with only a provider never reaches OS fonts. CanvasKit has no system fallback at all; Pairdraw's per-script family lists do all the fallback (`text/fallbacks.ts:12-30`, `canvas/text/paragraph/index.ts:307-319`). If the Rust app does not add `FontMgr::new()` to the collection, behaviour stays the same.
- *Native look:* CoreText-rendered glyphs (Apple's stem darkening and smoothing) and automatic optical size and `trak` for Apple system fonts. I did not verify that CoreText typefaces in Skia apply these; label it a hypothesis. On macOS the current app draws with FreeType inside WKWebView anyway, so FreeType keeps today's look.
- *Fonts FreeType cannot draw:* the desktop already reports AAT- or bitmap-only families as unsupported (`desktop/src/fonts/mod.rs:68-75`).

### 2. Paragraph engines compared

Sources: skia-safe 0.158.0 `skia-safe/src/modules/paragraph/{paragraph.rs,text_style.rs,typeface_font_provider.rs}`; parley `v0.14.0` source (`parley/src/style/mod.rs`, `layout/{alignment.rs,layout.rs,cluster.rs,style_metrics.rs}`, `editing/{cursor.rs,selection.rs}`, `fontique/src/collection/mod.rs`); cosmic-text `0.19.0` source (`src/{attrs.rs,layout.rs,buffer.rs,swash.rs}`, `Cargo.toml`). docs.rs pages for the same versions: https://docs.rs/skia-safe/0.158.0, https://docs.rs/parley/0.14.0, https://docs.rs/cosmic-text/0.19.0.

| Pairdraw use (where) | skia-safe 0.158 `textlayout` | parley 0.14.0 | cosmic-text 0.19.0 |
|---|---|---|---|
| fontFeatures (`paragraph/index.ts:94-102`) | `TextStyle::add_font_feature` | `StyleProperty::FontFeatures` | `Attrs::font_features` |
| fontVariations incl. explicit `opsz` (`paragraph/index.ts:80-92`, `canvas/text/font-families.ts:34`) | `TextStyle::set_font_arguments` | `StyleProperty::FontVariations` | Only `wght`, applied at raster time (`src/swash.rs:30-40`); no arbitrary axes |
| `heightMultiplier` = `height` + `heightOverride` (CanvasKit sets both, `paragraph_bindings.cpp:175-177`) | `set_height`, `set_height_override` | `LineHeight::FontSizeRelative`; different model | Buffer-wide `Metrics::line_height` |
| halfLeading on and off (`paragraph/index.ts:229`, `collection.ts:22-25`) | `set_half_leading` | Always CSS half-leading (`layout/style_metrics.rs:196-207`); no non-half-leading mode | No |
| TextHeightBehavior for leading trim (`paragraph/index.ts:104-129`) | `ParagraphStyle::set_text_height_behavior` | No | No |
| maxLines + ellipsis (`paragraph/index.ts:53-61`) | `set_max_lines`, `set_ellipsis`, `did_exceed_max_lines` | No (no `ellips`/`max_lines` in source) | `Ellipsize` with line limit (`src/layout.rs:173-190`) |
| Justify (`paragraph/index.ts:73-74`) | `TextAlign::Justify` | `Alignment::Justify` | `Align::Justified` |
| RTL and bidi (`paragraph/index.ts:352`) | `TextDirection::RTL`, ICU bidi | yes | yes (`unicode-bidi`) |
| getRectsForRange Tight/Max (`canvas/text/layout/lines.ts:98-102`, `text/editor.ts:470`) | `get_rects_for_range` | `Selection::geometry` (different box rules) | `LayoutRun::highlight` (spans only) |
| getGlyphPositionAtCoordinate (`layout/index.ts:328-345`, `editor.ts:76`) | `get_glyph_position_at_coordinate` | `Cursor::from_point` | `Buffer::hit` |
| getShapedLines (`canvas/text/placed.ts:463-509`, `labels/paragraph-cache.ts:95`) | Rebuild from `visit` + `get_line_metrics`, as CanvasKit's `GetShapedLines` does (`paragraph_bindings.cpp:414-500`) | Line/run/glyph iteration | Layout runs |
| Caret rect | Pairdraw computes it itself (`layout/index.ts:383`) | `Cursor::geometry` | `cursor_position` |
| Placeholders (first-line indent, `paragraph/index.ts:288-290`) | `add_placeholder`, `get_rects_for_placeholders` | `InlineBox`, plus `set_text_indent` | No |
| Per-run family lists for script fallback (`font-families.ts:136`) | `TextStyle::set_font_families` per run, as today | fontique `set_fallbacks` per script/locale (a different model) | fontdb fallback lists |
| Line breaking | ICU4C (SkUnicode ICU, as CanvasKit, `paragraph_bindings.cpp:54-58`) | ICU4X `icu_segmenter` 2.4 | `unicode-linebreak` 0.1.5 |
| Shaper | HarfBuzz C, advances from Skia scaler | harfrust 0.16.1 | harfrust 0.5.0 |
| Text on a path | none; Pairdraw does it (`text/path/*.ts`) | none | none |
| Decorations | Pairdraw draws its own (`canvas/text/decorations.ts`), from `post`/`OS/2` metrics (`text/font/glyphs.ts:154-193`) | has its own, unused | has its own, unused |

**Which gives identical line breaks and glyph positions to CanvasKit?** Only SkParagraph. It is the same C++ (`ParagraphImpl`, `OneLineShaper`, `TextWrapper`), the same HarfBuzz C, the same ICU4C breaker and the same FreeType advances. What remains is the milestone gap (m149 → m158), covered under traps. parley would need its own line-height model, leading trim, ellipsis and a ported SkParagraph rect algorithm, and it breaks lines with ICU4X instead of ICU4C. cosmic-text also lacks variable axes and placeholders.

### 3. HarfBuzz uses (harfbuzzjs 1.6.4 = HarfBuzz 15.0.0, per the v1.6.4 release notes)

| Use (Pairdraw) | Rust option | Output preserved? |
|---|---|---|
| Glyph IDs, advances, shaping for outlines, text on a path, emoji glyphs, Material Symbols ligatures (`text/font/glyphs.ts:233-353`, `icons/material-symbols/font.ts:82-104`, `text/font/harfbuzz.ts:297-317`) | `harfrust =0.16.2` (says it matches HarfBuzz 15.2.0; its HARFBUZZ.md lists known gaps, and malformed fonts error where HarfBuzz falls back) | Expected identical glyph IDs and unscaled positions for well-formed fonts. Prove it with recorded cases: harfbuzzjs shapes with HarfBuzz's own OT font funcs (no Skia scaler), and harfrust also reads `hmtx`/`HVAR` |
| Glyph outlines at a variable instance (`harfbuzz.ts:224-268`) | `skrifa =0.50.0` `OutlineGlyphCollection` with `Location` | Expected the same points in font units (glyf quadratic, CFF cubic); compare command streams. Not verified |
| Line metrics, decoration metrics, GSUB feature tags, axes (`glyphs.ts:112-193`, `text/font/features.ts:9-27`, `text/font/variation.ts`) | `read-fonts =0.47.0` | Byte reads, so exact |
| Fallback measurer without a renderer: cmap + hmtx sum, no shaping (`glyphs.ts:128-152`) | `read-fonts` | Exact (same arithmetic) |
| Static instancing for PDF (`text/font/instance.ts:38-69`, called from `io/formats/pdf/fonts.ts:193`) | Own FFI to HarfBuzz 15.0.0 `hb-subset`: `hb_subset_input_keep_everything`, `pin_all_axes_to_default`, `pin_axis_location`, `hb_subset_or_fail` | Same C code, so expected byte-identical; verify. Other options lose that: `hb-subset 0.3.0` (2023, no safe axis pin); `harfbuzz-sys 0.8.0` (bundled build compiles only `harfbuzz.cc`, no subset); `skera 0.10.0` (fontations subsetter, no axis pinning found); `allsorts 0.17.0` (instances variable fonts, different bytes); `klippa 0.2.6` on crates.io is an unrelated project |
| Subsetting for PDF | jsPDF subsets today. If the Rust PDF uses Skia's PDF backend, Skia subsets with HarfBuzz itself (`skia_pdf_subset_harfbuzz=yes`, `config.rs:194`) | Different PDF bytes from jsPDF in any case (a PDF topic, not text) |

`rustybuzz 0.20.1` (last release 2024-11-12) is superseded by harfrust.

### 4. WOFF2 (`text/font/woff2.ts:13-17`, `woff2-encoder@2.0.0`)

- **`wuff 0.2.10`** (2026-11-05): pure Rust, a hand port of google/woff2. The README says it is byte-identical to Google's library on every font in google/fonts. It also decodes WOFF1. Recommended.
- `woofwoof 1.0.2`: wraps Google's C++ woff2 with Rust brotli. Byte-identical by construction, but needs C++.
- `woff2-patched 0.4.0`: pure Rust, older, no identity claim.
- `woff 0.6.4`: CLI-oriented C bindings.
- Skia `freetype-woff2` lets FreeType open WOFF2 directly (#1384 fixed its link on m158.3). HarfBuzz-side code and table readers still need sfnt, so decode once with `wuff`, as `sfntFont` does today.

### 5. Emoji

- **Today:**
  - The browser's 2D canvas draws the platform emoji font into 160 px images, with the baseline at 0.8775 measured against Figma's Apple images (`canvas/text/emoji/raster.ts:6-42`).
  - Without a browser (headless), Noto Color Emoji is drawn through CanvasKit/FreeType (`raster.ts:48-86`, `canvas/text/emoji/index.ts:36-39`).
  - Layout uses the bundled `Pairdraw Emoji Metrics` font, every emoji 1 em wide (`text/emoji.ts:3-11`, `text/font/bundled.ts:24`).
- **Skia FreeType backend at m158:**
  - It supports COLRv0 and COLRv1 (`src/ports/SkFontHost_FreeType.cpp:95-106,488,1230-1271`), CPAL palettes (`:349-365`), and bitmap strikes through `FT_LOAD_COLOR` and `chooseBitmapStrike` (`:900,1060-1068`). Those strikes cover CBDT and sbix.
  - FreeType's sbix with Apple Color Emoji (a `.ttc`) through Skia: not verified.
  - CoreText typefaces handle sbix natively, but the verdict avoids CoreText.
- **Parity options:**
  1. *macOS:* load Apple Color Emoji's bytes through fontique (as the desktop already loads system faces) into the FreeType manager, then rasterize the 160 px image with SkParagraph. sbix is PNG strikes, so the 160 px image should come from the same bitmaps. Expect near-identical results, but re-measure the baseline constant.
  2. *Everywhere else, and headless:* keep today's Noto Color Emoji path, which is already CanvasKit/FreeType and ports one-to-one.
  3. *Windows:* Segoe UI Emoji is COLR. FreeType draws it, but browser canvas output used DirectWrite. Expect visible differences.
- Keep emoji fixtures out of strict pixel comparisons, as renderer.md says.

### 6. Web and system fonts

- **Web fonts:**
  - `unifont 1.0.3` (JS) is configured with `apiBase: false` and the host's fetch (`text/web-font/providers.ts:39-48`).
  - Its endpoints, from `dist/index.mjs`: Google `fonts.googleapis.com/css2` plus the `fonts.google.com/metadata/{fonts,icons}` catalogs; Fontsource `api.fontsource.org/v1` + `cdn.jsdelivr.net/fontsource/fonts/`; Bunny `fonts.bunny.net`; Fontshare `api.fontshare.com/v2`.
  - The Rust app needs a small client: HTTP with `reqwest`, `@font-face` parsing with `cssparser`, the format preference order kept from `web-font/resolver.ts:97,283,478` and `web-font/assets.ts:117`, then `wuff` → bytes → FreeType typeface. Keep the offline test rule (`tests/helpers/fonts/offline.ts`).
- **System fonts:** reuse `desktop/src/fonts` (fontique catalog, named-instance choice, `sfnt::standalone_face`) in-process instead of over Tauri IPC. Feed the bytes to `FontMgr::custom_empty().new_from_data`, never to `FontMgr::new()`, so system fonts draw with FreeType like everything else.
- **Bundled fonts:** InterVariable, InterVariable-Italic, Noto Naskh Arabic and Pairdraw Emoji Metrics (`text/font/bundled.ts:17-25`). Embed them with `include_bytes!`.

## Semantic traps for the port

1. **Font manager:** typefaces from `FontMgr::new()` or `Typeface::make_from_data` on the default manager are CoreText or DirectWrite on macOS and Windows. Advances then change and lines re-wrap (#1380). Every document typeface must come from `FontMgr::custom_empty()`. A build that falls back to `None` must fail loudly, not silently use native.
2. **Milestone gap:** CanvasKit 0.41.1 is Skia main at m149 (`renderer.md` line 74). `freetype-alongside-native` exists only after 0.158.0 (m158). SkParagraph, bundled HarfBuzz, ICU4C and FreeType versions differ between them (exact versions not verified). Recorded geometry may move by sub-pixel amounts or change breaks at the edges. A Linux build of an older skia-safe (FreeType is native there) can split "milestone drift" from "port bug".
3. **UTF-8 vs UTF-16 indices:**
   - Pairdraw text indices are UTF-16.
   - `getRectsForRange` and `getGlyphPositionAtCoordinate` take and return UTF-16 indices in CanvasKit.
   - `getShapedLines` run offsets are UTF-8 bytes, from `visit` `utf8Starts` (`paragraph_bindings.cpp:440-500`), converted by `utf16IndicesByUtf8` (`canvas/text/placed.ts:496`, `canvas/text/utf8.ts:17-20`).
   - Check each skia-safe method's index unit. `get_line_number_at` and `get_line_number_at_utf16_offset` both exist (`paragraph.rs:311,326`).
4. **`heightMultiplier` means `height` + `heightOverride=true`** in CanvasKit (`paragraph_bindings.cpp:129-133,175-180`). Forgetting the override changes every line box.
5. **Half leading splits the collection cache:** Pairdraw keeps one `FontCollection` per half-leading value, because SkParagraph's cache key ignores it (`collection.ts:22-25`). Port that, or line metrics leak between paragraphs.
6. **Missing faces:** Pairdraw asks for the loaded face, never a synthesized bold or italic (`paragraph/index.ts:131-149`). FreeType manager matching must stay the same.
7. **Optical size** is set explicitly from the font size (`font-families.ts:34`, `opticalSizeFromFontSize`). FreeType applies no automatic `opsz`. If any CoreText typeface slipped in, it might (not verified).
8. **Two shapers today:**
   - CanvasKit's HarfBuzz (inside paragraphs, advances from the FreeType scaler) and harfbuzzjs 15.0.0 (HarfBuzz's own font funcs) both run.
   - `placed.ts` draws CanvasKit glyph IDs with harfbuzzjs outlines.
   - Keep the split: Skia for paragraphs, harfrust/skrifa where harfbuzzjs is used. Do not switch path text or icons to SkShaper, or their advances change.
9. **Blocks:** one paragraph per text block (lists, paragraph spacing). Index and y remapping happen in `TextLayout` (`canvas/text/layout/index.ts:303-370`), and list markers use glyph 48's advance per extra digit (`canvas/text/layout/build.ts:38-44,338-344`). This is Pairdraw logic to port 1:1, not engine behaviour.
10. **Fallback measurer** sums unshaped `hmtx` advances and ceils (`glyphs.ts:128-152`). Keep the bug-compatible arithmetic.
11. **Emoji baseline constant** 0.8775 and the 160 px image size (`emoji/raster.ts:6-14`) were tuned against the browser's canvas. A FreeType sbix render needs re-measuring.
12. **WOFF1:** `sfntFont` only converts WOFF2 (`woff2.ts:13-17`), so WOFF1 reaches CanvasKit and FreeType as-is. HarfBuzz paths then see WOFF1 bytes and fail. Decide whether `wuff`'s WOFF1 decode is a behaviour change to keep out.
13. **GPU vs CPU text:** Ganesh draws glyphs through atlases and distance fields. Compare text pixels on CPU raster surfaces on both sides, as exports do (`io/formats/raster/headless.ts`).
14. **Text gamma and contrast** are compile-time Skia defines. Whether CanvasKit's WASM build and rust-skia's builds use the same values: not verified. Measure it in the calibration spike.

## How to test text parity

1. **Corpus:**
   - Scripts: Latin, Arabic, Hebrew, Thai, Devanagari, CJK SC/TC/JP/KR, mixed bidi.
   - Fonts: static, variable with `wght`/`opsz`, font features on and off.
   - Paragraph options: letter spacing, line height in % and px, half leading on and off, leading trim, `maxLines` + ellipsis, height-only truncation, justify, RTL with each alignment, lists, first-line indent.
   - Text on a path, Material Symbols, emoji (separate class).
   - Fonts are fixed files checked into fixtures. No system or web lookups.
2. **Record from the TS side** with rust-anything: run CanvasKit headless in Bun per paragraph and dump JSON:
   - `getLineMetrics()`, `getShapedLines()` (glyph IDs, positions, offsets), `didExceedMaxLines`, `getLongestLine`, `getHeight`, `getMaxIntrinsicWidth`;
   - `getRectsForRange(i, j, Tight|Max, Tight)` for every grapheme boundary pair on each line;
   - `getGlyphPositionAtCoordinate` on a grid over the box.
   Also dump harfbuzzjs shaping and outline commands for the non-paragraph paths, and `staticFontInstance` output hashes.
3. **Compare geometry:**
   - Exact on glyph IDs, line count, line start and end offsets, ellipsis placement, affinity, and the returned text positions.
   - Floats within 1e-3 px. WASM and native are both IEEE f32, but native compilers may contract to FMA. Tighten to exact if the spike shows exact results.
   - Instance bytes: SHA-256 equality.
4. **Compare pixels:** CPU raster, Linux and macOS both on FreeType. Use the text tolerance from renderer.md (≤ 8 per channel on ≥ 99 % of pixels), set by a calibration run. Emoji fixtures are compared only against their own Rust baselines.
5. **Spike first, before porting text:**
   - Build skia-safe master with `textlayout,freetype-alongside-native,freetype-woff2` on macOS.
   - Lay out 20 corpus paragraphs, diff against CanvasKit, and record how many differ and by how much.
   - That sets whether the m149→m158 drift is acceptable.

## Open questions for the owner

1. **Wait or pin git:** wait for the rust-skia release that includes `freetype-alongside-native` (likely the m159 release), or pin a git commit now? Either way, macOS and Windows build Skia from source (no prebuilt binaries), which slows CI and dev builds.
2. **Look on screen:** is FreeType on screen on macOS and Windows acceptable? It matches today's app, but differs from native apps.
3. **Milestone drift:** if the spike shows small layout drift between m149 and m158, accept it (re-record the cases), or treat each changed break as a bug to chase?
4. **Emoji source:** Apple Color Emoji on macOS through FreeType, Noto Color Emoji everywhere (one look on every OS, unlike today), or both as now?
5. **PDF fonts:** does PDF export stay "jsPDF-like" (needs the HarfBuzz instancer FFI), or move to Skia's PDF backend, which embeds and subsets fonts itself? This decides whether the HarfBuzz C dependency is needed at all.

## Sources

- rust-skia tag `0.158.0`: `skia-bindings/Cargo.toml:72-73`, `skia-safe/Cargo.toml:57-58`, `skia-bindings/build_support/{platform.rs, platform/macos.rs, platform/windows.rs, platform/linux.rs, skia/config.rs, features.rs}`, `skia-bindings/src/bindings.cpp:2560-2653`, `skia-safe/src/core/font_mgr.rs`, `skia-safe/src/modules/paragraph/{paragraph.rs, text_style.rs, typeface_font_provider.rs}` — https://github.com/rust-skia/rust-skia/tree/0.158.0
- rust-skia issue #1380 and PR #1388 (merge `c3c2677c`, 2026-11-29), #1381/#1384 (WOFF2 link fix), #1389 (m159, open); `skia-safe/README.md` on master, section `freetype-alongside-native` — https://github.com/rust-skia/rust-skia/pull/1388
- rust-skia releases: https://github.com/rust-skia/rust-skia/releases (0.158.0 is the newest, 2026-11-25); crates.io API, skia-safe versions, checked 2026-12-09
- Skia `chrome/m158`: `gn/skia.gni`, `modules/skshaper/src/SkShaper_harfbuzz.cpp`, `modules/skparagraph/{include/TextStyle.h, include/ParagraphStyle.h, include/TypefaceFontProvider.h, src/FontCollection.cpp, src/ParagraphImpl.cpp}`, `src/ports/SkFontHost_FreeType.cpp` — https://github.com/google/skia/tree/chrome/m158
- Skia `chrome/m149` (closest branch to CanvasKit 0.41.1): `modules/canvaskit/{canvaskit_bindings.cpp, paragraph_bindings.cpp}`
- parley `v0.14.0` source (2026-12-02), incl. `Cargo.toml` pins of harfrust 0.16.1, skrifa 0.50.0, read-fonts 0.47.0, ICU4X 2.4 — https://github.com/linebender/parley/tree/v0.14.0 ; https://docs.rs/parley/0.14.0
- cosmic-text `0.19.0` source — https://github.com/pop-os/cosmic-text/tree/0.19.0 ; https://docs.rs/cosmic-text/0.19.0
- harfrust README (matches HarfBuzz 15.2.0) — https://github.com/harfbuzz/harfrust ; crates.io 0.16.2 (2026-11-27)
- harfbuzzjs v1.6.4 release notes (HarfBuzz 15.0.0) — https://github.com/harfbuzz/harfbuzzjs/releases/tag/v1.6.4 ; installed `node_modules/.bun/harfbuzzjs@1.6.4` (`dist/harfbuzz-subset.wasm`)
- fontations `skera/` 0.10.0 README and `src/` — https://github.com/googlefonts/fontations/tree/main/skera
- `hb-subset` 0.3.0 `src/subset.rs` — https://github.com/henkkuli/hb-subset-rs ; `harfbuzz-sys` 0.8.0 `Cargo.toml`, `build.rs` — https://github.com/servo/rust-harfbuzz ; allsorts README and `src/variations.rs` — https://github.com/yeslogic/allsorts
- WOFF2 crates' READMEs: https://github.com/nicoburns/wuff, https://github.com/fasterthanlime/woofwoof, https://github.com/zimond/woff2-rs, https://github.com/bodoni/woff ; versions from the crates.io API, 2026-12-09
- unifont 1.0.3 `dist/index.mjs` (installed), provider endpoints
- Pairdraw at `003ed1ce49` (paths cited inline): `packages/core/src/text/**`, `packages/core/src/canvas/text/**`, `packages/core/src/canvas/renderer/fonts.ts`, `packages/core/src/io/formats/pdf/fonts.ts`, `packages/core/src/icons/material-symbols/font.ts`, `desktop/src/fonts/**`, `desktop/Cargo.toml:45-47`
- Not verified: building `freetype-alongside-native` myself; FreeType sbix with Apple Color Emoji in Skia; CoreText automatic opsz/trak in Skia typefaces; ICU, HarfBuzz and FreeType versions inside CanvasKit 0.41.1 vs Skia m158; text gamma defines; skrifa vs HarfBuzz outline equality; harfrust vs HarfBuzz 15.0.0 equality on Pairdraw's fonts.

DONE
