# Research: the layout engine

Date: 2026-12-09. Worktree `rust/rewrite` at `003ed1ce49`. Pairdraw paths are repository-relative.
Versions examined: `@open-pencil/yoga-layout` 3.3.0-grid.3 (installed), upstream Yoga `react/yoga`
(formerly `facebook/yoga`) at the fork's base `03e076df` and at `main` on 2026-12-09, taffy 0.16.1
(crates.io latest, 2026-11-30), `yoga` crate 0.5.0, elkjs 0.12.0 (installed; 0.12.2 on npm).

## Question

Which Rust layout engine replaces Pairdraw's Yoga fork (`yoga-layout` =
`npm:@open-pencil/yoga-layout@3.3.0-grid.3`, flex plus CSS Grid) so that recorded layout results
match? What replaces ELK (`elkjs`) for "arrange"? What should be recorded?

## Verdict

**Port with a Rust binding to the fork's own C++ (Yoga at `d96884e7`), not with taffy, for the
parity phase.** Taffy 0.16.1 is the pure-Rust target only after parity, as a separate decision for the owner.
Confidence: **high** that taffy cannot match recorded numbers out of the box (at least 9 default
and algorithm differences below). **Medium** on the effort of the C++ binding: the source is public
and the `yoga` crate shows how to build it, but no crate ships the grid fork.

1. **Layout engine (parity):** a small `-sys` crate built from the C++ in commit
   `d96884e7105fdef998a64a89f1d3cf775eb38efd` (in the `react/yoga` network: upstream base `03e076df`
   plus the CSS Grid PR series), compiled with `cc` and wrapped with `bindgen`, the same way
   `yoga` 0.5.0 builds Yoga 3.2.1. Add only the C API Pairdraw calls (list in §6). Compile with
   `-ffp-contract=off` (hypothesis: the WASM build has no FMA, while native arm64 can fuse
   multiply-adds and change the last bits). Same config as today: `pointScaleFactor = 0`, errata
   `None`, no web defaults.
2. **Do not pin upstream Yoga `main` either.** It has the grid reworked since the fork (Dec 2026
   commits such as "Stretch auto grid tracks by default (#2199)" and "Size flexible grid tracks
   from their items' minimum contributions (#2114)"), so it would also change numbers. No Yoga
   release after v3.2.1 (2024-12-13) exists.
3. **Taffy 0.16.1 later:** feasible once the TS app is no longer the reference. It needs a
   compatibility style layer (§3 table) and the owner accepting the remaining differences as
   a behaviour change, re-recorded on purpose.
4. **ELK:** no Rust crate covers the seven ELK algorithms Pairdraw uses. Keep elkjs (pin
   0.12.0 exactly) and run it in an embedded JS engine (`rquickjs` 0.15.0) or the Bun sidecar until
   there is a decision. Record `arrangeLayers` results to check it.
5. **Recording:** record at two levels. First, the Yoga call trace at the single node factory
   `createYogaNode` (`packages/core/src/layout/yoga-helpers.ts:35`) as engine-level cases. Second,
   `computeLayout` / `computeAllLayouts` / `layoutAuthoredNodes` / `sizeAutoResizingText` with a
   fixed text measurer, as graph-level cases (§7).

## Evidence

### 1. What the fork is

- The package says `"version": "3.3.0-grid.3"`, `"repository": "git@github.com:facebook/yoga.git"`
  and gives no changelog. The README is upstream's (installed
  `node_modules/.bun/@open-pencil+yoga-layout@3.3.0-grid.3/.../package.json`, `README.md`).
- npm: maintainer `dannote`. Published grid.1/grid.2 on 2026-03-08 (`gitHead` `1594aae3ec`) and
  grid.3 on 2026-04-13 (`gitHead` `d96884e710`). Source: `npm view @open-pencil/yoga-layout`.
