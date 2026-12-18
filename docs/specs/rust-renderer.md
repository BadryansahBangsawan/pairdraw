# Rust renderer, fonts and export (milestone 3)

Rows 3.2 and 3.3 of `rust/MAP.md`, plus the milestone 3 parts the engine waits on (text shaping
and measurement, path booleans). Verification is ADR-042: the Rust renderer must draw the same
bytes as the TS renderer's recorded picture played on the same Skia m158; exports are then held to
ADR-040 (each channel within 2 of the TS export).

## Pieces of the system

| Crate                            | Holds                                                                                                                                                                                             | Uses                                          |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- |
| `rust/renderer`                  | the port of `packages/core/src/canvas` (minus `renderer/tiles`, `issues`): `render_scene_to_canvas` and everything it draws                                                                       | skia-safe (ADR-013 pin), `shared/scene-graph` |
| `rust/renderer-parity`           | the harness: plays each captured `.skp` with Skia m158 and compares the Rust render byte for byte                                                                                                 | `rust/renderer`, `shared/sg-script`           |
| `rust/shared/core-skia-paths`    | path booleans, stroke outlines, flatten, path SVG strings (`canvas/boolean.ts`, `outline-stroke.ts`, `flatten.ts`, `io/formats/{stroke-outline,boolean-path}.ts`) for the engine and the renderer | skia-safe                                     |
| `rust/shared/core-font-host`     | fonts registered into a `TypefaceFontProvider` with FreeType, paragraph building, text measurement and shaped lines (`text/font/*`, `canvas/text/{paragraph,layout}`, `canvas/renderer/fonts.ts`) | skia-safe `textlayout`                        |
| `rust/shared/core-raster-export` | the export's finishing steps: 2× downsample, transparent trim, PNG encode, thumbnails (`io/formats/raster/*`)                                                                                     | skia-safe                                     |

Every crate that links Skia uses the same dependency line as
`rust/parity/render/calib/player-m158/Cargo.toml` (path into `rust/target/skia-src`, the same
feature list), builds with `RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR=rust/target/ra`, and goes
through `rust/tools/build-slot.sh`, so one Skia build is shared.

## Inputs

- `sh rust/parity/render/capture.sh <out> [prefix ...]` writes `<name>.skp`, `.direct.rgba`,
  `.export.png`, `.scene.json` and `manifest.tsv` per fixture (`rust/parity/render/capture.ts`).
- Fixtures: `rust/parity/render/fixtures.ts`: `RENDERER_FIXTURES` (named `r<slice>-...`), the 30
  calibration fixtures and the 11 documents.

## Renderer slices

A slice is done when every fixture it names matches byte for byte in `rust/renderer-parity` and
no earlier fixture regressed.

