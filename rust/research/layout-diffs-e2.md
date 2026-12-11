# Lane E2: where taffy's layout differs from Yoga's (ADR-012, ADR-032)

Crate `rust/core-editor-e2-rs`. Recording `cases.jsonl` (849 cases: 438 lines of
`rust/parity/core-engine/e2/inputs.jsonl` plus the variations `record` derives from them).
`diff` result: **823/849**. All 26 differing cases are lines of `e2/inputs.jsonl` (none of the
derived variations differs). Lines 0-117 are hand-written, lines 118-317 are generated with the
graph's `updateNode` (mulberry32, seed 20261213), lines 318-437 are generated with the editor's
`editorUpdateNode` (seed 20261214). "Line" below is the 0-based line of `e2/inputs.jsonl`.

None of these was made to pass. No tolerance, known-diffs entry or `--accept-*` flag was used.

**Count: 26 differing cases of 849, in 6 groups.**

## Yoga's settings that were stated explicitly and now match

These were differences during the port and are now settings in `src/layout/yoga.rs`, each
checked against TS probes and the recording:

- Yoga's defaults: flexShrink 0, position relative, no automatic min size, column direction,
  stretch alignment, flex-start content alignment (start in a grid), visible overflow, no
  rounding, negative padding and gaps clamped to 0.
- A fixed size outside its min and max is held within them (max, then min), as Yoga's
  `boundAxisWithinMinAndMax` does wherever it reads the size.
- A grid that sizes an axis to its content is at least twice that axis's padding and border.
- A grid with no children is sized as a leaf (padding and border only, tracks ignored).
- A wrapping flow that hugs its main axis inside a flow is capped by its parent's inner size
  there (`max-size: 100%`), as Yoga measures it against the space it is offered.
- A flex basis, and the auto basis of a leaf with a min, is held within the item's min and max.

## The differences that remain

| # | Lines | TS (Yoga) | Rust (taffy) | Why |
|---|---|---|---|---|
| 1 | 29, 78 (hand: three `layoutGrow: 1` items sharing 100 px) and generated 198, 241, 305, 311, 323, 329, 351, 382, 431 (15 float cases with groups 2 and 3) | `33.33333206176758` | `33.333335876464844` | Last-bit float difference. Yoga computes a grown item as `basis + freeSpace / totalGrow * grow` in f32; taffy computes `freeSpace * (grow / totalGrow)` and sums positions in another order. Both are f32 results one ULP apart. No style setting changes taffy's arithmetic. The generated lines differ in values like `54.33333206176758` / `54.333335876464844` and `20.66666603088379` / `20.666667938232422`, `11.333333015441895` / `11.333333969116211`. |
| 2 | 36, 37, 38 (hand: wrap, `counterAxisAlignContent: SPACE_BETWEEN`, align MIN/CENTER/MAX) | `y: 78`, `22.666664123535156` | `y: 77.99999237060547`, `22.66666603088379` | The same kind of last-bit difference: the space between lines (`remaining / (lines - 1)`) is accumulated in a different order. |
| 3 | 48 (hand: row, `counterAxisAlign: STRETCH`, `minHeight`/`maxHeight` children) | `height: 100.00000762939453` | `height: 100` | Float: Yoga's f32 subtraction and addition of the line cross size leave `100.0000076`; taffy's give `100`. |
| 4 | 39 (row) and 88 (column) (hand: wrap, `SPACE_BETWEEN` lines, `counterAxisAlign: STRETCH`) | stretched items `height: 30` / `width: 90` | `0` | Yoga adds the space between lines (`crossDimLead`) to the line size it stretches items to. Four lines of 0 in 90 px give each stretched item 30. CSS and taffy put that space between the lines, so the items stay 0. Matching it would need the line structure before the item sizes, which taffy does not expose. |
| 5 | 200, 237 (generated: a wrapping flow on one line holding an item that stretches across it, inside a grid) | items at the cross start (`y: 0`, `x: 0`) | items aligned (`y: 2.5`, `x: 54.5`) | Yoga keeps a single wrapped line at the cross start here, and taffy applies `align-content`. Hand probes of single lines without a stretched item match, so the trigger is narrower. A rule that re-laid out single-line flows with start alignment made 7 other cases differ and was removed. The exact Yoga condition is not identified. |
| 6 | 161, 189, 206, 223, 225, 281, 359 (generated) | see below | see below | Nested hug and grow chains where Yoga's result depends on sizes from an earlier pass. Cause not fully isolated. |

Group 6 detail (first point of difference):

- **161.** A Hug frame holds a FILL child with stored width 27 and `maxWidth: 25`. TS gives the frame
  width 27 in the first pass and 25 in the next: Yoga sizes the hug from the child's unclamped
  basis. Rust gives 25 at once. The parent then differs (`width` 58 / 60).
- **189, 206, 223.** The layout pass writes a different set of layers. TS writes 0:9 (189), 0:8
  (206) or 0:8 (223), which Rust leaves alone, and Rust writes a layer TS leaves alone. Example
  (223): TS `0:3 {height: 53}`, `0:8 {y: 39}`; Rust `0:4 {width: 111}`, `0:5 {width: 111}`.
  Each follows a min/max or wrap-hug size that differs in an earlier nested pass.
- **225.** `minWidth: 30` above `maxWidth: 25`. During one undo replay TS writes the width 30 → 25
  → 30 (two extra recorder events, final value equal), while Rust holds 30 and writes nothing.
  The events differ (`events` 44 / 42) but the end state is the same.