- `gh api repos/react/yoga/compare/main...d96884e7` shows a merge base of `03e076df` (2026-03-07,
  "Back out 'Add fixYogaFlexBasisFitContentInMainAxis flag…' (#1912)") plus 11 commits:
  "CSS Grid 2/9: Grid layout algorithm", "separate grid track layout state from style definition",
  "CSS Grid 3/9 … 5/9" (benchmark, C++ tests, Java bindings), "CSS Grid 6/9: JavaScript bindings
  (ported to wasm_bridge)", publish workflow commits, and "fix: add Node.free() and
  Node.freeRecursive()". "CSS Grid 1/9: Grid style types and public API (#1893)" is already on
  upstream `main` (2026-03-05). The grid series is upstream PR #1865 "CSS Grid"
  (intergalacticspacehighway, open). **The fork is therefore upstream Yoga (post-3.2.1 `main`,
  March 2026) plus an unmerged snapshot of the grid PR.** Its source is public and MIT.
- Upstream later merged a different grid stack (2026-12-02/03: #2169–#2199, #2129–#2134), with
  justify-self/align-self (#2183), auto-track stretch (#2180, #2199) and repeat()/areas. None of
  this is in the fork.
- Fork defaults (C++ at `d96884e7`): `yoga/config/Config.h:75-80` gives `useWebDefaults_ = false`,
  `errata_ = Errata::None` and `pointScaleFactor_ = 1.0f`. `yoga/style/Style.h:45-47,844-858` gives
  `DefaultFlexShrink = 0.0f`, `direction_ = Inherit`, `flexDirection_ = Column`,
  `justifyContent_ = FlexStart`, `alignContent_ = FlexStart`, `alignItems_ = Stretch`,
  `positionType_ = Relative` and `boxSizing_ = BorderBox`.
- Fork grid quirks: `yoga/algorithm/grid/TrackSizing.h:1300-1301` ("TODO: Yoga does not support
  min-content constraint yet so we use the max-content size contributions here"). `:1183-1206`
  stretches auto tracks only if `justifyContent() == Justify::Stretch` /
  `alignContent() == Align::Stretch`. `fr(n)` = `minmax(auto, n·stretch)`
  (`yoga/style/GridTrack.h:31-36`). Pairdraw's own comment `packages/core/src/layout/grid.ts:105-106`
  says "Yoga's grid ignores `justifySelf`/`alignSelf`", so Pairdraw wraps aligned grid children in a flex box
  (`grid.ts:144-157`).

### 2. How Pairdraw drives Yoga

- One shared config: `Yoga.Config.create()` then `setPointScaleFactor(0)`
  (`packages/core/src/layout/yoga-helpers.ts:13-14`). With factor 0 Yoga skips pixel-grid rounding
  entirely (`yoga/algorithm/PixelGrid.cpp:84`, `if (pointScaleFactor != 0.0)`). Pairdraw never calls
  `setErrata`, `setUseWebDefaults`, `setExperimentalFeatureEnabled`, `setBaselineFunc`, `setDirtiedFunc` or
  percent setters (grep over `packages/core/src/layout*`, no hits). `yoga-layout` is imported only
  in `packages/core/src/layout.ts` and `packages/core/src/layout/{apply,grid,strokes,axis-sizing,
  yoga-helpers,flow-edges}.ts`.
- No incremental relayout inside Yoga: each pass builds a fresh tree, calls
  `calculateLayout(undefined, undefined, direction)` and frees it (`packages/core/src/layout.ts:89-99`).
  Incremental behaviour is Pairdraw's own (bottom-up `computeLayoutsBottomUp`, `layout.ts:169-181`;
  `packages/core/src/layout/mutations.ts:12` `createLayoutRunner`). Engine caching across passes
  does not matter for parity.
- Containers always set flex direction, wrap, justify, align-items and gaps (`flow-edges.ts:64-81`).
  They set align-content only when wrapping (`flow-edges.ts:72-76`). They set padding and stroke borders
  (`strokes.ts:68-74`) and min/max (`yoga-helpers.ts:102-107`).
- Fill: `flexGrow(n)`, `flexShrink(1)`, `flexBasis(0)` (`axis-sizing.ts:104-122`). Cross fill:
  `alignSelf(Stretch)` with an optional min (`axis-sizing.ts:140-145`). Fixed children set only
  width/height and rely on Yoga's **flexShrink 0** default (`yoga-helpers.ts:49-73`).
- Absolute children: `PositionType.Absolute` with physical left/top and size
  (`yoga-helpers.ts:41-47`).
- Locked aspect ratio: `setAspectRatio` plus `'auto'` on the driven axis (`yoga-helpers.ts:80-100`).
- Text: a measure function only for growing text (`layout.ts:616-629,654-720`). It treats
  `MeasureMode.Undefined` as unconstrained and memoises results by `Math.round(width)`
  (`layout.ts:683-691,701-717`).
- Negative gap and padding, which Yoga clamps, are emulated with negative margins and an inner
  "flow box" (`flow-edges.ts:41-45,83-144`).
- Grid: `display: grid`, `direction`, template rows/columns of `FR | FIXED | AUTO` only
  (`yoga-helpers.ts:109-118`). FR becomes AUTO on a hugging axis (`grid.ts:35-39`). Placement uses an
  explicit start line with an end span, or a start span (`grid.ts:73-88`). Column/row gaps
  (`grid.ts:66-67`). `setWidthStretch()/setHeightStretch()` for Fill children (`grid.ts:97-100`).
  Grid children are leaves with stored sizes; they get no measure function (`grid.ts:90-103`).
- Depth guard: refuses more than 128 nested auto-layout frames with a `RangeError`, because the WASM
  stack overflows at about 150 (`layout.ts:71-77,415-426,436-440`). This is behaviour a port must keep
  (same message) even though a native stack is larger.

### 3. taffy 0.16.1

- Supports flexbox, CSS Grid and block (`Display::{Flex, Grid, Block, FlowRoot}`, taffy
  `src/style/mod.rs`, docs.rs 0.16.1). It also has measure functions
  (`TaffyTree::compute_layout_with_measure`, `src/tree/taffy_tree.rs:976`), absolute and fixed
  position, min/max, `aspect_ratio`, `gap`, wrap, `align_content`, `calc()`, and the `stretch`,
  `min-content`, `max-content` and `fit-content` sizing keywords (CHANGELOG 0.14.0: "The `width`,
  `height` and `flex-basis` properties now support … `stretch`").
- **RTL:** `direction` is supported since 0.10.0 ("allowing for RTL layout of boxes in Block,
  Flexbox, and CSS Grid", CHANGELOG 0.10.0). It is **not inherited**: each container reads its own
  `style.direction()` (`src/compute/flexbox.rs:705`), default `Direction::Ltr`
  (`Style::DEFAULT`, `src/style/mod.rs:883`).
- **Rounding:** on by default. `TaffyTree::disable_rounding()` (`taffy_tree.rs:624`) gives the
  unrounded `f32`, which matches `pointScaleFactor 0`. Since 0.15 `round_layout` rounds in cumulative
  coordinates (CHANGELOG 0.15.0, #1189), which differs from Yoga's `roundLayoutResultsToPixelGrid`.
  This does not matter while rounding is off.
- **Defaults** (`Style::DEFAULT`, `src/style/mod.rs:882-928`): `position: Static`,
  `flex_direction: Row`, `flex_shrink: 1.0`, `align_items/justify_content/align_content: NORMAL`,
  `box_sizing: BorderBox`.
- **Absolute positioning moved to CSS containing blocks** in 0.15.0: "Absolutely and fixed
  positioned boxes are now hoisted to their containing block … rather than always being laid out by
  their immediate parent" and `Layout::location` is now relative to the containing block (CHANGELOG
  0.15.0, #1194).
- **Automatic minimum size** for flex items: `min_size` `auto` with non-scroll overflow resolves to
  the min-content size (`src/compute/flexbox.rs:1225-1243`, `resolved_minimum_main_size`). Yoga has
  no such minimum.
- Baseline: a child without a first baseline gives `None` unless it is a scroll container
  (`src/compute/common/alignment.rs:12-18`). Yoga falls back to the child's measured height
  (`yoga/algorithm/Baseline.cpp`, `calculateBaseline`).
- Open taffy work that touches Pairdraw's features: PR #1213 "Resolve preferred aspect ratios
  consistently across layout algorithms" (open). The Unreleased CHANGELOG has more flexbox and aspect
  ratio fixes after 0.16.1.

### 4. Yoga from Rust

| Option | State | Grid | Parity |
| --- | --- | --- | --- |
| `yoga` 0.5.0 (bschwind/yoga-rs, MIT) | Bindgen + `cc` over a `src/yoga` submodule, now Yoga v3.2.1 (CHANGELOG 0.5.0, 2025-01-17). Repo last pushed 2026-10-12 | No | Flex only. The base differs from the fork's (3.2.1 vs March-2026 `main`) |
| Own `-sys` crate from fork commit `d96884e7` | Source public in the `react/yoga` network. Add the grid C API (`YGNodeStyleSetGridTemplateColumn(s)…`, `yoga/YGNodeStyle.cpp:655-678`) | Yes | Same algorithm and same `float` storage. Last-bit differences possible from the compiler (FMA). Not verified |
| `yoga-rs` 0.1.0 ("Pure-Rust reimplementation of Facebook's Yoga") | 853 downloads, no repository listed (crates.io, 2026-05-17) | Unknown | Not vetted. Do not use |
| Upstream `main` | Grid merged in Dec 2026, unreleased | Yes, different | Not parity (§1) |

Building C++ costs a C++20 toolchain on every desktop target and no `wasm32-unknown-unknown`
build. That is acceptable under the staged-B shape (`rust/research/shape.md`, no core in the webview).

### 5. Grid: fork vs taffy, for what Pairdraw uses

| Feature | Pairdraw use | Fork | taffy 0.16.1 |
| --- | --- | --- | --- |
| Template tracks | `FR`, `FIXED`, `AUTO` (`yoga-helpers.ts:109-118`) | Points/Percent/Fr/Auto/Minmax | All, plus repeat/auto-fill/fit-content/calc |
| `fr` | yes | `minmax(auto, n fr)` (`GridTrack.h:31-36`) | spec `minmax(auto, n fr)` |
| Line + span placement | `start`+`endSpan`, `startSpan` (`grid.ts:73-88`) | yes | yes |
| Auto placement | children without a position | row flow | row/column/dense |
| Gaps | column/row (`grid.ts:66-67`) | yes | yes |
| Auto-track stretch | grid roots never set justify/align-content | only if `Stretch` (`TrackSizing.h:1199-1203`), so **off** | `normal` stretches auto tracks: **on** unless set to `Start` |
| Item min-content | none measured in grid | uses max-content (`TrackSizing.h:1300`) | true min-content |
| justify-self / align-self | wrapped in a flex box instead (`grid.ts:105-157`) | ignored | supported |
| RTL | `setDirection` per grid (`grid.ts:48,184`) | yes | yes since 0.10 |
| Absolute children | left/top/size (`grid.ts:170-173`) | yes | yes (containing block rules) |

### 6. ELK for "arrange"

- Pairdraw uses seven ELK algorithms: SPOrE overlap removal, SPOrE compaction, rectangle packing,
  layered (with `hierarchyHandling: INCLUDE_CHILDREN`, orthogonal routing, `FIXED_SIDE` ports, centred
  edge labels, depth-first cycle breaking and model-order), Mr. Tree, radial and stress
  (`packages/core/src/layout/arrange/boxes.ts:10-20,208-243,288-300`).
- The worker or in-place engine is in `packages/core/src/layout/arrange/elk.ts:31-108`. Pairdraw removes
  SPOrE's unseeded `Math.random()` itself (`boxes.ts:244-252`, citing eclipse-elk/elk#1211).
  elkjs 0.12.0 is `EPL-2.0 OR GPL-3.0-or-later` (installed `package.json`). `packages/core/package.json:249`
  has `"elkjs": "^0.12.0"`, a caret range: npm already has 0.12.2.
- Rust candidates (crates.io, 2026-12-09):
  - `rust-sugiyama` 0.4.0: Sugiyama layered coordinates only. No ports, routing, hierarchy or edge labels (its README).
  - `layout-rs` 0.1.3: dot-like graph visualiser.
  - `dagre-rs` 0.1.0.
  - `egraph-rs` 6.0.0-rc.4: force/stress drawing.

  None reproduces ELK's numbers, and none covers SPOrE, rectpacking, mrtree or radial.
- Keep elkjs. Run it either in an embedded JS engine (`rquickjs` 0.15.0, QuickJS) or, during the
  transition, through the TS sidecar. Trap: JS `Math.sin/cos/sqrt` may differ in the last bit between
  JavaScriptCore (where recordings run, under Bun and WKWebView) and QuickJS's libm. Not verified.

### 7. What to record

- **Engine level (the Yoga boundary):** wrap `createYogaNode` (`yoga-helpers.ts:35`), the only place
  nodes are created (grid, flow box and wrappers use it too). Log every setter call, the tree shape,
  `calculateLayout` arguments and every measure-function call and answer. Then log all
  `getComputedLeft/Top/Width/Height`. Each case replays straight against the Rust binding (or taffy)
  without the graph code. This is where an engine swap is proven.
- **Graph level:** `computeLayout(graph, frameId)` and `computeAllLayouts(graph, scopeId)`
  (`layout.ts:67,110`), `layoutAuthoredNodes` (`layout.ts:141`), `sizeAutoResizingText`
  (`text-auto-resize.ts:84`), `fitShapeWithTextFrame` / `shapeWithTextFit` (`shape-with-text.ts:23,91`)
  and `gridTracksForAxis` (`grid.ts:35`). Run them under a fixed measurer through
  `withTextMeasurer` (`text-measurement.ts:121`) so the text engine port does not leak into
  layout diffs. Output: `x, y, width, height`, `derivedLayout` and the changed-field set of every
  node. Include the depth-guard `RangeError` case.
- **Constraints** (engine-free math): `constrainedChildRect`, `layoutConstrainedChildRect` (snaps
  to 1/128, `packages/scene-graph/src/resize.ts:223,230`), `resizedChildRect`,
  `computeConstrainedResizeChanges` (`resize.ts:111,475`).
- **Arrange:** `arrangeLayers` (`arrange/layers.ts:223`), and `arrangeProblem` (`layers.ts:200`).

## Comparison

| Criterion | Fork C++ binding | taffy 0.16.1 | `yoga` 0.5.0 |
| --- | --- | --- | --- |
| Matches recorded numbers | Expected, bar compiler float effects | No (see traps) | No grid; older base |
| Grid | Fork's | Spec, richer | None |
| Pure Rust / wasm32 | No / no | Yes / yes | No / no |
| Maintenance | Frozen snapshot we own | Active (24.8M downloads, release 2026-11-30) | Active, slow |
| Measure funcs, RTL, abs, min/max, aspect, gap, wrap | Yes | Yes (RTL not inherited) | Yes, no grid |

## Semantic traps for the port

Each would change recorded numbers if taffy replaced Yoga with taffy's defaults:

1. **flexShrink default 0 vs 1.** Fixed children never set shrink (`yoga-helpers.ts:49-73`,
   `axis-sizing.ts:111-116`), so Yoga keeps them at size when the row overflows, while taffy shrinks
   them. Fix: set `flex_shrink: 0.0` on every node, `1.0` only where Pairdraw sets it.
2. **Automatic minimum size.** taffy floors flex items at min-content (`flexbox.rs:1225`). Fill
   children (`basis 0, shrink 1`, `axis-sizing.ts:104-108`) and growing text (`layout.ts:544-555`)
   would stop shrinking at their content. Fix: `min_size = length(0)` unless Pairdraw sets a min.
3. **position default Static and containing-block hoisting.** Absolute children
   (`yoga-helpers.ts:41-47`, `grid.ts:170-173`, `layout.ts:496-497`) would attach to a further
   ancestor and get locations relative to it. Fix: `Position::Relative` on every in-flow node.
4. **Direction is not inherited.** Yoga nodes default to `Inherit`. Pairdraw leaves it unset on the
   grid cell wrapper (`grid.ts:144-157`) and the flow box (`flow-edges.ts:93-106`), so under RTL their
   `FlexStart` flips in Yoga but not in taffy. Fix: set direction explicitly on every node.
5. **Grid auto tracks stretch** in taffy under `normal`. They do not in the fork, because grid roots leave
   justify/align-content at `FlexStart` (`grid.ts:41-71`, `TrackSizing.h:1199-1203`). This matters most for hugging
   grids, whose FR tracks become AUTO (`grid.ts:35-39`). Fix: `align_content`/`justify_content: Start`.
6. **flexDirection default Column vs Row** and **alignContent FlexStart vs normal.** Containers set
   these themselves (`flow-edges.ts:68-76`). The risk is new nodes and leaves that later get children, and
   single-line containers where Pairdraw sets no align-content.
7. **Measure modes.** taffy also asks `AvailableSpace::MinContent`. Yoga never does (it reuses
   max-content, `TrackSizing.h:1300`). The text callbacks (`layout.ts:683-718`) branch only on
   `Undefined`. Map MinContent and MaxContent to `Undefined`, and keep the `Math.round(width)` memo
   key, which can return a cached size for a slightly different width.
8. **Aspect ratio.** Yoga's ratio with `'auto'` on the driven axis "follows even past the parent's edge"
   (`yoga-helpers.ts:75-100`). taffy's handling is still being reworked (open PR #1213; Unreleased
   CHANGELOG). Likely to differ with stretch and min/max. Record many cases.
9. **Baseline fallback.** Yoga uses the child's height for children without a baseline function. taffy
   returns no baseline for non-scroll leaves (`alignment.rs:12-18`). This affects `BASELINE` align
   (`yoga-helpers.ts:154,171`, `flow-edges.ts:73-74`).
10. **Overflow hidden.** Pairdraw sets `Overflow.Hidden` for `clipsContent` (`layout.ts:236`). In taffy,
    `Hidden` is a scroll container, which changes the automatic minimum and baseline. In Yoga it does not. This is a
    hypothesis for the Yoga side; record it.
11. **Float arithmetic.** Both engines store `f32`, but the operation order differs. Even with
    rounding off, expect last-bit differences. Exact `diff` needs the same algorithm, hence the
    binding. Native builds of the C++ may differ from WASM through FMA contraction (hypothesis;
    use `-ffp-contract=off`).
12. **Grid self-alignment.** The fork ignores justify/align-self, so Pairdraw wraps those children
    (`grid.ts:105-157`). A taffy port must keep the wrapper, not switch to native self-alignment,
    or positions differ wherever the wrapper's flex rules and grid alignment disagree.
13. **Depth guard.** The 128 limit and its message (`layout.ts:77,416-419`) exist because of WASM stack
    size. A native engine would accept deeper trees, so the guard must be ported as behaviour.
14. **ELK version float.** `^0.12.0` lets an install pick up 0.12.2. Pin the version that made the
    recordings.

## Open questions for the owner

1. Is a C++ dependency (the fork's Yoga, built with `cc`) acceptable in the "pure Rust" app for
   the parity phase, with taffy as a later and deliberately re-recorded switch? Recommendation:
   yes.
2. May layout diffs use a float tolerance (for example 1e-4 px), or must they match exactly?
   Exact matching makes the binding mandatory and needs `-ffp-contract=off`. A tolerance needs owner
   approval under the no-loosening rule.
3. ELK: embed elkjs in QuickJS inside the Rust app, or keep arrange in a JS sidecar until a later
   decision? Note that elkjs is EPL-2.0/GPL-3.0.

## Sources

- Pairdraw (worktree `003ed1ce49`): `packages/core/src/layout.ts`,
  `packages/core/src/layout/{yoga-helpers,grid,flow-edges,axis-sizing,strokes,apply,text-measurement,
  text-auto-resize,shape-with-text,mutations}.ts`, `packages/core/src/layout/arrange/{boxes,elk,layers}.ts`,
  `packages/scene-graph/src/resize.ts`, `packages/core/package.json:249,275`.
- Fork package: `node_modules/.bun/@open-pencil+yoga-layout@3.3.0-grid.3/node_modules/@open-pencil/yoga-layout/`
  (`package.json`, `README.md`, `src/wrapAssembly.ts`, `src/generated/YGEnums.ts`). npm metadata via
  `npm view @open-pencil/yoga-layout` (2026-12-09).
- Yoga C++ at `d96884e7105fdef998a64a89f1d3cf775eb38efd`:
  https://github.com/react/yoga/tree/d96884e7105fdef998a64a89f1d3cf775eb38efd: `yoga/config/Config.h`,
  `yoga/style/Style.h`, `yoga/style/GridTrack.h`, `yoga/YGNodeStyle.cpp`,
  `yoga/algorithm/PixelGrid.cpp`, `yoga/algorithm/Baseline.cpp`, `yoga/algorithm/grid/TrackSizing.h`.
  Compare: https://github.com/react/yoga/compare/main...d96884e7105fdef998a64a89f1d3cf775eb38efd.
  PR https://github.com/react/yoga/pull/1865. Upstream commit log of `main` (2026-12-09). Tags (latest v3.2.1).
- taffy 0.16.1: https://docs.rs/taffy/0.16.1 (`src/style/mod.rs`),
  https://github.com/DioxusLabs/taffy/blob/v0.16.1/CHANGELOG.md, `src/compute/flexbox.rs`,
  `src/compute/common/alignment.rs`, `src/tree/taffy_tree.rs` at tag v0.16.1.
  PR https://github.com/DioxusLabs/taffy/pull/1213. crates.io API (2026-12-09).
- `yoga` 0.5.0: https://github.com/bschwind/yoga-rs (`Cargo.toml`, `.gitmodules`, `CHANGELOG.md`).
  `yoga-rs` 0.1.0: crates.io metadata only.
- ELK alternatives: crates.io API for `rust-sugiyama` 0.4.0
  (https://github.com/paddison/rust-sugiyama README), `layout-rs` 0.1.3, `dagre-rs` 0.1.0, `egraph-rs`
  6.0.0-rc.4, and `rquickjs` 0.15.0. elkjs 0.12.0 installed `package.json`. eclipse-elk/elk#1211 (cited
  in Pairdraw `boxes.ts`, not re-read).

DONE
