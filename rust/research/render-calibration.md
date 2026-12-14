# Render calibration: CanvasKit 0.41.1 (m149) against Skia m158 (row 3.1, ADR-020)

Measured 2026-12-14 on macOS arm64 (this Mac). Tools: `rust/parity/render/calib/` (README there).

## Method

1. `capture.ts` renders 30 fixtures the way the raster export does (`renderNodesToImage`: a 2×
   supersampled raster surface, before the downsample) through the TS renderer at `003ed1ce49`,
   and records the same draw calls into an SkPicture with CanvasKit's `PictureRecorder`. It keeps
   the picture (`.skp`) and the pixels CanvasKit drew directly (`direct`), the export's own pixels.
2. Players draw each `.skp` into an sRGB premultiplied RGBA raster surface: skia-safe at
   `c3c2677c` (Skia m158, the ADR-013 pin with FreeType alongside native, built from source) and
   skia-safe 0.99.0 (Skia m150, prebuilt) as a reference.
3. `compare.ts` takes, per pixel, the largest of the four channel differences (0-255) and reports
   the maximum and the share of pixels above 0, 1, 2, 4, 8 and 16.

Because both sides draw the same recorded calls, the numbers isolate Skia itself: what the Rust
renderer will add on top is its own port error, which the render parity tests then catch.

Fixtures (30): shapes 6 (rects and corners, ellipses and arcs, stars, polygons and paths, strokes
with align, dash, caps and joins, four gradient kinds, opacity and blend modes), effects 4 (drop
shadows, inner shadows, layer blur, background blur), text 4 (sizes 9-64, weights, paragraph
wrapping, alignment, tracking, decoration, rotation, gradient text), images 5 (fill, fit, tile,
upscaled, adjusted), and the 11 documents of `rust/parity/render/generate.sh`.

Checks on the method: two captures are byte-identical (30 `.skp` and every pixel file); m150 and
m158 draw shapes and effects identically (0 difference), and m150, without the FreeType factory
and an image proc, drops text and images, which shows the m158 player really decodes them; the
export PNGs show the text, blurs and images drawn.

## Result: m158 against CanvasKit's own pixels

| Class | Fixtures | Max channel difference | Pixels > 0 | Pixels > 1 | Pixels > 2 |
|---|---:|---:|---:|---:|---:|
| shapes | 6 | 2 | 4.343 % | 0.230 % | 0 |
| effects | 4 | 2 | 0.022 % | 0 | 0 |
| text | 4 | 1 | 0.030 % | 0 | 0 |
| images | 5 | 1 | 0.021 % | 0 | 0 |
| documents | 11 | 1 | 0.015 % | 0 | 0 |

Per fixture, every difference above 1 is in `shapes-opacity-blend` (26.0 % of its pixels differ
by 1, 1.4 % by 2: layer opacity with `MULTIPLY`, `SCREEN` and `OVERLAY`), `effects-inner-shadows`
(0.056 % by up to 2) and `shapes-gradients` (0.018 % by 1). m150 shows the same numbers for shapes
and effects, so they come from CanvasKit's WebAssembly build against native Skia, not from the
nine milestones between them.

Side finding: CanvasKit playing its own picture back differs from its direct drawing by up to 4
(`doc-circle-text`), more than native Skia does; the export pixels (`direct`) are the reference.

## Not measured

- Windows and Linux (ADR-009): native Skia there uses other SIMD paths; rerun the players there
  before the tolerance is final for those platforms.
- The 2× → 1× downsample and PNG encoding: that is the renderer port's code, checked by the
  render parity tests, not Skia drift.
- GPU (Metal) drawing: the export is a raster surface; the canvas on screen is not compared by
  pixels.

## Tolerance options for the owner (ADR-020)

1. **One bound for every class: each channel within 2, on every pixel** (recommended). It is the
   measured maximum, so the Rust export may differ from TS only as much as Skia itself does.
2. Per class at the measured maximum: shapes and effects within 2, text, images and documents
   within 1. Tighter, but the next Skia update can move a text or image edge by 2 and fail it.
3. Research's earlier proposal (`renderer.md`: shapes 2, effects 4, text 8). Looser than any drift
   measured here, so it would hide real port errors.