- **281.** A row in RTL inside a hugging wrap parent: TS `0:7 {x: 16}`, Rust `{x: 32}`, and the
  next layer's `x` is written only by Rust. Hand probes of the same row on its own match. The
  difference comes from the size the parent pass hands down.
- **359** (editor `updateNode`). A child with stored width 31 and `maxWidth: 25` in a hugging
  flow: TS places its sibling 0:6 at `x: -6.5`, Rust at `x: -1.5`, and Rust writes 0:7 `x: -4`.
  The same max-against-stored-size case as 161: Yoga sizes the parent from the unclamped 31.

## Not reached by any recorded case (open, possible further differences)

- A wrapping hug flow whose parent's size on that axis is not definite. Yoga caps it by an
  ancestor's offered space. The Rust settings cap it only by a definite parent.
- Stroke margins on a wrapping hug flow, which the cap above does not subtract.
- A grid child's own alignment inside a wrapping cell beyond the probes above.
- Text with a measurer (slice E6). The headless TS editor has none, so text uses the estimate.

## Added by lane G (node previews and layout-mode actions, 2026-12-11)

`e2/inputs.jsonl` grew to 603 lines: lines 438-482 are hand-written preview and layout-mode
cases, lines 483-602 are generated with layout-mode actions and previews interleaved (seed
20261215). The recording is 1014 cases; `diff` gives **978/1014**: the 26 cases above plus the
10 below, every one a line of `inputs.jsonl` (no derived variation differs). Each first differs
in a layout pass, not in what the preview records, commits or cancels; the preview and undo
events before that point match. No tolerance, known-diffs entry or `--accept-*` flag was used.

| Line | First difference | TS (Yoga) | Rust (taffy) | Group |
|---|---|---|---|---|
| 467 (hand: `setLayoutMode` GRID with a placed child) | `0:4 x` | `179.99998474121094` | `180` | 1, last-bit float |
| 477, 478 (hand: `removeGridTrack` columns / rows on FR tracks) | `0:5 x` | `93.33334350585938` | `93.33333587646484` | 1, last-bit float |
| 497 (generated) | `0:6 x` | `-8.300000190734863` | `-8.299999237060547` | 1, last-bit float |
| 540 (generated) | `0:4 height` | `39.33333206176758` | `39.333335876464844` | 1, last-bit float |
| 558 (generated) | `0:5 x` | `57.000003814697266` | `57` | 1, last-bit float |
| 499 (generated: `setChildOrder` in an RTL grid that hugs) | `0:7 y` | `-27.5` | `-29.5` | 6, nested hug chain (the following layers follow it) |
| 580 (generated: `editorUpdateNode` on a hugging VERTICAL frame) | second nested pass | TS writes `0:3 {width: 11}`, `0:6 {x: -49.5}` | Rust writes nothing more | 6, nested hug chain |
| 591 (generated: a wrapping flow with a `STRETCH` ellipse and an absolute sibling, previewed back to AUTO) | `0:5 y` | `16` | `29` | 5, wrapped line alignment |
| 476 (hand: `setGridPlacement` with `row: Infinity`, `column: -Infinity`) | auto placement | `0:4 {x: 100}` (the infinite child takes a track) | `0:5 {x: 0, y: 190}` | new, 7: an infinite grid line. The Yoga fork and the E2 taffy mapping place a non-finite line differently; not investigated (owner decision pending on this list). |

## Added by lane GAP (saved `.fig` geometry, 2026-12-11)

With `derived.ts` ported (flow-change marks, saved flows, `reflowed`, the kept positions and sizes),
the 19 E2 driver scripts that set `derivedLayout` or a `.fig` source (the last block of
`e2/inputs.jsonl`) match the TS. One CLI case that was declined before now shows a layout
difference:

| Case | First difference | TS (Yoga) | Rust (taffy) | Group |
|---|---|---|---|---|
| CLI `lint-gold` (`lint gold-preview.fig --json`), nodes `1:3491`-`1:3493` ("Lists", three equal fill children in a row) | `width`, and the `x` of the 2nd and 3rd | `282.6666564941406`, `x: 297.6666564941406`, `595.3333129882812` | `282.66668701171875`, `297.66668701171875`, `595.3333740234375` | 1, last-bit float: the same signature as lines 29 and 78 (Yoga's `freeSpace / totalGrow * grow` rounds to the f32 below a third, taffy's to the one above); not isolated further |
| CLI `analyze-overlaps-gold` (`analyze overlaps gold-preview.fig --json`) | the same three "Lists" children, then every intersection with them; `1:3493` ends at `878.0000610351562` in Rust and `877.9999694824219` in TS, so Rust also reports a `parent-overflow` of `1:3493` out of `1:3490` (0 px, `info`): 519 findings against 518 | as above | as above | 1, last-bit float (follows from the row above) |

The same case also differs in `$.overlaps[1].intersection.y` (`229.13949502168006` recorded,
`229.1394950216801` in Rust). That is not layout: `computeNodeBounds` of `1:3481` gives
`229.1394950216801` under Node too (checked with the TS at `003ed1ce49` under Node); the CLI
recording runs the TS under Bun (`rust/parity/ts-cli.sh`), and JavaScriptCore's math differs from
V8's in the last bit there, as HANDOFF records for `Math.atan2`. Rust follows Node.