| Slice | Scope (TS)                                                                                                                                                                                                      | Fixtures                                     | State |
| ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------- | ----- |
| R0    | harness, capture, `rust/renderer` skeleton                                                                                                                                                                      | —                                            | open  |
| R1    | scene core: `scene.ts` traversal, transforms, culling, opacity and blend layers, clip; solid fills on rect, rounded rect, oval and smooth-corner outlines (`shapes.ts`, `fills.ts` SOLID, `renderer/colors.ts`) | `r1-*`                                       | open  |
| R2    | strokes: align, dash, caps and joins, several strokes, outlined dashes, stroke geometry, arrow caps (`strokes*`, `outline-stroke.ts`)                                                                           | `r2-*`, `shapes-strokes`                     | open  |
| R3    | geometry: polygons, stars, arcs, vector networks, fill geometry blobs (`paths/`)                                                                                                                                | `r3-*`, `shapes-ellipses`, `shapes-polygons` | open  |
| R4    | paints: gradients (diamond SkSL, mesh), images (sampling, fit, tile, adjustments), patterns, noise, texture (`gradients/`, `images/`, `noise/`, `texture.ts`)                                                   | `r4-*`, `shapes-gradients`, `images-*`       | open  |
| R5    | effects: drop and inner shadows with spread, layer and background blur, masks, every blend mode, custom blenders, shader effects (`shadows*`, `effects.ts`, `masks.ts`, `blend.ts`, `shaders/`)                 | `r5-*`, `effects-*`, `shapes-opacity-blend`  | open  |
| R6    | text drawing: paragraphs, saved glyphs, path text, emoji, decorations (`text/`), on `core-font-host`                                                                                                            | `r6-*`, `text-*`                             | open  |
| R7    | booleans, sections, component sets, stickies, connectors, documents                                                                                                                                             | `r7-*`, `doc-*`                              | open  |
| R8    | raster export: `renderToSurface`, thumbnails, the CLI's `export -f png` against `rust/parity/render/png` (ADR-040) and the 49 CLI cases of `lane-STILLOPEN.md`                                                  | —                                            | open  |
| R9    | SVG and PDF export (`io/formats/svg`, `io/formats/pdf`)                                                                                                                                                         | —                                            | open  |
| R10   | screen passes: overlays, labels, rulers, guides, layout grids, pixel grid (`overlays/`, `labels/`, `rulers.ts`, `guides/`)                                                                                      | `r10-*`                                      | open  |

Status 2026-12-15: R0-R10 done (scene 55/55 and overlays 35/35 played exact; overlays are captured
with editor state, `rust/parity/render/`); R8 raster export with libwebp 1.6.0 (ADR-046) and the
scalar unpremul (ADR-047), 55/55 scene PNGs byte-identical, CLI 704/704; R9 SVG done, PDF in
progress (`pdf-parity` 12/17: PDF text layout and font embedding open). Pieces P and T done
(path-ops 21/21, MCP text heights and E6 metrics match). A coverage ledger of every TS function in
scope against a proof decides when rows 3.2 and 3.3 close (`rust/research/render-coverage.md`);
its 25 unported functions are closed by the `gap1` (color emoji) and `gap2` (statuses, flashes,
path-text caret, region hatch, placeholders) sets.

Status 2026-12-19: milestone 3 closed on the headless path. R9 PDF done (`pdf-parity` 24/24,
adjusted image paints baked as TS does, ADR-058); the CLI and MCP product paths load web fonts as
headless TS does (ADR-051, `web_font_replay` 20/20); CLI 809/809, MCP 942 match / 2 lossy / 85
unported (milestone 4). Two crates joined: `shared/bundled-fonts` (the embedded fonts, ADR-057)
and `shared/font-host-sys` (the HarfBuzz shims and their build script, ADR-059). Left for
milestone 4: the platform-emoji raster (ADR-049) and the Windows and Linux calibration runs.

## Engine pieces (parallel to the slices)

| Piece                        | Done when                                                                                                                                                                               | State |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| P: path ops                  | E5 booleans of real paths, flatten and outline stroke run in `shared/core-editor` on `core-skia-paths`; the E5/E10 driver cases and MCP transcripts that were `Unported` for them match | open  |
| T: font host and measurement | text measurement and shaped lines in `core-font-host`; the 30 MCP text-height differences, the E6 metrics cases and the 33 `.pen` CLI reads match                                       | open  |

## First batch (2026-12-14)

| Lane | Agent           | Work                                         | Result file                     |
| ---- | --------------- | -------------------------------------------- | ------------------------------- |
| R01  | omp SUPER-1     | R0 + R1                                      | `rust/target/lanes/lane-R01.md` |
| P    | omp POWER-1     | engine piece P                               | `rust/target/lanes/lane-P.md`   |
| T    | omp POWER-2     | engine piece T (measurement first)           | `rust/target/lanes/lane-T.md`   |
| FX   | agy neon-medium | fixtures for R2-R7 and R10                   | `rust/target/lanes/lane-FX.md`  |
| RX   | agy neon-medium | `core-raster-export` from captured 2× pixels | `rust/target/lanes/lane-RX.md`  |
