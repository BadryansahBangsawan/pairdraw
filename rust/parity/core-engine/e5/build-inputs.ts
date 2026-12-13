/**
 * Writes `e5/inputs.jsonl` for the E5 driver (`../e5.ts`): one
 * `{"fn":"runEditorE5Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts, each naming the `file:line` of the editor code it reaches (under
 *    `packages/core/src/editor/`) and the thrown errors it provokes;
 * 2. generated scripts (mulberry32, seed `SEED`): a document of frames and rectangles, then random
 *    alignment, guide, scale and shape operations, undo and redo, each script ending with the
 *    editor state, the events and the layers involved.
 *
 * Avoided on purpose (Yoga against taffy, `rust/research/layout-diffs-e2.md`): no operation that
 * lays a layer out reaches an auto-layout parent (the read-only `can*` checks and the refusals
 * that return before any layout do), so frames keep `layoutMode` NONE. The output is a pure
 * function of this file: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/core-engine/e5/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { crc32 } from 'node:zlib'

const SEED = 20261216
const GENERATED = 500
const GENERATED_LENGTH = 24

type Op = Record<string, unknown>

const P = '0:2'
const node = (type: string, parent: string, overrides: Op = {}): Op => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const frame = (parent: string, x: number, y: number, w = 100, h = 60, extra: Op = {}): Op =>
  node('FRAME', parent, { x, y, width: w, height: h, ...extra })
const rect = (parent: string, x: number, y: number, w = 20, h = 10, extra: Op = {}): Op =>
  node('RECTANGLE', parent, { x, y, width: w, height: h, ...extra })
const text = (parent: string, x: number, y: number, value: string, extra: Op = {}): Op =>
  node('TEXT', parent, { x, y, width: 60, height: 14, text: value, ...extra })
const upd = (id: string, changes: Op): Op => ({ op: 'updateNode', id, changes })
const select = (...ids: string[]): Op => ({ op: 'select', ids })
const get = (id: string): Op => ({ op: 'editorGetNode', id })
const END: Op[] = [{ op: 'editorState' }, { op: 'editorEventLog' }, { op: 'editorEvents' }]
const T = (...ops: Op[]): Op[] => [{ op: 'editorCreate' }, ...ops]
const UNDO: Op = { op: 'undoAction' }
const REDO: Op = { op: 'redoAction' }
const solid = (r: number, g: number, b: number, a = 1, opacity = 1, visible = true): Op => ({
  type: 'SOLID',
  color: { r, g, b, a },
  opacity,
  visible
})

const HAND: Op[][] = []
const hand = (...ops: Op[]): void => {
  HAND.push(T(...ops, ...END))
}

/** Three rectangles of different sizes spread over the page: 0:3, 0:4, 0:5. */
const THREE: Op[] = [
  rect(P, 10, 10, 20, 10),
  rect(P, 100, 40, 30, 50),
  rect(P, 60, 200, 10, 10)
]

// --- Align (alignment.ts:213) -------------------------------------------------------------------
// One layer against its parent (alignSingleNode, :30-:54), each axis and edge, in a frame and on
// the page (a page is a parent too, with a box of its own: :36).
for (const axis of ['horizontal', 'vertical']) {
  for (const align of ['min', 'center', 'max']) {
    hand(
      frame(P, 50, 70, 200, 120),
      rect('0:3', 30, 20, 40, 25),
      { op: 'editorAlignNodes', ids: ['0:4'], axis, align },
      get('0:4'),
      UNDO,
      get('0:4'),
      REDO,
      get('0:4'),
      { op: 'editorAlignNodes', ids: ['0:3'], axis, align },
      get('0:3')
    )
  }
}
// A rotated layer lines up by its drawn box (:35, :65); a rotated parent maps the move through its
// inverse (parentLocalDelta, :90-:98); a flipped one too.
hand(
  frame(P, 50, 70, 200, 120, { rotation: 30 }),
  rect('0:3', 30, 20, 40, 25, { rotation: 15 }),
  rect('0:3', 90, 60, 40, 25, { flipX: true }),
  { op: 'editorAlignNodes', ids: ['0:4'], axis: 'horizontal', align: 'max' },
  { op: 'editorAlignNodes', ids: ['0:5'], axis: 'vertical', align: 'center' },
  { op: 'editorAlignNodes', ids: ['0:4', '0:5'], axis: 'vertical', align: 'min' },
  get('0:4'),
  get('0:5'),
  UNDO,
  UNDO,
  UNDO,
  get('0:4'),
  REDO,
  REDO
)
// Several layers against their joint box (alignMultipleNodes, :56-:76), in every direction, with
// a repeated id (moved twice), an id that does not exist (:221) and no ids at all (:207).
for (const axis of ['horizontal', 'vertical']) {
  for (const align of ['min', 'center', 'max']) {
    hand(
      ...THREE,
      { op: 'editorAlignNodes', ids: ['0:3', '0:4', '0:5'], axis, align },
      get('0:3'),
      get('0:4'),
      get('0:5'),
      UNDO,
      get('0:4'),
      REDO,
      { op: 'editorAlignNodes', ids: ['0:3', '0:3', 'missing', '0:5'], axis, align },
      get('0:3'),
      { op: 'editorAlignNodes', ids: [], axis, align },
      { op: 'editorAlignNodes', ids: ['missing'], axis, align }
    )
  }
}
// A layer inside another selected one moves with it and again by itself (:68).
hand(
  frame(P, 10, 10, 200, 100),
  rect('0:3', 20, 20, 30, 30),
  rect(P, 300, 300, 10, 10),
  { op: 'editorAlignNodes', ids: ['0:3', '0:4', '0:5'], axis: 'horizontal', align: 'center' },
  get('0:4'),
  get('0:5')
)
// A layer that cannot move (locked is not checked: only the parent's layout decides) and an
// absolute child of an auto layout (canPositionNode, :84) take the read-only checks.
hand(
  frame(P, 0, 0, 200, 100, { layoutMode: 'HORIZONTAL' }),
  rect('0:3', 0, 0),
  rect('0:3', 30, 0),
  rect('0:3', 60, 0),
  rect('0:3', 90, 0, 20, 10, { layoutPositioning: 'ABSOLUTE' }),
  { op: 'editorCanDistributeNodes', ids: ['0:4', '0:5', '0:6'] },
  { op: 'editorCanDistributeNodes', ids: ['0:4', '0:5', '0:7'] },
  { op: 'editorCanArrangeNodes', ids: ['0:4', '0:5'] },
  { op: 'editorCanArrangeNodes', ids: ['0:7'] },
  { op: 'editorCanArrangeNodes', ids: ['0:7', 'missing', '0:7'] },
  { op: 'editorSelectionSpacing', ids: ['0:4', '0:5'] },
  { op: 'editorSetSelectionSpacing', ids: ['0:4', '0:5'], gap: 5 },
  { op: 'editorTidyNodes', ids: ['0:4', '0:5'] },
  { op: 'editorPackNodes', ids: ['0:4', '0:5'], axis: 'horizontal' },
  { op: 'editorDistributeNodes', ids: ['0:4', '0:5', '0:6'], axis: 'horizontal' },
  get('0:4')
)

// --- Distribute (alignment.ts:104, :281) -----------------------------------------------------------
for (const axis of ['horizontal', 'vertical']) {
  hand(
    ...THREE,
    rect(P, 300, 120, 15, 15),
    { op: 'editorCanDistributeNodes', ids: ['0:3', '0:4', '0:5', '0:6'] },
    { op: 'editorDistributeNodes', ids: ['0:3', '0:4', '0:5', '0:6'], axis },
    get('0:3'),
    get('0:4'),
    get('0:5'),
    get('0:6'),
    UNDO,
    get('0:5'),
    REDO,
    // Fewer than three do nothing (:281).
    { op: 'editorDistributeNodes', ids: ['0:3', '0:4'], axis },
    { op: 'editorCanDistributeNodes', ids: ['0:3', '0:4'] },
    // Equal starts break by id (:107-:109).
    rect(P, 10, 300, 10, 10),
    rect(P, 10, 320, 10, 10),
    rect(P, 10, 340, 10, 10),
    { op: 'editorDistributeNodes', ids: ['0:9', '0:8', '0:7'], axis },
    get('0:7'),
    get('0:8'),
    get('0:9')
  )
}
// Distributing nested layers maps through each parent (parentLocalDelta) and a rotated parent.
hand(
  frame(P, 20, 20, 300, 200, { rotation: 20 }),
  rect('0:3', 0, 0, 10, 10),
  rect('0:3', 100, 50, 30, 30),
  rect('0:3', 160, 120, 20, 10),
  { op: 'editorDistributeNodes', ids: ['0:4', '0:5', '0:6'], axis: 'horizontal' },
  get('0:4'),
  get('0:5'),
  get('0:6'),
  { op: 'editorDistributeNodes', ids: ['0:4', '0:5', '0:6'], axis: 'vertical' },
  get('0:5')
)

// --- Spacing (alignment.ts:136-:204) ---------------------------------------------------------------
hand(
  rect(P, 0, 0, 20, 10),
  rect(P, 40, 2, 20, 10),
  rect(P, 100, 4, 30, 10),
  { op: 'editorSelectionSpacing', ids: ['0:3', '0:4', '0:5'] },
  { op: 'editorSelectionSpacing', ids: ['0:5', '0:3'] },
  { op: 'editorSetSelectionSpacing', ids: ['0:3', '0:4', '0:5'], gap: 7 },
  get('0:4'),
  get('0:5'),
  { op: 'editorSelectionSpacing', ids: ['0:3', '0:4', '0:5'] },
  UNDO,
  get('0:5'),
  REDO,
  // A column (the vertical row is tried second: :171).
  rect(P, 200, 0, 20, 10),
  rect(P, 202, 40, 20, 10),
  { op: 'editorSelectionSpacing', ids: ['0:6', '0:7'] },
  { op: 'editorSetSelectionSpacing', ids: ['0:6', '0:7'], gap: 3 },
  get('0:7'),
  // Not a row or a column: overlapping, apart on both axes, one layer, missing layers.
  rect(P, 5, 5, 40, 40),
  { op: 'editorSelectionSpacing', ids: ['0:3', '0:8'] },
  { op: 'editorSetSelectionSpacing', ids: ['0:3', '0:8'], gap: 4 },
  rect(P, 300, 300, 10, 10),
  { op: 'editorSelectionSpacing', ids: ['0:3', '0:9'] },
  { op: 'editorSelectionSpacing', ids: ['0:3'] },
  { op: 'editorSelectionSpacing', ids: ['0:3', 'missing'] },
  { op: 'editorSetSelectionSpacing', ids: ['0:3'], gap: 2 }
)
// Rotated layers line up by their drawn boxes; a setSelectionSpacing that moves nothing records
// no step (commitPositionChange, history/position.ts:41).
hand(
  rect(P, 0, 0, 20, 10, { rotation: 20 }),
  rect(P, 60, 0, 20, 10),
  { op: 'editorSelectionSpacing', ids: ['0:3', '0:4'] },
  { op: 'editorSetSelectionSpacing', ids: ['0:3', '0:4'], gap: 100 },
  get('0:4'),
  { op: 'editorSetSelectionSpacing', ids: ['0:3', '0:4'], gap: 100 },
  UNDO,
  get('0:4')
)

// --- Tidy up and pack (alignment.ts:226-:277, tidy.ts) ------------------------------------------
// A single row spaced evenly (tidy.ts:134-:140), a single column, a grid with columns and rows
// lined up at the midrange, an already even grid, and bands that need no respacing.
hand(
  rect(P, 0, 0, 20, 20),
  rect(P, 40, 3, 20, 20),
  rect(P, 130, 1, 20, 20),
  rect(P, 200, 0, 20, 20),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5', '0:6'] },
  get('0:4'),
  get('0:5'),
  UNDO,
  get('0:4'),
  REDO,
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5', '0:6'] }
)
hand(
  rect(P, 0, 0, 20, 20),
  rect(P, 3, 40, 20, 20),
  rect(P, 1, 130, 20, 20),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5'] },
  get('0:4'),
  get('0:5'),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4'] }
)
hand(
  rect(P, 0, 0, 20, 20),
  rect(P, 52, 3, 20, 20),
  rect(P, 2, 61, 20, 20),
  rect(P, 50, 70, 20, 20),
  rect(P, 130, 1, 20, 20),
  rect(P, 125, 66, 20, 20),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5', '0:6', '0:7', '0:8'] },
  get('0:3'),
  get('0:4'),
  get('0:5'),
  get('0:6'),
  get('0:7'),
  get('0:8'),
  UNDO,
  get('0:6')
)
// An even grid stays put; uneven gaps respace (gapsEven, tidy.ts:75).
hand(
  rect(P, 0, 0, 20, 20),
  rect(P, 40, 0, 20, 20),
  rect(P, 0, 40, 20, 20),
  rect(P, 40, 40, 20, 20),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5', '0:6'] },
  get('0:6'),
  UNDO,
  rect(P, 0, 100, 20, 20),
  rect(P, 100, 100, 20, 20),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5', '0:6', '0:7', '0:8'] },
  get('0:7'),
  get('0:8')
)
// A layer inside another chosen layer moves with it (alignment.ts:232).
hand(
  frame(P, 0, 0, 100, 100),
  rect('0:3', 10, 10),
  rect(P, 200, 5, 20, 20),
  rect(P, 400, 7, 20, 20),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5', '0:6'] },
  get('0:3'),
  get('0:4'),
  get('0:6')
)
// Pack both ways, nested layers, and a single layer (refused: two or more are needed).
for (const axis of ['horizontal', 'vertical']) {
  hand(
    ...THREE,
    { op: 'editorPackNodes', ids: ['0:3', '0:4', '0:5'], axis },
    get('0:3'),
    get('0:4'),
    get('0:5'),
    UNDO,
    get('0:4'),
    REDO,
    { op: 'editorPackNodes', ids: ['0:3'], axis },
    { op: 'editorPackNodes', ids: ['0:3', 'missing'], axis },
    { op: 'editorPackNodes', ids: [], axis }
  )
}
hand(
  frame(P, 30, 40, 300, 200, { rotation: 10 }),
  rect('0:3', 10, 10, 30, 30),
  rect('0:3', 100, 90, 30, 30),
  { op: 'editorPackNodes', ids: ['0:4', '0:5'], axis: 'horizontal' },
  get('0:4'),
  get('0:5')
)

// --- Flip and rotate (flip-rotate.ts) -----------------------------------------------------------
for (const axis of ['horizontal', 'vertical']) {
  hand(
    ...THREE,
    { op: 'editorFlipNodes', ids: ['0:3', '0:4'], axis },
    get('0:3'),
    get('0:4'),
    UNDO,
    get('0:3'),
    REDO,
    { op: 'editorFlipNodes', ids: ['0:3'], axis },
    get('0:3'),
    // A repeated id flips twice and records the flipped state as the original (:6-:14).
    { op: 'editorFlipNodes', ids: ['0:5', '0:5', 'missing'], axis },
    get('0:5'),
    UNDO,
    get('0:5'),
    { op: 'editorFlipNodes', ids: [], axis },
    { op: 'editorFlipNodes', ids: ['missing'], axis }
  )
}
hand(
  ...THREE,
  { op: 'editorRotateNodes', ids: ['0:3', '0:4'], degrees: 90 },
  get('0:3'),
  { op: 'editorRotateNodes', ids: ['0:3'], degrees: -135 },
  get('0:3'),
  { op: 'editorRotateNodes', ids: ['0:3'], degrees: 720.5 },
  get('0:3'),
  UNDO,
  get('0:3'),
  UNDO,
  REDO,
  { op: 'editorRotateNodes', ids: ['0:5', '0:5'], degrees: 100 },
  get('0:5'),
  UNDO,
  get('0:5'),
  { op: 'editorRotateNodes', ids: [], degrees: 5 },
  { op: 'editorRotateNodes', ids: ['missing'], degrees: 5 },
  { op: 'editorRotateNodes', ids: ['0:4'], degrees: 0 },
  get('0:4')
)

// --- Guides (guides.ts) -------------------------------------------------------------------------
// Add (:60), move (:70), remove (:85), transfer (:97) on a page and on frames and components, with
// every refusal: not an owner type, a position that is not finite, a guide that is not there.
hand(
  frame(P, 0, 0, 200, 100),
  node('COMPONENT', P, { x: 300, y: 0, width: 50, height: 50 }),
  rect(P, 0, 200),
  { op: 'editorAddGuide', ownerId: P, axis: 'x', position: 50 },
  { op: 'editorAddGuide', ownerId: '0:3', axis: 'y', position: 12.5 },
  { op: 'editorAddGuide', ownerId: '0:4', axis: 'x', position: 5 },
  { op: 'editorAddGuide', ownerId: '0:5', axis: 'x', position: 5 },
  { op: 'editorAddGuide', ownerId: 'missing', axis: 'x', position: 5 },
  { op: 'editorAddGuide', ownerId: '0:1', axis: 'y', position: 5 },
  { op: 'editorAddGuide', ownerId: '0:3', axis: 'y', position: { $num: 'NaN' } },
  { op: 'editorAddGuide', ownerId: '0:3', axis: 'y', position: { $num: 'Infinity' } },
  get(P),
  get('0:3'),
  get('0:4'),
  UNDO,
  get('0:4'),
  REDO,
  get('0:4'),
  { op: 'editorMoveGuide', ownerId: P, guideId: 'guide:00000000-0000-4000-8000-000000000001', position: 80 },
  { op: 'editorMoveGuide', ownerId: P, guideId: 'guide:00000000-0000-4000-8000-000000000001', position: 80 },
  { op: 'editorMoveGuide', ownerId: P, guideId: 'nope', position: 80 },
  { op: 'editorMoveGuide', ownerId: '0:5', guideId: 'nope', position: 80 },
  { op: 'editorMoveGuide', ownerId: P, guideId: 'guide:00000000-0000-4000-8000-000000000001', position: { $num: 'NaN' } },
  get(P),
  UNDO,
  get(P),
  REDO,
  { op: 'editorTransferGuide', fromOwnerId: P, toOwnerId: '0:3', guideId: 'guide:00000000-0000-4000-8000-000000000001', position: 7 },
  { op: 'editorTransferGuide', fromOwnerId: P, toOwnerId: '0:3', guideId: 'guide:00000000-0000-4000-8000-000000000001', position: 7 },
  { op: 'editorTransferGuide', fromOwnerId: '0:3', toOwnerId: '0:5', guideId: 'guide:00000000-0000-4000-8000-000000000002', position: 7 },
  { op: 'editorTransferGuide', fromOwnerId: '0:3', toOwnerId: '0:4', guideId: 'guide:00000000-0000-4000-8000-000000000002', position: { $num: 'NaN' } },
  { op: 'editorTransferGuide', fromOwnerId: '0:3', toOwnerId: '0:4', guideId: 'guide:00000000-0000-4000-8000-000000000002', position: 9 },
  get(P),
  get('0:3'),
  get('0:4'),
  UNDO,
  get('0:3'),
  get('0:4'),
  REDO,
  { op: 'editorRemoveGuide', ownerId: '0:4', guideId: 'guide:00000000-0000-4000-8000-000000000002' },
  { op: 'editorRemoveGuide', ownerId: '0:4', guideId: 'guide:00000000-0000-4000-8000-000000000002' },
  { op: 'editorRemoveGuide', ownerId: '0:5', guideId: 'x' },
  { op: 'editorRemoveGuide', ownerId: 'missing', guideId: 'x' },
  get('0:4'),
  UNDO,
  get('0:4'),
  REDO,
  get('0:4')
)

// --- Document colours (document-colors.ts) and selection colours (selection/colors.ts) ---------
const red = solid(1, 0, 0)
const blue = solid(0, 0, 1)
const many = Array.from({ length: 52 }, (_, i) =>
  rect(P, i * 3, 0, 2, 2, { fills: [solid(i / 60, (i * 7) % 11 / 11, 0.25)] })
)
hand(
  frame(P, 0, 0, 100, 100, { fills: [red, blue, solid(1, 0, 0, 0.5)], strokes: [{ ...red, weight: 1, align: 'INSIDE' }] }),
  rect('0:3', 1, 1, 10, 10, { fills: [red, { ...red, visible: false }, { type: 'GRADIENT_LINEAR', gradientStops: [], gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }, opacity: 1, visible: true, color: { r: 0, g: 1, b: 0, a: 1 } }] }),
  rect('0:3', 1, 1, 10, 10, { visible: false, fills: [solid(0, 1, 0)] }),
  rect('0:3', 1, 1, 10, 10, { fillStyleId: 's1', fills: [solid(0.3, 0.3, 0.3)], strokes: [{ ...solid(0.9, 0.1, 0.1), weight: 2, align: 'CENTER' }] }),
  rect('0:3', 1, 1, 10, 10, { strokeStyleId: 's2', fills: [solid(0.2, 0.2, 0.2)], strokes: [{ ...solid(0.8, 0.1, 0.1), weight: 2, align: 'CENTER' }] }),
  rect('0:3', 1, 1, 10, 10, { boundVariables: { 'fills/0/color': 'v1' }, fills: [solid(0.5, 0.5, 0.5), solid(0.6, 0.6, 0.6)] }),
  rect('0:3', 1, 1, 10, 10, { boundVariables: { 'fills/0/color': '' }, fills: [solid(0.55, 0.55, 0.55)] }),
  { op: 'documentColors', pageId: P },
  { op: 'documentColors', pageId: 'missing' },
  { op: 'selectionColors', ids: ['0:3'] },
  { op: 'selectionColors', ids: ['0:4', '0:4', 'missing', '0:7'] },
  { op: 'selectionColors', ids: [] },
  { op: 'selectionColorsShown', ids: ['0:3'] },
  { op: 'selectionColorsShown', ids: ['0:4'] },
  { op: 'selectionColorsShown', ids: ['0:4', '0:7'] },
  { op: 'selectionColorsShown', ids: ['0:4', '0:5'] },
  { op: 'selectionColorsShown', ids: ['0:4', '0:5', '0:8'] },
  { op: 'replaceSelectionColor', ids: ['0:3'], from: { color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1 }, to: { color: { r: 0, g: 1, b: 1, a: 1 }, opacity: 0.5 } },
  { op: 'replaceSelectionColor', ids: ['0:3'], from: { color: { r: 0.4, g: 0.4, b: 0.4, a: 1 }, opacity: 1 }, to: { color: { r: 0, g: 1, b: 1, a: 1 }, opacity: 0.5 } }
)
hand(...many, { op: 'documentColors', pageId: P }, { op: 'selectionColors', ids: many.map((_, i) => `0:${i + 3}`) })
// --- Scale (scale/actions.ts, scale/rescale.ts) -------------------------------------------------
const SCALE_DOC: Op[] = [
  frame(P, 20, 30, 200, 100, { cornerRadius: 4, strokeWeight: 2, strokes: [{ ...solid(0, 0, 0), weight: 2, align: 'INSIDE' }] }),
  rect('0:3', 10, 10, 40, 30, { cornerRadius: 3 }),
  text('0:3', 60, 10, 'hello', { fontSize: 14 }),
  rect(P, 300, 50, 50, 50, { rotation: 20 }),
  rect(P, 400, 20, 30, 30, { locked: true }),
  node('ELLIPSE', P, { x: 450, y: 20, width: 30, height: 30, flipX: true })
]
for (const anchor of [undefined, 'top-left', 'top', 'top-right', 'left', 'center', 'right', 'bottom-left', 'bottom', 'bottom-right', { x: 100, y: 50 }]) {
  hand(
    ...SCALE_DOC,
    { op: 'editorScaleNodes', ids: ['0:3', '0:6'], factor: 2, ...(anchor === undefined ? {} : { anchor }) },
    get('0:3'),
    get('0:4'),
    get('0:5'),
    get('0:6'),
    UNDO,
    get('0:3'),
    get('0:6'),
    REDO,
    get('0:3')
  )
}
hand(
  ...SCALE_DOC,
  // Locked layers, layers below a listed one and layers that cannot scale are left alone.
  { op: 'editorScaleNodes', ids: ['0:3', '0:4', '0:5', '0:7', '0:8'], factor: 1.5, anchor: 'center' },
  get('0:4'),
  get('0:7'),
  get('0:8'),
  { op: 'editorScaleNodes', ids: ['0:7'], factor: 3 },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 1 },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 0 },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: -2 },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: { $num: 'NaN' } },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: { $num: 'Infinity' } },
  { op: 'editorScaleNodes', ids: ['missing'], factor: 2 },
  { op: 'editorScaleNodes', ids: [], factor: 2 },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 0.001 },
  get('0:3'),
  select('0:3', '0:6'),
  { op: 'editorScaleSelectionBounds' },
  select('0:7'),
  { op: 'editorScaleSelectionBounds' },
  select(),
  { op: 'editorScaleSelectionBounds' }
)
// A session: each update scales from the layers as they were when it began (rescale.ts:104), so
// two updates do not compound; commit is one step, cancel puts everything back.
hand(
  ...SCALE_DOC,
  { op: 'editorBeginScale', ids: ['0:3', '0:6'] },
  { op: 'scaleUpdate', factor: 2 },
  get('0:3'),
  { op: 'scaleUpdate', factor: 3, anchor: 'bottom-right' },
  get('0:3'),
  get('0:4'),
  { op: 'scaleUpdate', factor: 0.001, anchor: { x: 5, y: 5 } },
  get('0:3'),
  { op: 'scaleCommit' },
  { op: 'scaleUpdate', factor: 5 },
  get('0:3'),
  UNDO,
  get('0:3'),
  REDO,
  { op: 'editorBeginScale', ids: ['0:3'], label: 'Zoom' },
  { op: 'scaleUpdate', factor: 4 },
  { op: 'scaleCancel' },
  get('0:3'),
  { op: 'editorBeginScale', ids: ['0:7'] },
  { op: 'scaleUpdate', factor: 4 },
  { op: 'scaleCommit' },
  { op: 'editorBeginScale', ids: ['0:3'] },
  { op: 'scaleUpdate', factor: { $num: 'NaN' } },
  { op: 'scaleCancel' },
  { op: 'scaleUpdate', factor: 2 },
  { op: 'scaleCommit' },
  get('0:3')
)

// A rotation of Number.MAX_VALUE gives non-finite bounds: tidy then sorts with a NaN comparator, so
// the order depends on V8's sort algorithm.
hand(
  node('RECTANGLE', '0:2', { x: 37, y: 27, width: 21, height: 41 }),
  node('FRAME', '0:2', { x: 0, y: 129, width: 80, height: 87, rotation: Number.MAX_VALUE }),
  node('FRAME', '0:2', { x: 239, y: 7, width: 71, height: 33 }),
  { op: 'editorTidyNodes', ids: ['0:3', '0:4', '0:5'] },
  { op: 'editorTidyNodes', ids: ['0:5', '0:4', '0:3', '0:4'] },
  { op: 'editorPackNodes', ids: ['0:3', '0:4', '0:5'], axis: 'horizontal' },
  { op: 'editorGetNode', id: '0:3' },
  { op: 'editorGetNode', id: '0:4' },
  { op: 'editorGetNode', id: '0:5' }
)

// --- Shapes with text and stickies (shapes/with-text.ts, stickies.ts) ----------------------------
const KINDS = [
  'SQUARE', 'ELLIPSE', 'DIAMOND', 'TRIANGLE_UP', 'TRIANGLE_DOWN', 'ROUNDED_RECTANGLE',
  'PARALLELOGRAM_RIGHT', 'PARALLELOGRAM_LEFT', 'ENG_DATABASE', 'ENG_QUEUE', 'ENG_FILE', 'ENG_FOLDER',
  'TRAPEZOID', 'PREDEFINED_PROCESS', 'SHIELD', 'DOCUMENT_SINGLE', 'DOCUMENT_MULTIPLE', 'MANUAL_INPUT',
  'HEXAGON', 'CHEVRON', 'PENTAGON', 'OCTAGON', 'STAR', 'PLUS', 'ARROW_LEFT', 'ARROW_RIGHT',
  'SUMMING_JUNCTION', 'OR', 'SPEECH_BUBBLE', 'INTERNAL_STORAGE'
]
const SIZES: [number, number][] = [[176, 176], [320, 120], [60, 40], [400, 300], [90, 220]]
KINDS.forEach((kind, i) => {
  const [w, h] = SIZES[i % SIZES.length]
  hand(
    { op: 'editorSetShapeWithTextKind', kind },
    { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 10 + i, y: 20, w, h },
    get('0:3'),
    get('0:4'),
    UNDO,
    get('0:3'),
    REDO,
    get('0:3'),
    get('0:4'),
    { op: 'editorChangeShapesWithTextKind', ids: ['0:3'], kind: KINDS[(i + 7) % KINDS.length] },
    get('0:3'),
    get('0:4'),
    UNDO,
    get('0:3')
  )
})
// A label with text grows the shape to hold it, and a shape whose height was set keeps it.
for (const kind of ['SQUARE', 'ELLIPSE', 'DIAMOND', 'ENG_DATABASE', 'SUMMING_JUNCTION', 'TRIANGLE_UP']) {
  for (const label of ['Hi', 'A longer label that has to wrap over several lines of the shape', '']) {
    hand(
      { op: 'editorSetShapeWithTextKind', kind },
      { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 0, y: 0, w: 120, h: 80 },
      upd('0:4', { text: label }),
      { op: 'editorSetShapesWithTextTextSize', ids: ['0:3'], size: 'large' },
      get('0:3'),
      get('0:4'),
      { op: 'editorSetShapesWithTextTextSize', ids: ['0:3'], size: 'huge' },
      get('0:3'),
      UNDO,
      get('0:3'),
      get('0:4'),
      REDO,
      { op: 'editorScaleNodes', ids: ['0:3'], factor: 1.5, anchor: 'center' },
      get('0:3'),
      get('0:4')
    )
  }
}
hand(
  { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 0, y: 0, w: 120, h: 80 },
  upd('0:4', { text: 'A label that is far too long to fit the box of a shape that keeps its height' }),
  { op: 'editorResizeFrameToPreset', id: '0:3', preset: { name: 'P', width: 100, height: 50 } },
  { op: 'editorSetShapesWithTextTextSize', ids: ['0:3'], size: 'extraLarge' },
  get('0:3'),
  get('0:4')
)
// Degenerate sizes the fuzz found: Yoga lays a negative, infinite or NaN size out as auto and an
// infinite edge, gap, limit or offset as unset, so a shape with such a size hugs its label.
const DEGENERATE: [number, number][] = [
  [320, -2.5], [120, -7.5], [94, -1], [120, -0.001], [120, -1e300], [120, 0], [120, 5e-324],
  [-5, 40], [0, 40], [5e-324, 138], [1.7976931348623157e308, 80], [221, 1.7976931348623157e308],
  [1.7976931348623157e308, 1.7976931348623157e308]
]
for (const kind of ['SQUARE', 'ELLIPSE', 'SUMMING_JUNCTION', 'ENG_DATABASE', 'STAR', 'PREDEFINED_PROCESS']) {
  for (const [w, h] of DEGENERATE) {
    hand(
      { op: 'editorSetShapeWithTextKind', kind },
      { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 11, y: 20, w, h },
      get('0:3'),
      upd('0:4', { text: 'Hi' }),
      { op: 'editorSetShapesWithTextTextSize', ids: ['0:3'], size: 'large' },
      get('0:3'),
      get('0:4'),
      { op: 'editorChangeShapesWithTextKind', ids: ['0:3'], kind: 'ENG_DATABASE' },
      get('0:3'),
      get('0:4'),
      UNDO,
      get('0:3'),
      REDO,
      { op: 'editorScaleNodes', ids: ['0:3'], factor: 1.5, anchor: 'center' },
      get('0:3'),
      get('0:4'),
      ...END
    )
  }
}
// A pencil stroke with a point at Number.MAX_VALUE: the vector's bounds are infinite.
hand(
  frame(P, 91, 16, 300, 300),
  { op: 'editorPencilBegin', x: 5, y: 271 },
  { op: 'editorPencilAddPoint', x: 1.7976931348623157e308, y: 34, straight: true },
  { op: 'editorPencilAddPoint', x: 246, y: 188 },
  { op: 'editorPencilAddPoint', x: 235, y: 43 },
  { op: 'editorPencilCommit' },
  ...END,
  get('0:3'),
  get('0:4')
)
// Colours, fill modes and outlines.
const NAMES = ['black', 'red', 'white', 'lightBlue', 'yellow', 'gray']
for (const name of NAMES) {
  for (const mode of ['fill', 'transparent', 'none']) {
    hand(
      { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 0, y: 0, w: 120, h: 80 },
      { op: 'editorSetShapesWithTextColor', ids: ['0:3'], name },
      get('0:3'),
      get('0:4'),
      { op: 'editorSetShapesWithTextFillMode', ids: ['0:3'], mode },
      get('0:3'),
      get('0:4'),
      { op: 'editorSetShapesWithTextColor', ids: ['0:3'], name: 'green' },
      get('0:3'),
      UNDO,
      UNDO,
      get('0:3'),
      REDO,
      get('0:3')
    )
  }
  hand(
    { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 0, y: 0, w: 120, h: 80 },
    { op: 'editorSetShapesWithTextLineColor', ids: ['0:3'], name },
    get('0:3'),
    { op: 'editorSetShapesWithTextLineStyle', ids: ['0:3'], style: 'dashed' },
    get('0:3'),
    { op: 'editorSetShapesWithTextLineStyle', ids: ['0:3'], style: 'none' },
    get('0:3'),
    { op: 'editorSetShapesWithTextLineStyle', ids: ['0:3'], style: 'solid' },
    get('0:3'),
    UNDO,
    get('0:3')
  )
}
// A shape with no solid fill, one with no fill, and layers that are not shapes with text.
hand(
  { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 0, y: 0, w: 120, h: 80 },
  upd('0:3', { fills: [] }),
  { op: 'editorSetShapesWithTextColor', ids: ['0:3'], name: 'red' },
  { op: 'editorSetShapesWithTextFillMode', ids: ['0:3'], mode: 'fill' },
  get('0:3'),
  upd('0:3', { fills: [solid(0.3, 0.2, 0.1)] }),
  { op: 'editorSetShapesWithTextFillMode', ids: ['0:3'], mode: 'transparent' },
  get('0:3'),
  { op: 'editorSetShapesWithTextLineColor', ids: ['0:3', 'missing', '0:4'], name: 'blue' },
  get('0:3'),
  rect(P, 5, 5),
  { op: 'editorChangeShapesWithTextKind', ids: ['0:5', 'missing'], kind: 'STAR' },
  { op: 'editorSetShapesWithTextColor', ids: ['0:5'], name: 'red' },
  get('0:5')
)
hand(
  { op: 'editorSetShapeWithTextKind', kind: 'NOT_A_KIND' },
  { op: 'editorSetShapesWithTextColor', ids: ['0:3'], name: 'mauve' },
  { op: 'editorSetShapesWithTextFillMode', ids: ['0:3'], mode: 'half' },
  { op: 'editorSetShapesWithTextLineStyle', ids: ['0:3'], style: 'dotted' },
  { op: 'editorSetShapesWithTextTextSize', ids: ['0:3'], size: 'tiny' }
)
// Shapes with text in auto layout, and read-only.
hand(
  frame(P, 0, 0, 400, 300, { layoutMode: 'HORIZONTAL', itemSpacing: 10 }),
  { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 0, y: 0, w: 120, h: 80, parentId: '0:3' },
  upd('0:5', { text: 'Wrapped text inside the shape in the row' }),
  { op: 'editorSetShapesWithTextTextSize', ids: ['0:4'], size: 'medium' },
  get('0:3'),
  get('0:4'),
  get('0:5')
)
hand(
  { op: 'setReadOnly', readOnly: true },
  { op: 'editorSetShapeWithTextKind', kind: 'STAR' },
  { op: 'editorCreateStickyNote', parentId: P, x: 100, y: 100 },
  { op: 'editorSetStickyColor', ids: ['0:3'], color: { r: 1, g: 0, b: 0, a: 1 } },
  { op: 'editorChangeShapesWithTextKind', ids: ['0:3'], kind: 'STAR' }
)
// Stickies.
for (const [x, y] of [[100, 100], [0, 0], [333.5, 17.25]]) {
  hand(
    { op: 'editorCreateStickyNote', parentId: P, x, y },
    get('0:3'),
    get('0:4'),
    get('0:5'),
    UNDO,
    get('0:3'),
    REDO,
    get('0:3'),
    { op: 'editorSetStickyColor', ids: ['0:3'], color: { r: 1, g: 0.5, b: 0.25, a: 1 } },
    get('0:3'),
    { op: 'editorCreateStickyNote', parentId: P, x: 500, y: 100 },
    get('0:6'),
    { op: 'editorSetStickyTextSize', ids: ['0:3', '0:6'], size: 'large' },
    get('0:4'),
    get('0:3'),
    { op: 'editorSetStickyAuthorVisible', ids: ['0:3'], visible: false },
    get('0:5'),
    UNDO,
    get('0:5'),
    { op: 'editorScaleStickyNote', id: '0:3', scale: 1.5, x: 10, y: 20 },
    get('0:3'),
    get('0:4'),
    get('0:5'),
    UNDO,
    get('0:3'),
    REDO,
    { op: 'editorSetStickyWide', id: '0:3', wide: true },
    get('0:3'),
    { op: 'editorSetStickyWide', id: '0:3', wide: false, anchor: 'right' },
    get('0:3'),
    { op: 'editorSetStickyWide', id: '0:3', wide: false, anchor: 'right' },
    { op: 'editorSetStickyWide', id: '0:6', wide: true, anchor: 'right' },
    get('0:6'),
    UNDO,
    get('0:6'),
    { op: 'editorAlignNodes', ids: ['0:3', '0:6'], axis: 'horizontal', align: 'center' },
    get('0:3')
  )
}
hand(
  frame(P, 0, 0, 500, 400),
  { op: 'editorCreateStickyNote', parentId: '0:3', x: 50, y: 60 },
  { op: 'editorSetStickyColor', ids: ['0:4', 'missing', '0:3'], color: { r: 0, g: 1, b: 0, a: 1 } },
  { op: 'editorCreateStickyNote', parentId: '0:3', x: 90, y: 60 },
  get('0:4'),
  get('0:3'),
  { op: 'editorScaleStickyNote', id: '0:3', scale: 2, x: 0, y: 0 },
  { op: 'editorSetStickyWide', id: 'missing', wide: true },
  { op: 'editorSetStickyAuthorVisible', ids: ['0:4'], visible: 'yes' },
  { op: 'editorSetStickyTextSize', ids: ['0:4'], size: 'tiny' },
  { op: 'editorSetStickyWide', id: '0:4', wide: true, anchor: 'middle' }
)

// --- Connectors (connectors/{attach,draw,style}.ts) -----------------------------------------------
const TWO: Op[] = [rect(P, 0, 0, 100, 60), rect(P, 300, 200, 100, 60)]
const draw = (x1: number, y1: number, x2: number, y2: number, mods: Op = {}): Op[] => [
  { op: 'editorConnectorBegin', x: x1, y: y1, ...mods },
  { op: 'editorConnectorDrag', x: (x1 + x2) / 2, y: (y1 + y2) / 2, ...mods },
  { op: 'editorConnectorRelease', x: x2, y: y2, moved: true, ...mods }
]
// Every magnet: the centre, each side inside and outside the outline, far away, and the keys.
for (const [x, y] of [[50, 30], [50, 2], [98, 30], [50, 58], [2, 30], [50, -6], [106, 30], [-30, -30], [20, 40]]) {
  for (const mods of [{}, { pin: true }, { centre: true }]) {
    hand(
      ...TWO,
      ...draw(x, y, 350, 230, mods),
      get('0:5'),
      get('0:6'),
      get('0:7'),
      get('0:8'),
      UNDO,
      get('0:5'),
      REDO,
      get('0:5')
    )
  }
}
// To a free point, to a layer inside a frame and a section, to a group, and to a locked one.
hand(
  ...TWO,
  ...draw(50, 30, 700, 700),
  get('0:5'),
  { op: 'editorConnectorHover', x: 350, y: 230 },
  { op: 'editorConnectorHover', x: 5000, y: 230, pin: true }
)
hand(
  frame(P, 0, 0, 500, 400),
  rect('0:3', 20, 20, 80, 50),
  rect('0:3', 300, 250, 80, 50),
  ...draw(60, 45, 340, 275),
  get('0:6'),
  { op: 'editorSetConnectorLineType', ids: ['0:6'], lineType: 'STRAIGHT' },
  get('0:6')
)
hand(
  node('SECTION', P, { x: 0, y: 0, width: 400, height: 320 }),
  rect('0:3', 20, 20, 80, 50),
  ...draw(300, 100, 60, 45),
  get('0:5'),
  ...draw(200, 160, 215, 175),
  get('0:9'),
  ...draw(0, 160, 40, 45),
  ...draw(396, 316, 395, 100)
)
hand(
  node('GROUP', P, { x: 0, y: 0, width: 200, height: 100 }),
  rect('0:3', 20, 20, 80, 50),
  rect(P, 300, 300, 50, 50, { locked: true }),
  rect(P, 300, 100, 50, 50, { visible: false }),
  ...draw(60, 45, 325, 325),
  get('0:7'),
  ...draw(60, 45, 325, 125),
  get('0:8')
)
// Click, then click again: the line follows the pointer between.
hand(
  ...TWO,
  { op: 'editorConnectorBegin', x: 50, y: 30 },
  { op: 'editorConnectorRelease', x: 50, y: 30, moved: false },
  { op: 'editorConnectorHover', x: 200, y: 100 },
  { op: 'editorConnectorHover', x: 350, y: 230 },
  { op: 'editorConnectorRelease', x: 350, y: 230, moved: false },
  get('0:5'),
  get('0:6'),
  UNDO,
  get('0:5'),
  REDO,
  get('0:5')
)
hand(
  ...TWO,
  { op: 'select', ids: ['0:3'] },
  { op: 'editorConnectorBegin', x: 50, y: 30 },
  { op: 'editorConnectorDrag', x: 200, y: 100 },
  { op: 'editorConnectorDrag', x: 350, y: 230 },
  get('0:5'),
  { op: 'editorConnectorCancel' },
  get('0:5'),
  { op: 'editorConnectorRelease', x: 1, y: 1, moved: true },
  { op: 'editorConnectorDrag', x: 1, y: 1 },
  { op: 'editorConnectorCancel' }
)
// Styling.
for (const lineType of ['CURVED', 'ELBOWED', 'STRAIGHT']) {
  hand(
    ...TWO,
    ...draw(50, 30, 350, 230),
    { op: 'editorSetConnectorLineType', ids: ['0:5'], lineType },
    get('0:5'),
    get('0:6'),
    { op: 'editorSetConnectorLineType', ids: ['0:5', 'missing', '0:3'], lineType: 'ELBOWED' },
    get('0:5'),
    UNDO,
    get('0:5'),
    REDO
  )
}
hand(
  ...TWO,
  ...draw(50, 30, 350, 230),
  { op: 'editorSetConnectorCap', ids: ['0:5'], end: 'start', cap: 'CIRCLE_FILLED' },
  { op: 'editorSetConnectorCap', ids: ['0:5'], end: 'end', cap: 'DIAMOND_FILLED' },
  get('0:5'),
  { op: 'editorSetConnectorColor', ids: ['0:5'], name: 'red' },
  get('0:6'),
  { op: 'editorSetConnectorThick', ids: ['0:5'], thick: true },
  get('0:6'),
  { op: 'editorSetConnectorDashed', ids: ['0:5'], dashed: true },
  get('0:6'),
  { op: 'editorSetConnectorColor', ids: ['0:5'], name: 'blue' },
  get('0:6'),
  { op: 'editorSetConnectorThick', ids: ['0:5'], thick: false },
  get('0:6'),
  { op: 'editorSetConnectorDashed', ids: ['0:5'], dashed: false },
  get('0:6'),
  UNDO,
  UNDO,
  get('0:6'),
  REDO,
  get('0:6'),
  { op: 'editorSetConnectorDashed', ids: ['0:3'], dashed: true }
)
// A connector moved as a whole takes its free ends along, and the move joins the next step.
hand(
  ...TWO,
  ...draw(150, 130, 600, 600),
  { op: 'editorUpdateNode', id: '0:5', changes: { x: 40, y: 20 } },
  get('0:5'),
  { op: 'editorSetConnectorThick', ids: ['0:5'], thick: true },
  UNDO,
  get('0:5'),
  UNDO,
  get('0:5'),
  REDO,
  REDO,
  get('0:5'),
  { op: 'editorUpdateNode', id: '0:5', changes: { x: 'NaN-not-a-number' } }
)
// Dragging a connector's line: an elbow segment, a curve, the label.
for (const lineType of ['ELBOWED', 'CURVED', 'STRAIGHT']) {
  for (const part of [{ kind: 'segment', index: 0 }, { kind: 'segment', index: 1 }, { kind: 'segment', index: 2 }, { kind: 'segment', index: 9 }, { kind: 'segment', index: -1 }, { kind: 'segment', index: 0.30000000000000004 }, { kind: 'segment', index: 1.5 }, { kind: 'segment', index: 0.9999999999999999 }, { kind: 'segment', index: { $num: 'NaN' } }, { kind: 'curve' }, { kind: 'label' }]) {
    hand(
      ...TWO,
      ...draw(50, 30, 350, 230),
      { op: 'editorSetConnectorLineType', ids: ['0:5'], lineType },
      get('0:5'),
      { op: 'editorConnectorLineBegin', connectorId: '0:5', part, x: 200, y: 130 },
      { op: 'editorConnectorLineDrag', x: 230, y: 90 },
      get('0:5'),
      { op: 'editorConnectorLineDrag', x: 260, y: 160 },
      { op: 'editorConnectorLineCommit' },
      get('0:5'),
      get('0:6'),
      UNDO,
      get('0:5'),
      REDO,
      { op: 'editorEventLog' }
    )
  }
}
hand(
  ...TWO,
  ...draw(50, 30, 350, 230),
  { op: 'editorConnectorLineBegin', connectorId: '0:5', part: { kind: 'curve' }, x: 1, y: 1 },
  { op: 'editorConnectorLineDrag', x: 40, y: 40 },
  { op: 'editorConnectorLineCancel' },
  get('0:5'),
  { op: 'editorConnectorLineBegin', connectorId: 'missing', part: { kind: 'label' }, x: 1, y: 1 },
  { op: 'editorConnectorLineDrag', x: 40, y: 40 },
  { op: 'editorConnectorLineCommit' }
)

// Dragging an end: onto a layer, free, to the other end's layer (kept), cancelled.
hand(
  ...TWO,
  rect(P, 150, 300, 60, 40),
  ...draw(50, 30, 350, 230),
  { op: 'editorConnectorEndpointBegin', connectorId: '0:6', end: 'end' },
  { op: 'editorConnectorEndpointDrag', x: 180, y: 320 },
  get('0:6'),
  { op: 'editorConnectorEndpointDrag', x: 600, y: 600 },
  get('0:6'),
  { op: 'editorConnectorEndpointCommit' },
  get('0:6'),
  get('0:7'),
  UNDO,
  get('0:6'),
  REDO,
  { op: 'editorConnectorEndpointBegin', connectorId: '0:6', end: 'start' },
  { op: 'editorConnectorEndpointDrag', x: 180, y: 320, centre: true },
  get('0:6'),
  { op: 'editorConnectorEndpointCancel' },
  get('0:6'),
  { op: 'editorConnectorEndpointBegin', connectorId: 'missing', end: 'start' },
  { op: 'editorConnectorEndpointDrag', x: 1, y: 1 },
  { op: 'editorConnectorEndpointCommit' }
)
// An end dropped on the layer its other end joins: FigJam deletes the connector, one undo step.
hand(
  ...TWO,
  ...draw(50, 30, 350, 230),
  { op: 'editorConnectorEndpointBegin', connectorId: '0:6', end: 'end' },
  { op: 'editorConnectorEndpointDrag', x: 50, y: 30 },
  get('0:6'),
  { op: 'editorConnectorEndpointCommit' },
  get('0:6'),
  get('0:3'),
  UNDO,
  get('0:6'),
  REDO,
  get('0:6'),
  { op: 'editorConnectorEndpointBegin', connectorId: '0:6', end: 'start' },
  { op: 'editorConnectorEndpointDrag', x: 350, y: 230 },
  { op: 'editorConnectorEndpointCommit' },
  get('0:6')
)
hand(
  ...TWO,
  ...draw(50, 30, 350, 230),
  { op: 'editorSetConnectorLineType', ids: ['0:6'], lineType: 'STRAIGHT' },
  { op: 'editorConnectorEndpointBegin', connectorId: '0:6', end: 'end' },
  { op: 'editorConnectorEndpointDrag', x: 330, y: 220, pin: true },
  get('0:6'),
  { op: 'editorConnectorEndpointCommit' },
  get('0:6')
)
// Bending a connector through points (layout/arrange/routes.ts): each line type, one point,
// three points (a merged pair), no points, an unknown connector, and bad arguments.
for (const lineType of ['ELBOWED', 'CURVED', 'STRAIGHT']) {
  hand(
    ...TWO,
    ...draw(50, 30, 350, 230),
    { op: 'editorSetConnectorLineType', ids: ['0:5'], lineType },
    { op: 'bendConnectorThrough', connectorId: '0:5', points: [{ x: 150, y: 120 }] },
    get('0:5'),
    get('0:6'),
    {
      op: 'bendConnectorThrough',
      connectorId: '0:5',
      points: [
        { x: 120, y: 200 },
        { x: 200, y: 150 },
        { x: 300, y: 180 }
      ]
    },
    get('0:5'),
    { op: 'bendConnectorThrough', connectorId: '0:5', points: [] },
    get('0:5')
  )
}
// Arguments are read in the action's order: a connector that is not a layer is refused before the
// points are looked at.
hand(
  ...TWO,
  ...draw(50, 30, 350, 230),
  { op: 'bendConnectorThrough', connectorId: 'missing', points: [{ x: 1, y: 2 }] },
  { op: 'bendConnectorThrough', connectorId: 'hello world', points: 'bad' },
  { op: 'bendConnectorThrough', connectorId: '0:5', points: [{ x: 1 }] },
  { op: 'bendConnectorThrough', connectorId: '0:3', points: [{ x: 1, y: 2 }] },
  get('0:5')
)
// The other side the connector leaves by, so both orders of the elbow's control pair run.
for (const [x, y] of [[98, 30], [50, 58]]) {
  hand(
    ...TWO,
    ...draw(x, y, 350, 230),
    { op: 'editorSetConnectorLineType', ids: ['0:5'], lineType: 'ELBOWED' },
    {
      op: 'bendConnectorThrough',
      connectorId: '0:5',
      points: [
        { x: 200, y: 100 },
        { x: 250, y: 150 }
      ]
    },
    get('0:5'),
    get('0:6')
  )
}
hand(
  ...TWO,
  ...draw(50, 30, 350, 230),
  { op: 'bendConnectorThrough', connectorId: 'missing', points: [{ x: 1, y: 2 }] },
  { op: 'bendConnectorThrough', connectorId: '0:5', points: 'bad' },
  { op: 'bendConnectorThrough', connectorId: '0:5', points: [{ x: 1 }] },
  { op: 'bendConnectorThrough', connectorId: '0:3', points: [{ x: 1, y: 2 }] },
  get('0:5'),
  get('0:6')
)
// A connector to a shape with text and to a sticky note.
hand(
  { op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: 0, y: 0, w: 120, h: 80 },
  { op: 'editorCreateStickyNote', parentId: P, x: 400, y: 300 },
  ...draw(60, 40, 400, 300),
  get('0:8'),
  get('0:9'),
  { op: 'editorSetConnectorLineType', ids: ['0:8'], lineType: 'STRAIGHT' },
  get('0:9')
)
hand(
  { op: 'setReadOnly', readOnly: true },
  { op: 'editorConnectorBegin', x: 1, y: 1 },
  { op: 'editorSetConnectorThick', ids: ['0:3'], thick: true }
)

// --- Pen and pencil (shapes/{pen,pencil,vector}.ts) ---------------------------------------------
const pv = (x: number, y: number): Op => ({ op: 'editorPenAddVertex', x, y })
hand(
  { op: 'setTool', tool: 'PEN' },
  pv(10, 10),
  pv(100, 20),
  { op: 'editorPenSetDragTangent', x: 20, y: -10 },
  pv(120, 90),
  { op: 'editorPenCommit', closed: false },
  get('0:3'),
  { op: 'editorState' },
  UNDO,
  get('0:3'),
  REDO,
  get('0:3'),
  { op: 'editorEventLog' }
)
for (const closed of [true, false]) {
  for (const drag of [{}, { keepOpposite: true }, { constrainToOpposite: true, keepOpposite: true }, { oppositeTangent: { x: 5, y: 5 } }, { oppositeTangent: null }]) {
    hand(
      { op: 'setTool', tool: 'PEN' },
      pv(0, 0),
      pv(80, 10),
      { op: 'editorPenSetDragTangent', x: 15, y: 5, ...drag },
      pv(90, 70),
      { op: 'editorPenSetDragTangent', x: -10, y: 8, ...drag },
      pv(10, 80),
      { op: 'editorPenSetPendingClose', closing: true },
      { op: 'editorPenSetDragTangent', x: 4, y: -4, ...drag },
      { op: 'editorPenSetClosingToFirst', closing: true },
      { op: 'editorPenSetKnotPosition', x: 2, y: 3 },
      { op: 'editorPenSetPendingClose', closing: false },
      { op: 'editorPenSetPendingClose', closing: true },
      { op: 'editorPenCommit', closed },
      get('0:3'),
      UNDO,
      get('0:3'),
      REDO,
      get('0:3'),
      { op: 'editorEventLog' }
    )
  }
}
// A path of one point, no path, cancel, and read-only.
hand({ op: 'editorPenCommit', closed: true }, pv(5, 5), { op: 'editorPenCommit', closed: true }, { op: 'editorState' })
hand(pv(5, 5), pv(50, 50), { op: 'editorPenCancel' }, { op: 'editorPenCommit', closed: true }, { op: 'editorState' })
hand(pv(5, 5), pv(50, 50), { op: 'setReadOnly', readOnly: true }, { op: 'editorPenCommit', closed: false }, pv(1, 1), { op: 'setReadOnly', readOnly: false }, { op: 'editorPenCommit', closed: false })
// A resumed path draws on its layer: `resumedPath` continues the network and commits into the
// layer in one undo step, or makes a new layer with the resumed style when it cannot.
const resumedNetwork = {
  vertices: [{ x: 0, y: 0 }, { x: 50, y: 0 }, { x: 50, y: 60 }],
  segments: [
    { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
  ],
  regions: []
}
const resume = (
  nodeId: string,
  vertices: { x: number; y: number }[],
  segments: { start: number; end: number; tangentStart: { x: number; y: number }; tangentEnd: { x: number; y: number } }[],
  walked: number[],
  walkedSegments: { index: number; reversed: boolean }[]
): Op => ({
  op: 'editorPenResume',
  state: JSON.stringify({
    nodeId,
    vertices,
    segments,
    path: { network: resumedNetwork, vertices: walked, segments: walkedSegments }
  })
})
const point = (x: number, y: number) => ({ x, y })
const straight = (start: number, end: number) => ({
  start,
  end,
  tangentStart: point(0, 0),
  tangentEnd: point(0, 0)
})
hand(
  node('VECTOR', P, { name: 'Path', width: 50, height: 60, vectorNetwork: resumedNetwork }),
  resume('0:3', [point(0, 0)], [], [0], []),
  pv(0, 60),
  pv(60, 60),
  { op: 'editorPenCommit', closed: false },
  get('0:3'),
  { op: 'editorState' },
  UNDO,
  get('0:3'),
  REDO,
  get('0:3'),
  { op: 'editorEventLog' }
)
hand(
  node('VECTOR', P, { name: 'Path', width: 50, height: 60, vectorNetwork: resumedNetwork }),
  resume(
    '0:3',
    [point(0, 0), point(50, 0), point(50, 60)],
    [straight(0, 1), straight(1, 2)],
    [0, 1, 2],
    [{ index: 0, reversed: false }, { index: 1, reversed: false }]
  ),
  { op: 'editorPenCommit', closed: false },
  get('0:3'),
  { op: 'editorState' }
)
hand(
  node('RECTANGLE', P, { name: 'Box', width: 20, height: 20, fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] }),
  resume('0:3', [point(0, 0)], [], [0], []),
  pv(0, 40),
  pv(40, 40),
  { op: 'editorPenCommit', closed: true },
  get('0:4'),
  { op: 'editorState' },
  { op: 'editorEventLog' }
)
const stroke = (points: [number, number][], straight = false): Op[] => [
  { op: 'editorPencilBegin', x: points[0][0], y: points[0][1] },
  ...points.slice(1).map(([x, y]): Op => ({ op: 'editorPencilAddPoint', x, y, straight })),
]
hand(
  ...stroke([[0, 0], [10, 3], [25, 8], [40, 20], [60, 22], [80, 40]]),
  { op: 'editorPencilCommit' },
  get('0:3'),
  ...stroke([[0, 100], [30, 100], [60, 100.5], [90, 100]]),
  { op: 'editorPencilCommit' },
  get('0:4'),
  UNDO,
  get('0:4'),
  REDO,
  { op: 'editorEventLog' }
)
// A closed loop, a press with no movement, straight strokes, a stroke in a frame.
hand(
  ...stroke([[50, 50], [100, 40], [150, 60], [140, 110], [90, 120], [55, 90], [52, 52]]),
  { op: 'editorPencilCommit' },
  get('0:3'),
  { op: 'editorPencilBegin', x: 1, y: 1 },
  { op: 'editorPencilCommit' },
  { op: 'editorPencilBegin', x: 1, y: 1 },
  { op: 'editorPencilCancel' },
  { op: 'editorPencilCommit' },
  ...stroke([[0, 0], [30, 5], [60, 40], [90, 38]], true),
  { op: 'editorPencilCommit' },
  get('0:4')
)
hand(
  frame(P, 100, 100, 300, 200, { fills: [{ type: 'SOLID', color: { r: 0.1, g: 0.1, b: 0.2, a: 1 }, opacity: 1, visible: true }] }),
  ...stroke([[120, 120], [160, 130], [200, 180], [240, 150]]),
  { op: 'editorPencilCommit', parentId: '0:3' },
  get('0:4'),
  get('0:5'),
  ...stroke([[120, 120], [160, 130], [200, 180], [240, 150]]),
  { op: 'editorPencilCommit', parentId: '0:3' },
  ...stroke([[1, 1], [50, 50]]),
  { op: 'editorPencilCommit', parentId: 'missing' }
)
// New strokes take the style the last pencil layer was restyled to, even after it is gone.
hand(
  ...stroke([[0, 0], [30, 5], [60, 40]]),
  { op: 'editorPencilCommit' },
  { op: 'editorUpdateNode', id: '0:3', changes: { strokes: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, weight: 6, opacity: 1, visible: true, align: 'CENTER' }], strokeCap: 'SQUARE' } },
  ...stroke([[0, 50], [30, 55], [60, 90]]),
  { op: 'editorPencilCommit' },
  get('0:4'),
  { op: 'deleteNode', id: '0:3' },
  ...stroke([[0, 150], [30, 155], [60, 190]]),
  { op: 'editorPencilCommit' },
  get('0:5')
)
hand(
  ...stroke([[0, 0], [30, 5], [60, 40]]),
  { op: 'updateNode', id: '0:3', changes: { strokeCap: 'ARROW_LINES' } },
  { op: 'editorPencilBegin', x: 5, y: 5 },
  { op: 'setReadOnly', readOnly: true },
  { op: 'editorPencilAddPoint', x: 50, y: 5 },
  { op: 'setReadOnly', readOnly: false },
  { op: 'editorPencilAddPoint', x: 50, y: 50 },
  { op: 'editorPencilCommit' },
  { op: 'editorPencilCancel' }
)

// --- Image edit (image-edit.ts) ----------------------------------------------------------------
const chunk = (type: string, data: number[]): number[] => {
  const body = [...type].map((c) => c.charCodeAt(0)).concat(data)
  const crc = crc32(Uint8Array.from(body))
  const u32 = (v: number) => [(v >>> 24) & 255, (v >>> 16) & 255, (v >>> 8) & 255, v & 255]
  return [...u32(data.length), ...body, ...u32(crc)]
}
const png = (w: number, h: number): number[] => [
  137, 80, 78, 71, 13, 10, 26, 10,
  ...chunk('IHDR', [(w >>> 24) & 255, (w >>> 16) & 255, (w >>> 8) & 255, w & 255, (h >>> 24) & 255, (h >>> 16) & 255, (h >>> 8) & 255, h & 255, 8, 6, 0, 0, 0]),
  ...chunk('IEND', [])
]
const image = (hash: string, w: number, h: number): Op => ({ op: 'editorSetImage', hash, bytes: png(w, h) })
const imageFill = (hash: string, mode?: string, extra: Op = {}): Op => ({
  type: 'IMAGE',
  imageHash: hash,
  ...(mode ? { imageScaleMode: mode } : {}),
  color: { r: 1, g: 1, b: 1, a: 1 },
  opacity: 1,
  visible: true,
  ...extra
})
for (const mode of [undefined, 'FILL', 'FIT', 'TILE', 'CROP']) {
  for (const [w, h, rotation] of [[400, 200, 0], [100, 300, 90], [64, 64, 37]]) {
    hand(
      image('h1', w, h),
      rect(P, 10, 20, 200, 120, { fills: [imageFill('h1', mode, { imageRotation: rotation, scale: 0.5, ...(mode === 'CROP' ? { imageTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.25 } } : {}) })] }),
      { op: 'editorCanEditImage', id: '0:3' },
      { op: 'editorStartImageEdit', id: '0:3' },
      get('0:3'),
      { op: 'editorState' },
      UNDO,
      get('0:3'),
      REDO,
      { op: 'editorEndImageEdit' },
      { op: 'editorEndImageEdit' },
      { op: 'editorEventLog' }
    )
  }
}
// What cannot be edited: no bytes, no image, a locked layer, the wrong kind, an index off the end.
hand(
  rect(P, 0, 0, 100, 100, { fills: [imageFill('missing')] }),
  { op: 'editorStartImageEdit', id: '0:3' },
  { op: 'editorCanEditImage', id: '0:3', index: 0 },
  { op: 'editorCanEditImage', id: '0:3', index: 5 },
  { op: 'editorCanEditImage', id: '0:3', index: -1 },
  { op: 'editorCanEditImage', id: '0:3', index: 0.5 },
  { op: 'editorCanEditImage', id: 'nope' },
  { op: 'editorStartImageEdit' },
  { op: 'editorStartImageEdit', id: 'nope' }
)
hand(
  image('h', 10, 10),
  rect(P, 0, 0, 100, 100, { fills: [imageFill('h', 'FIT')], locked: true }),
  rect(P, 0, 0, 100, 100, { fills: [{ ...imageFill('h', 'FIT'), visible: false }] }),
  rect(P, 0, 0, 100, 100, { fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] }),
  rect(P, 0, 0, 0, 0, { fills: [imageFill('h', 'FIT')] }),
  { op: 'editorStartImageEdit', id: '0:3' },
  { op: 'editorStartImageEdit', id: '0:4' },
  { op: 'editorStartImageEdit', id: '0:5' },
  { op: 'editorStartImageEdit', id: '0:6' },
  { op: 'editorState' }
)
// Two image fills: the topmost one, an index, the selection, a tool, another layer, a lock.
hand(
  image('a', 80, 40),
  image('b', 40, 80),
  rect(P, 0, 0, 100, 100, { fills: [imageFill('a', 'FIT'), { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }, imageFill('b', 'TILE')] }),
  rect(P, 200, 0, 100, 100, { fills: [imageFill('a', 'FILL')] }),
  { op: 'select', ids: ['0:3'] },
  { op: 'editorStartImageEdit' },
  get('0:3'),
  { op: 'editorEventLog' },
  { op: 'select', ids: ['0:4'] },
  { op: 'editorEventLog' },
  { op: 'editorStartImageEdit', id: '0:4' },
  { op: 'setTool', tool: 'PEN' },
  { op: 'editorEventLog' },
  { op: 'editorStartImageEdit', id: '0:3', index: 0 },
  { op: 'editorEventLog' },
  { op: 'editorUpdateNode', id: '0:3', changes: { locked: true } },
  { op: 'editorEventLog' },
  { op: 'editorStartImageEdit', id: '0:4' },
  { op: 'deleteNode', id: '0:4' },
  { op: 'editorEventLog' },
  { op: 'editorStartImageEdit', id: '0:3', index: 2 }
)
hand(
  image('a', 80, 40),
  rect(P, 0, 0, 100, 100, { fills: [imageFill('a', 'FILL')] }),
  { op: 'editorStartImageEdit', id: '0:3' },
  { op: 'editorUpdateNode', id: '0:3', changes: { fills: [imageFill('a', 'TILE')] } },
  { op: 'editorEventLog' },
  { op: 'editorStartImageEdit', id: '0:3' },
  { op: 'setReadOnly', readOnly: true },
  { op: 'editorStartImageEdit', id: '0:3' },
  { op: 'editorEndImageEdit' },
  { op: 'setReadOnly', readOnly: false },
  { op: 'editorEventLog' }
)

// The session ops with no session, and every op with no editor (the driver's `session?.` calls and
// the E1 driver's "no editor" refusal).
HAND.push([
  { op: 'scaleUpdate', factor: 2 },
  { op: 'scaleCommit' },
  { op: 'scaleCancel' },
  { op: 'editorBeginScale', ids: ['0:3'] },
  { op: 'editorAlignNodes', ids: ['0:3'], axis: 'horizontal', align: 'min' },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4 },
  { op: 'editorCreateShape', type: 'NOT_A_TYPE', x: 1, y: 2, w: 3, h: 4 },
  // `part` is checked before the editor is read, the other arguments after it.
  { op: 'editorConnectorLineBegin', connectorId: '0:5', part: { kind: 'thumb' }, x: 1, y: 1 },
  { op: 'editorConnectorLineBegin', connectorId: '0:5', part: { kind: 'segment' }, x: 1, y: 1 },
  { op: 'editorConnectorLineBegin', connectorId: '0:5', part: 1, x: 1, y: 1 },
  { op: 'editorConnectorLineBegin', connectorId: '0:5', part: { kind: 'curve' }, x: 1, y: 1 },
  { op: 'editorConnectorLineBegin', part: { kind: 'curve' }, x: 1, y: 1 },
  { op: 'documentColors', pageId: P }
])
hand(
  { op: 'scaleUpdate', factor: { $num: 'NaN' } },
  { op: 'scaleCommit' },
  { op: 'scaleCancel' },
  { op: 'editorCreateShape', type: 'NOT_A_TYPE', x: 1, y: 2, w: 3, h: 4 },
  { op: 'editorCreateShape', x: 1, y: 2, w: 3, h: 4 }
)

// Arguments the driver refuses (`choice`, `anchorOf`, `presetOf`, `colorOf` in `../e5.ts`).
hand(
  rect(P, 0, 0),
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 2, anchor: 'hello' },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 2, anchor: null },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 2, anchor: 5 },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 2, anchor: { x: 1 } },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 2, anchor: { x: 1, y: 'a' } },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 'two' },
  { op: 'editorScaleNodes', ids: 'a', factor: 2 },
  { op: 'editorScaleNodes', ids: [3], factor: 2 },
  { op: 'editorBeginScale', ids: ['0:3'], label: 5 },
  { op: 'scaleUpdate', factor: 2, anchor: 'hello' },
  { op: 'scaleCancel' },
  { op: 'editorAlignNodes', ids: ['0:3'], axis: 'diagonal', align: 'min' },
  { op: 'editorAlignNodes', ids: ['0:3'], axis: 'horizontal', align: 'middle' },
  { op: 'editorAlignNodes', ids: ['0:3'], axis: 'horizontal' },
  { op: 'editorDistributeNodes', ids: ['0:3'], axis: 7 },
  { op: 'editorPackNodes', ids: ['0:3'], axis: 'x' },
  { op: 'editorFlipNodes', ids: ['0:3'], axis: 'x' },
  { op: 'editorRotateNodes', ids: ['0:3'], degrees: 'a' },
  { op: 'editorSetSelectionSpacing', ids: ['0:3'], gap: 'a' },
  { op: 'editorAddGuide', ownerId: P, axis: 'z', position: 1 },
  { op: 'editorAddGuide', ownerId: P, axis: 'x', position: 'a' },
  { op: 'editorAddGuide', axis: 'x', position: 1 },
  { op: 'editorMoveGuide', ownerId: P, position: 1 },
  { op: 'editorTransferGuide', fromOwnerId: P, guideId: 'g', position: 1 },
  { op: 'editorCreateFrameFromPreset' },
  { op: 'editorCreateFrameFromPreset', preset: 5 },
  { op: 'editorCreateFrameFromPreset', preset: { name: 'a', width: 'b', height: 1 } },
  { op: 'editorCreateFrameFromPreset', preset: { name: 'a', width: 1 } },
  { op: 'editorResizeFrameToPreset', preset: { name: 'a', width: 1, height: 1 } },
  { op: 'editorResizeFrameToPreset', id: '0:3', preset: { name: 1, width: 1, height: 1 } },
  { op: 'editorAdoptCoveredLayers' },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 'a', y: 2, w: 3, h: 4 },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, parentId: 5 },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, name: 5 },
  { op: 'documentColors' },
  { op: 'selectionColors', ids: 'a' },
  { op: 'replaceSelectionColor', ids: ['0:3'], from: 5, to: { color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1 } },
  { op: 'replaceSelectionColor', ids: ['0:3'], from: { color: { r: 0, g: 0, b: 0 }, opacity: 1 }, to: { color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1 } },
  { op: 'replaceSelectionColor', ids: ['0:3'], from: { color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1 } }
)

// --- Line ends (line-ends.ts, geometry/line-ends.ts) ----------------------------------------------
// Drag either end of a horizontal and of a vertical line, plain, with Shift (45 degree steps), Alt
// (the midpoint stays), both, then commit, cancel and undo; a line inside a rotated and a flipped
// frame; refusals: a layer that is not a line, a sticky, a missing layer; a drag with none begun;
// ends that meet (aimLine returns null).
const LINE = (parent: string, x: number, y: number, w: number, h: number, extra: Op = {}): Op =>
  node('LINE', parent, { x, y, width: w, height: h, ...extra })
for (const end of ['start', 'end']) {
  for (const modifiers of [{}, { shift: true }, { alt: true }, { shift: true, alt: true }]) {
    for (const [w, h] of [[100, 0], [0, 80]]) {
      hand(
        LINE(P, 20, 30, w, h),
        { op: 'editorLineEndBegin', nodeId: '0:3', end, x: 20, y: 30 },
        { op: 'editorLineEndDrag', x: 70, y: 95, ...modifiers },
        get('0:3'),
        { op: 'editorLineEndDrag', x: -10, y: 4, ...modifiers },
        get('0:3'),
        { op: 'editorLineEndCommit' },
        get('0:3'),
        UNDO,
        get('0:3'),
        REDO,
        get('0:3'),
        { op: 'editorLineEndBegin', nodeId: '0:3', end, x: 0, y: 0 },
        { op: 'editorLineEndDrag', x: 33, y: 17, ...modifiers },
        { op: 'editorLineEndCancel' },
        get('0:3')
      )
    }
  }
}
hand(
  frame(P, 10, 10, 300, 200, { rotation: 25 }),
  LINE('0:3', 20, 30, 100, 0, { rotation: 10, flipX: true }),
  LINE('0:3', 50, 50, 0, 60, { flipY: true }),
  { op: 'editorLineEndBegin', nodeId: '0:4', end: 'end', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 200, y: 100 },
  { op: 'editorLineEndCommit' },
  get('0:4'),
  { op: 'editorLineEndBegin', nodeId: '0:5', end: 'start', x: 5, y: 5 },
  { op: 'editorLineEndDrag', x: 60, y: 10, shift: true },
  { op: 'editorLineEndCommit' },
  get('0:5'),
  // Both ends meet: nothing is written (aimLine :95).
  { op: 'editorLineEndBegin', nodeId: '0:4', end: 'start', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 0, y: 0 },
  get('0:4'),
  { op: 'editorLineEndCommit' },
  UNDO,
  get('0:4'),
  get('0:5')
)
hand(
  rect(P, 0, 0, 40, 40),
  node('STICKY', P, { x: 100, y: 0, width: 0, height: 20 }),
  LINE(P, 0, 100, 50, 0),
  { op: 'editorLineEndBegin', nodeId: '0:3', end: 'end', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 5, y: 5 },
  { op: 'editorLineEndCommit' },
  { op: 'editorLineEndBegin', nodeId: '0:4', end: 'end', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 5, y: 5 },
  { op: 'editorLineEndBegin', nodeId: 'missing', end: 'end', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 5, y: 5 },
  { op: 'editorLineEndCommit' },
  { op: 'editorLineEndDrag', x: 9, y: 9 },
  { op: 'editorLineEndCancel' },
  { op: 'editorLineEndCommit' },
  // A begin cancels the drag before it; a drag that was begun on a line that is then deleted.
  { op: 'editorLineEndBegin', nodeId: '0:5', end: 'start', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 5, y: 5 },
  { op: 'editorLineEndBegin', nodeId: '0:5', end: 'end', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 50, y: 50 },
  { op: 'editorLineEndCommit' },
  get('0:5'),
  { op: 'editorLineEndBegin', nodeId: '0:5', end: 'start', x: 0, y: 0 },
  { op: 'deleteNode', id: '0:5' },
  { op: 'editorLineEndDrag', x: 5, y: 5 },
  { op: 'editorLineEndCommit' },
  { op: 'editorLineEndBegin', nodeId: '0:5', end: 'diagonal', x: 0, y: 0 },
  { op: 'editorLineEndBegin', nodeId: '0:5', end: 'start', x: 'a', y: 0 },
  { op: 'editorLineEndDrag', x: 'a', y: 0 }
)

// --- Boolean operations (structure/boolean.ts) ------------------------------------------------------
// A wrap of two and three layers in each operation, with its undo and redo (the redo restores the
// boolean as it was when first undone), the fills from the topmost operand and, for Subtract, from
// the bottom one; operands selected out of order; a parent frame, a rotated one, a group that the
// boolean refits.
const IMG = { type: 'IMAGE', color: { r: 0, g: 0, b: 0, a: 1 }, imageHash: 'h', imageScaleMode: 'FILL', opacity: 1, visible: true }
for (const operation of ['UNION', 'SUBTRACT', 'INTERSECT', 'EXCLUDE']) {
  hand(
    rect(P, 10, 10, 40, 40, { fills: [solid(1, 0, 0)] }),
    rect(P, 30, 30, 40, 40, { fills: [solid(0, 1, 0)] }),
    rect(P, 60, 5, 20, 20, { fills: [solid(0, 0, 1)] }),
    select(...['0:5', '0:3', '0:4']), { op: 'editorBooleanOperationSelected', operation },
    get('0:6'),
    { op: 'editorGetChildren', id: '0:6' },
    { op: 'editorGetChildren', id: P },
    { op: 'editorState' },
    UNDO,
    { op: 'editorGetChildren', id: P },
    get('0:3'),
    { op: 'editorState' },
    REDO,
    get('0:6'),
    { op: 'editorGetChildren', id: P },
    UNDO,
    REDO,
    UNDO,
    get('0:4'),
    select(...['0:3', '0:4']), { op: 'editorBooleanOperationSelected', operation },
    get('0:7'),
    { op: 'editorEventLog' }
  )
}
hand(
  frame(P, 100, 100, 300, 300, { rotation: 15 }),
  rect('0:3', 10, 10, 40, 40),
  rect('0:3', 30, 30, 40, 40),
  rect('0:3', 200, 200, 10, 10),
  select(...['0:4', '0:5']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  get('0:7'),
  get('0:3'),
  { op: 'editorGetChildren', id: '0:3' },
  UNDO,
  get('0:4'),
  get('0:3'),
  REDO,
  get('0:7')
)
// Inside a group the group refits around the boolean and undo gives the groups their boxes back.
hand(
  node('GROUP', P, { x: 0, y: 0, width: 200, height: 200 }),
  rect('0:3', 10, 10, 40, 40),
  rect('0:3', 100, 100, 40, 40),
  node('GROUP', '0:3', { x: 0, y: 0, width: 10, height: 10 }),
  rect('0:6', 5, 5, 3, 3),
  select(...['0:4', '0:5']), { op: 'editorBooleanOperationSelected', operation: 'EXCLUDE' },
  get('0:3'),
  get('0:7'),
  UNDO,
  get('0:3'),
  REDO,
  get('0:3'),
  // A boolean of a boolean with a group and a layer that is not selected.
  select(...['0:7', '0:6']), { op: 'editorBooleanOperationSelected', operation: 'SUBTRACT' },
  get('0:3'),
  { op: 'editorGetChildren', id: '0:3' }
)
// A selected boolean changes in place (:60-:81) and refuses the same operation, a boolean with no
// operation, and one in the locked part of an instance.
hand(
  rect(P, 10, 10, 40, 40),
  rect(P, 30, 30, 40, 40),
  select(...['0:3', '0:4']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:5']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:5']), { op: 'editorBooleanOperationSelected', operation: 'INTERSECT' },
  get('0:5'),
  UNDO,
  get('0:5'),
  REDO,
  get('0:5'),
  select(...['0:5', '0:3']), { op: 'editorBooleanOperationSelected', operation: 'SUBTRACT' },
  node('BOOLEAN_OPERATION', P, { x: 0, y: 0, width: 10, height: 10 }),
  select(...['0:6']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  get('0:6'),
  node('COMPONENT', P, { x: 300, y: 0, width: 100, height: 100 }),
  node('BOOLEAN_OPERATION', '0:7', { x: 0, y: 0, width: 10, height: 10, booleanOperation: 'UNION' }),
  node('INSTANCE', P, { x: 500, y: 0, width: 100, height: 100, componentId: '0:7' }),
  select(...['0:8']), { op: 'editorBooleanOperationSelected', operation: 'EXCLUDE' },
  select(...['0:9']), { op: 'editorBooleanOperationSelected', operation: 'EXCLUDE' },
  get('0:8')
)
// Refusals: fewer than two layers, none, missing ones, locked ones, layers of different parents,
// a layer inside another selected one counts once, a section or a component set, an image fill
// (a hidden one does not count), a group holding such a layer (its hidden children do not count).
hand(
  frame(P, 0, 0, 200, 200),
  rect('0:3', 10, 10, 20, 20),
  rect('0:3', 40, 40, 20, 20),
  rect(P, 300, 0, 20, 20),
  rect(P, 330, 0, 20, 20, { locked: true }),
  node('SECTION', P, { x: 400, y: 0, width: 50, height: 50 }),
  node('COMPONENT_SET', P, { x: 500, y: 0, width: 50, height: 50 }),
  rect(P, 600, 0, 20, 20, { fills: [IMG] }),
  rect(P, 640, 0, 20, 20, { fills: [{ ...IMG, visible: false }] }),
  node('GROUP', P, { x: 700, y: 0, width: 50, height: 50 }),
  rect('0:12', 0, 0, 5, 5, { fills: [IMG] }),
  node('GROUP', P, { x: 800, y: 0, width: 50, height: 50 }),
  rect('0:14', 0, 0, 5, 5, { fills: [IMG], visible: false }),
  select('0:4'), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['missing', '0:4']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:4', '0:6']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:6', '0:7']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:3', '0:4']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:6', '0:8']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:6', '0:9']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:6', '0:10']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:6', '0:12']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:6', '0:14']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:6', '0:11']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  { op: 'editorEvents' }
)
// Flatten and Outline stroke in an editor with no renderer: the checks run, the result is null.
hand(
  rect(P, 10, 10, 40, 40),
  rect(P, 30, 30, 40, 40),
  select(...['0:3', '0:4']), { op: 'editorFlattenSelected' },
  select(...['0:3']), { op: 'editorFlattenSelected' },
  select(...[]), { op: 'editorFlattenSelected' },
  select(...['0:3', 'missing']), { op: 'editorFlattenSelected' },
  select(...['0:3']), { op: 'editorOutlineStrokeSelected' },
  select(...['0:3']), { op: 'editorOutlineTextSelected' },
  select(...[]), { op: 'editorOutlineTextSelected' },
  node('COMPONENT', P, { x: 300, y: 0, width: 100, height: 100 }),
  rect('0:5', 1, 1),
  node('INSTANCE', P, { x: 500, y: 0, width: 100, height: 100, componentId: '0:5' }),
  select(...['0:7']), { op: 'editorFlattenSelected' },
  select(...['0:6']), { op: 'editorFlattenSelected' },
  { op: 'editorEvents' },
  { op: 'editorGetNode', id: '0:7' }
)
hand(
  { op: 'setReadOnly', readOnly: true },
  select(...['0:3']), { op: 'editorBooleanOperationSelected', operation: 'UNION' },
  select(...['0:3']), { op: 'editorBooleanOperationSelected', operation: 'UNION2' }
)

// --- Gradient edit (gradient-edit.ts) -------------------------------------------------------------
// Which gradient paint the canvas edits, and where its handles sit on screen: each gradient type
// on a layer, in a rotated parent, under a viewport and a rotation preview; a stroke; a paint that
// is not a gradient, an index off the list, a layer that is gone.
const gradientPaint = (type: string, transform: Op, stops: number[]): Op => ({
  type,
  color: { r: 0, g: 0, b: 0, a: 1 },
  gradientStops: stops.map((position, i) => ({ color: { r: i % 2, g: 0.5, b: 1 - (i % 2), a: 1 }, position })),
  gradientTransform: transform,
  opacity: 1,
  visible: true
})
const IDENTITY_T = { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
const SKEW_T = { m00: 0.8, m01: -0.4, m02: 0.3, m10: 0.5, m11: 0.9, m12: 0.1 }
const VIEWS = [{ panX: 0, panY: 0, zoom: 1 }, { panX: 40, panY: -25, zoom: 2.5 }, { panX: -13.5, panY: 7, zoom: 0.35 }]
for (const type of ['GRADIENT_LINEAR', 'GRADIENT_RADIAL', 'GRADIENT_ANGULAR', 'GRADIENT_DIAMOND']) {
  for (const transform of [IDENTITY_T, SKEW_T]) {
    hand(
      frame(P, 30, 20, 300, 200, { rotation: 20 }),
      rect('0:3', 15, 25, 160, 90, { rotation: 35, fills: [gradientPaint(type, transform, [0, 0.25, 0.5, 1])] }),
      { op: 'editorEditedGradient' },
      { op: 'editorEditedGradientLayout', ...VIEWS[0] },
      { op: 'editorSetGradientEdit', nodeId: '0:4', paint: 'fills', index: 0, stop: 1 },
      { op: 'editorGradientEdit' },
      { op: 'editorEditedGradient' },
      ...VIEWS.map((v) => ({ op: 'editorEditedGradientLayout', ...v })),
      { op: 'editorEditedGradientLayout', ...VIEWS[1], previewNodeId: '0:4', previewAngle: 80 },
      { op: 'editorEditedGradientLayout', ...VIEWS[1], previewNodeId: '0:3', previewAngle: -45 },
      { op: 'editorEditedGradientLayout', ...VIEWS[2], previewNodeId: 'nope', previewAngle: 10 },
      { op: 'editorSetGradientEdit' },
      { op: 'editorGradientEdit' },
      { op: 'editorEditedGradientLayout', ...VIEWS[0] }
    )
  }
}
const GRAD_ANGULAR = gradientPaint('GRADIENT_ANGULAR', SKEW_T, [0, 0.5, 1])
hand(
  rect(P, 5, 6, 100, 50, { fills: [solid(1, 0, 0), GRAD_ANGULAR], strokes: [{ ...gradientPaint('GRADIENT_LINEAR', IDENTITY_T, [0, 1]), weight: 2, align: 'CENTER' }, { ...solid(0, 0, 1), weight: 1, align: 'INSIDE' }] }),
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 0, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 1, stop: 2 },
  { op: 'editorEditedGradientLayout', panX: 1, panY: 2, zoom: 3 },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'strokes', index: 0, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorEditedGradientLayout', panX: 1, panY: 2, zoom: 3 },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'strokes', index: 1, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 2, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: -1, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 1.5, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: { $num: 'NaN' }, stop: { $num: 'NaN' } },
  { op: 'editorGradientEdit' },
  { op: 'editorEditedGradient' },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: { $num: '-0' }, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorSetGradientEdit', nodeId: 'gone', paint: 'fills', index: 0, stop: 0 },
  { op: 'editorEditedGradient' },
  { op: 'editorEditedGradientLayout', panX: 0, panY: 0, zoom: 1 },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 1, stop: 0 },
  { op: 'editorEditedGradientLayout', panX: { $num: 'NaN' }, panY: { $num: 'Infinity' }, zoom: 0 },
  { op: 'editorEditedGradientLayout', panX: 0, panY: 0, zoom: { $num: '-0' } }
)
// A zero-size layer, a flat transform and no stops: the handles collapse onto one point.
hand(
  rect(P, 0, 0, 0, 0, { fills: [gradientPaint('GRADIENT_ANGULAR', IDENTITY_T, [0.5])] }),
  rect(P, 0, 0, 50, 50, { fills: [gradientPaint('GRADIENT_LINEAR', { m00: 0, m01: 0, m02: 0, m10: 0, m11: 0, m12: 0 }, [0, 1])] }),
  rect(P, 0, 0, 50, 50, { fills: [gradientPaint('GRADIENT_RADIAL', IDENTITY_T, [])] }),
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 0, stop: 0 },
  { op: 'editorEditedGradientLayout', panX: 0, panY: 0, zoom: 1 },
  { op: 'editorSetGradientEdit', nodeId: '0:4', paint: 'fills', index: 0, stop: 0 },
  { op: 'editorEditedGradientLayout', panX: 0, panY: 0, zoom: 1 },
  { op: 'editorSetGradientEdit', nodeId: '0:5', paint: 'fills', index: 0, stop: 0 },
  { op: 'editorEditedGradientLayout', panX: 0, panY: 0, zoom: 1 }
)
// Starting an image edit, and read-only mode, end a gradient edit (image-edit.ts:290, create.ts:349).
hand(
  image('h1', 400, 200),
  rect(P, 10, 20, 200, 120, { fills: [imageFill('h1', 'FILL'), gradientPaint('GRADIENT_LINEAR', IDENTITY_T, [0, 1])] }),
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 1, stop: 0 },
  { op: 'editorGradientEdit' },
  { op: 'editorStartImageEdit', id: '0:3' },
  { op: 'editorGradientEdit' },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 1, stop: 0 },
  { op: 'editorStartImageEdit', id: 'nope' },
  { op: 'editorGradientEdit' },
  { op: 'setReadOnly', readOnly: true },
  { op: 'editorGradientEdit' },
  { op: 'setReadOnly', readOnly: false },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 1, stop: 0 },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'sides', index: 1, stop: 0 },
  { op: 'editorSetGradientEdit', nodeId: '0:3', paint: 'fills', index: 'x', stop: 0 },
  { op: 'editorGradientEdit' }
)

// --- Eyedropper (eyedropper.ts:141-:208) -------------------------------------------------------------
// The top solid fill takes the colour and keeps its alpha (:129-:134); no solid paint gets a new
// one; a stroke does the same, a first stroke taking the weight and alignment the layer keeps; a
// bound variable of the paint is dropped; text loses its per-character fills; locked layers and
// groups are skipped; a sample the layer already shows changes nothing (:185); one undo step.
const SAMPLE = { r: 0.25, g: 0.5, b: 0.75, a: 1 }
const GRAD = { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, gradientStops: [{ color: { r: 1, g: 0, b: 0, a: 1 }, position: 0 }, { color: { r: 0, g: 0, b: 1, a: 1 }, position: 1 }], gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }, opacity: 1, visible: true }
hand(
  rect(P, 0, 0, 20, 20, { fills: [solid(1, 0, 0, 0.5), GRAD, solid(0, 1, 0, 0.8, 0.5)] }),
  rect(P, 30, 0, 20, 20, { fills: [GRAD] }),
  rect(P, 60, 0, 20, 20, { fills: [], strokes: [{ ...solid(0, 0, 0), weight: 3, align: 'INSIDE' }, { ...GRAD, weight: 1, align: 'CENTER' }] }),
  rect(P, 90, 0, 20, 20, { fills: [solid(0.1, 0.2, 0.3)], strokes: [], strokeWeight: 5, strokeAlign: 'OUTSIDE' }),
  rect(P, 120, 0, 20, 20, { fills: [solid(0.25, 0.5, 0.75, 1)], boundVariables: { 'fills/0/color': 'v1', 'fills/1/color': 'v2', opacity: 'v3' } }),
  rect(P, 150, 0, 20, 20, { locked: true }),
  node('GROUP', P, { x: 200, y: 0, width: 10, height: 10 }),
  select('0:3', '0:4'),
  { op: 'editorApplySampledColor', color: SAMPLE },
  get('0:3'),
  get('0:4'),
  { op: 'editorState' },
  UNDO,
  get('0:3'),
  REDO,
  { op: 'editorApplySampledColor', color: SAMPLE },
  select('0:5', '0:6'),
  { op: 'editorApplySampledColor', color: SAMPLE, target: 'stroke' },
  get('0:5'),
  get('0:6'),
  { op: 'editorApplySampledColor', color: { r: 1, g: 1, b: 1, a: 0.3 }, target: 'stroke' },
  get('0:5'),
  select('0:7'),
  { op: 'editorApplySampledColor', color: SAMPLE },
  get('0:7'),
  select('0:7', '0:8', '0:9'),
  { op: 'editorApplySampledColor', color: SAMPLE },
  get('0:7'),
  get('0:8'),
  { op: 'editorEventLog' },
  select(),
  { op: 'editorApplySampledColor', color: SAMPLE },
  { op: 'editorApplySampledColor', color: 5 },
  { op: 'editorApplySampledColor', color: { r: 1, g: 1, b: 1 } },
  { op: 'editorApplySampledColor', color: SAMPLE, target: 'x' },
  { op: 'editorApplySampledColor' }
)
hand(
  text(P, 0, 0, 'hello', { styleRuns: [{ start: 0, length: 2, style: { fills: [solid(1, 0, 0)] } }, { start: 2, length: 3, style: { fontWeight: 700 } }] }),
  text(P, 0, 30, 'hi', { styleRuns: [{ start: 0, length: 2, style: { fontWeight: 700 } }] }),
  select('0:3', '0:4'),
  { op: 'editorApplySampledColor', color: SAMPLE },
  get('0:3'),
  get('0:4'),
  UNDO,
  get('0:3'),
  { op: 'editorApplySampledColor', color: SAMPLE, target: 'stroke' },
  get('0:3')
)
hand(
  rect(P, 0, 0, 20, 20),
  select('0:3'),
  { op: 'setReadOnly', readOnly: true },
  { op: 'editorApplySampledColor', color: SAMPLE }
)

// --- Graph helpers made public (lane SG) -------------------------------------------------------
// A line with a vector network: dragging an end scales the network with the line's new length
// (geometry/line-ends.ts:108, scaleVectorNetworkForResize), both axes, a flat side kept, and the
// ends meeting (no change). Rescaling text whose style runs bind variables scales the runs'
// binding scales too (scaleVariableBindingUnits, variables/units.ts:83).
const NETWORK = (w: number, h: number): Op => ({
  vertices: [{ x: 0, y: 0 }, { x: w / 2, y: h / 2, cornerRadius: 2 }, { x: w, y: h }],
  segments: [
    { start: 0, end: 1, tangentStart: { x: 5, y: 1 }, tangentEnd: { x: -3, y: 2 } },
    { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 1.5, y: -4 } }
  ],
  regions: []
})
for (const end of ['start', 'end']) {
  for (const [w, h] of [[100, 0], [0, 80]]) {
    hand(
      LINE(P, 20, 30, w, h, { vectorNetwork: NETWORK(w, h) }),
      { op: 'editorLineEndBegin', nodeId: '0:3', end, x: 20, y: 30 },
      { op: 'editorLineEndDrag', x: 70, y: 95 },
      get('0:3'),
      { op: 'editorLineEndDrag', x: 120, y: 30, shift: true },
      get('0:3'),
      { op: 'editorLineEndCommit' },
      get('0:3'),
      UNDO,
      get('0:3'),
      REDO,
      get('0:3')
    )
  }
}
hand(
  LINE(P, 0, 0, 100, 0, { vectorNetwork: NETWORK(100, 0) }),
  LINE(P, 0, 50, 0, 0, { vectorNetwork: NETWORK(0, 0) }),
  { op: 'editorLineEndBegin', nodeId: '0:3', end: 'end', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 100, y: 0 },
  { op: 'editorLineEndDrag', x: -50, y: 0, alt: true },
  { op: 'editorLineEndCommit' },
  get('0:3'),
  { op: 'editorLineEndBegin', nodeId: '0:4', end: 'start', x: 0, y: 0 },
  { op: 'editorLineEndDrag', x: 30, y: 90 },
  { op: 'editorLineEndCommit' },
  get('0:4')
)
for (const factor of [2, 0.5, 3]) {
  hand(
    text(P, 0, 0, 'hello', {
      fontSize: 20,
      boundVariables: { fontSize: 'v1' },
      variableBindingScales: { fontSize: 1.5 },
      styleRuns: [
        { start: 0, length: 2, style: { fontSize: 20, boundVariables: { fontSize: 'v1', letterSpacing: 'v2' } } },
        { start: 2, length: 3, style: { fontWeight: 700, boundVariables: { fontWeight: 'v3' }, variableBindingScales: { fontWeight: 2 } } }
      ]
    }),
    { op: 'editorScaleNodes', ids: ['0:3'], factor },
    get('0:3'),
    UNDO,
    get('0:3'),
    REDO,
    get('0:3')
  )
}

// --- Shapes: createShape (shapes.ts:34) ----------------------------------------------------------
for (const type of ['FRAME', 'SECTION', 'RECTANGLE', 'ELLIPSE', 'STAR', 'POLYGON', 'LINE', 'VECTOR', 'TEXT', 'COMPONENT', 'SCRIPT', 'GROUP', 'BOOLEAN_OPERATION']) {
  hand(
    { op: 'editorCreateShape', type, x: 10, y: 20, w: 100, h: 50 },
    { op: 'editorCreateShape', type, x: 30, y: 40, w: 10, h: 10 },
    { op: 'editorCreateShape', type, x: 5, y: 6, w: 7, h: 8, name: 'Mine' },
    get('0:3'),
    get('0:4'),
    get('0:5'),
    UNDO,
    get('0:5'),
    REDO,
    get('0:5'),
    UNDO,
    UNDO,
    UNDO,
    get('0:3'),
    REDO,
    REDO,
    get('0:4')
  )
}
// In a frame and a section: numbering counts the page, not the parent (rename.ts:6), and a
// parent that is not there is an error from the graph.
hand(
  frame(P, 0, 0, 300, 300),
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, parentId: '0:3' },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4 },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, parentId: 'missing' },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, parentId: '0:4' },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, name: '' },
  get('0:3'),
  get('0:4'),
  get('0:5'),
  { op: 'editorState' }
)
// The undo deletes the layer and drops it from the selection; the redo puts back the layer as it
// was when undone (shapes.ts:56-:65), not as first created.
hand(
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4 },
  select('0:3'),
  upd('0:3', { name: 'changed', width: 77 }),
  UNDO,
  get('0:3'),
  { op: 'editorState' },
  REDO,
  get('0:3'),
  { op: 'editorCreateShape', type: 'FRAME', x: 1, y: 2, w: 3, h: 4 },
  rect('0:5', 1, 1),
  select('0:5', '0:3'),
  UNDO,
  UNDO,
  get('0:5'),
  { op: 'editorState' },
  REDO,
  REDO,
  get('0:5'),
  get('0:6'),
  { op: 'editorState' }
)
// A shape inside an instance is refused: only a slot takes layers (shapes.ts:39).
hand(
  node('COMPONENT', P, { x: 0, y: 0, width: 100, height: 100 }),
  rect('0:3', 1, 1),
  node('INSTANCE', P, { x: 200, y: 0, width: 100, height: 100, componentId: '0:3' }),
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, parentId: '0:5' },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4, parentId: '0:3' },
  { op: 'editorGetChildren', id: '0:5' },
  { op: 'editorGetChildren', id: '0:3' }
)
hand(
  { op: 'setReadOnly', readOnly: true },
  { op: 'editorCreateShape', type: 'RECTANGLE', x: 1, y: 2, w: 3, h: 4 },
  { op: 'editorAlignNodes', ids: ['0:3'], axis: 'horizontal', align: 'min' },
  { op: 'editorAddGuide', ownerId: '0:2', axis: 'x', position: 1 },
  { op: 'editorScaleNodes', ids: ['0:3'], factor: 2 },
  { op: 'editorScaleSelectionBounds' },
  { op: 'editorCanArrangeNodes', ids: [] },
  { op: 'editorSelectionSpacing', ids: [] },
  { op: 'editorCanDistributeNodes', ids: [] }
)

// --- Frame presets (shapes/frame-presets.ts) ----------------------------------------------------
const PHONE = { name: 'iPhone 15', width: 393, height: 852 }
hand(
  { op: 'editorCreateFrameFromPreset', preset: PHONE },
  { op: 'editorCreateFrameFromPreset', preset: PHONE },
  get('0:3'),
  get('0:4'),
  { op: 'editorState' },
  UNDO,
  { op: 'editorState' },
  REDO,
  { op: 'editorState' },
  { op: 'setViewport', panX: 100, panY: -50, zoom: 2 },
  { op: 'editorCreateFrameFromPreset', preset: { name: 'Small', width: 10, height: 20 } },
  get('0:5'),
  { op: 'setTool', tool: 'FRAME' },
  { op: 'editorCreateFrameFromPreset', preset: PHONE },
  { op: 'editorView' }
)
hand(
  frame(P, 10, 10, 100, 100),
  rect('0:3', 10, 10, 20, 20, { horizontalConstraint: 'SCALE', verticalConstraint: 'MAX' }),
  rect('0:3', 50, 50, 20, 20),
  node('GROUP', '0:3', { x: 0, y: 0, width: 10, height: 10 }),
  node('ELLIPSE', '0:6', { x: 0, y: 0, width: 10, height: 10 }),
  { op: 'editorResizeFrameToPreset', id: '0:3', preset: { name: 'A', width: 200, height: 300 } },
  get('0:3'),
  get('0:4'),
  get('0:5'),
  get('0:7'),
  UNDO,
  get('0:3'),
  get('0:4'),
  REDO,
  get('0:4'),
  // The same size changes nothing (:114); not a frame, nor a layer that exists, is no-op.
  { op: 'editorResizeFrameToPreset', id: '0:3', preset: { name: 'A', width: 200, height: 300 } },
  { op: 'editorResizeFrameToPreset', id: '0:4', preset: { name: 'A', width: 5, height: 5 } },
  { op: 'editorResizeFrameToPreset', id: 'missing', preset: { name: 'A', width: 5, height: 5 } },
  { op: 'editorResizeFrameToPreset', id: '0:3', preset: { name: 'B', width: 50, height: 300 } },
  get('0:4'),
  UNDO,
  UNDO,
  get('0:4'),
  get('0:3')
)
hand(
  frame(P, 0, 0, 100, 100, { layoutGrow: 1, layoutAlignSelf: 'STRETCH' }),
  { op: 'editorResizeFrameToPreset', id: '0:3', preset: { name: 'A', width: 100, height: 100 } },
  get('0:3'),
  UNDO,
  get('0:3')
)

// --- Adopt covered layers (shapes/adopt.ts) -----------------------------------------------------
hand(
  rect(P, 20, 20, 10, 10),
  rect(P, 40, 40, 10, 10, { locked: true }),
  rect(P, 500, 500, 10, 10),
  node('SECTION', P, { x: 60, y: 60, width: 20, height: 20 }),
  frame(P, 10, 10, 100, 100),
  { op: 'editorAdoptCoveredLayers', containerId: '0:7' },
  get('0:3'),
  get('0:4'),
  get('0:5'),
  get('0:6'),
  { op: 'editorGetChildren', id: '0:7' },
  UNDO,
  get('0:3'),
  { op: 'editorGetChildren', id: P },
  REDO,
  get('0:3'),
  { op: 'editorAdoptCoveredLayers', containerId: '0:7' },
  { op: 'editorAdoptCoveredLayers', containerId: '0:3' },
  { op: 'editorAdoptCoveredLayers', containerId: 'missing' }
)
// A section adopts sections too, and a frame does not (:19); a section inside a frame is measured
// in the frame's axes (:35).
hand(
  node('SECTION', P, { x: 20, y: 20, width: 10, height: 10 }),
  node('SECTION', P, { x: 0, y: 0, width: 100, height: 100 }),
  frame(P, 200, 200, 200, 200, { rotation: 10 }),
  rect('0:5', 10, 10, 20, 20),
  node('SECTION', '0:5', { x: 0, y: 0, width: 100, height: 100 }),
  { op: 'editorAdoptCoveredLayers', containerId: '0:4' },
  { op: 'editorAdoptCoveredLayers', containerId: '0:7' },
  get('0:6'),
  get('0:7'),
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'editorGetChildren', id: '0:4' },
  UNDO,
  UNDO,
  get('0:6'),
  { op: 'editorGetChildren', id: '0:5' }
)

// --- Generated scripts --------------------------------------------------------------------------
function mulberry32(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

function generated(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const int = (n: number): number => Math.round(random() * n)
  const scripts: Op[][] = []
  for (let s = 0; s < GENERATED; s++) {
    const ops: Op[] = [{ op: 'editorCreate' }]
    const nodes: string[] = []
    const owners: string[] = [P]
    let next = 3
    const add = (op: Op, owner = false): string => {
      ops.push(op)
      const id = `0:${next++}`
      nodes.push(id)
      if (owner) owners.push(id)
      return id
    }
    const count = 3 + Math.floor(random() * 5)
    for (let i = 0; i < count; i++) {
      const r = random()
      const parent = owners.length > 1 && random() < 0.4 ? pick(owners) : P
      const extra: Op = {}
      if (random() < 0.2) extra.rotation = pick([15, 30, 90, 200])
      if (random() < 0.1) extra.flipX = true
      if (random() < 0.1) extra.locked = true
      if (r < 0.35) add(frame(parent, int(300), int(300), 40 + int(80), 30 + int(60), extra), true)
      else if (r < 0.85) add(rect(parent, int(60), int(60), 10 + int(40), 10 + int(40), { ...extra, fills: [solid(pick([0, 0.5, 1]), pick([0, 0.5]), 0)] }))
      else add(node('ELLIPSE', parent, { x: int(60), y: int(60), width: 10 + int(30), height: 10 + int(30), ...extra }))
    }
    const anyNode = (): string => (random() < 0.05 ? 'missing' : pick(nodes))
    const ids = (): string[] => {
      const out: string[] = []
      const n = 1 + Math.floor(random() * 4)
      for (let i = 0; i < n; i++) out.push(anyNode())
      return out
    }
    for (let i = 0; i < GENERATED_LENGTH; i++) {
      const r = random()
      if (r < 0.1) ops.push({ op: 'editorAlignNodes', ids: ids(), axis: pick(['horizontal', 'vertical']), align: pick(['min', 'center', 'max']) })
      else if (r < 0.17) ops.push({ op: 'editorDistributeNodes', ids: ids(), axis: pick(['horizontal', 'vertical']) })
      else if (r < 0.22) ops.push({ op: 'editorTidyNodes', ids: ids() })
      else if (r < 0.27) ops.push({ op: 'editorPackNodes', ids: ids(), axis: pick(['horizontal', 'vertical']) })
      else if (r < 0.32) ops.push({ op: 'editorSelectionSpacing', ids: ids() }, { op: 'editorSetSelectionSpacing', ids: ids(), gap: pick([0, 4, 10.5]) })
      else if (r < 0.37) ops.push({ op: 'editorFlipNodes', ids: ids(), axis: pick(['horizontal', 'vertical']) })
      else if (r < 0.42) ops.push({ op: 'editorRotateNodes', ids: ids(), degrees: pick([15, -30, 90, 359.5]) })
      else if (r < 0.5) ops.push({ op: 'editorAddGuide', ownerId: pick(owners), axis: pick(['x', 'y']), position: int(200) })
      else if (r < 0.54) ops.push({ op: 'editorMoveGuide', ownerId: pick(owners), guideId: `guide:00000000-0000-4000-8000-${String(1 + Math.floor(random() * 4)).padStart(12, '0')}`, position: int(200) })
      else if (r < 0.57) ops.push({ op: 'editorRemoveGuide', ownerId: pick(owners), guideId: `guide:00000000-0000-4000-8000-${String(1 + Math.floor(random() * 4)).padStart(12, '0')}` })
      else if (r < 0.6) ops.push({ op: 'editorTransferGuide', fromOwnerId: pick(owners), toOwnerId: pick(owners), guideId: `guide:00000000-0000-4000-8000-${String(1 + Math.floor(random() * 4)).padStart(12, '0')}`, position: int(100) })
      else if (r < 0.68) ops.push({ op: 'editorScaleNodes', ids: ids(), factor: pick([0.5, 1.5, 2, 3.25, 1]), anchor: pick(['top-left', 'center', 'bottom-right', { x: 50, y: 60 }]) })
      else if (r < 0.71) ops.push(select(...ids()), { op: 'editorScaleSelectionBounds' })
      else if (r < 0.75) {
        ops.push({ op: 'editorCreateShape', type: pick(['RECTANGLE', 'ELLIPSE', 'FRAME', 'LINE', 'STAR']), x: int(100), y: int(100), w: 10 + int(50), h: 10 + int(50), ...(random() < 0.3 ? { parentId: pick(owners) } : {}) })
        nodes.push(`0:${next++}`)
      } else if (r < 0.78) {
        ops.push({ op: 'editorAdoptCoveredLayers', containerId: pick(owners) })
      } else if (r < 0.8) {
        ops.push({ op: 'editorCreateFrameFromPreset', preset: { name: pick(['A', 'B']), width: 50 + int(100), height: 50 + int(100) } })
        nodes.push(`0:${next++}`)
      } else if (r < 0.82) ops.push({ op: 'editorResizeFrameToPreset', id: pick(owners), preset: { name: 'R', width: 20 + int(150), height: 20 + int(150) } })
      else if (r < 0.84) ops.push({ op: 'documentColors', pageId: P }, { op: 'selectionColors', ids: ids() })
      else if (r < 0.9) ops.push(UNDO)
      else if (r < 0.95) ops.push(REDO)
      else ops.push(get(anyNode()))
    }
    ops.push(...END, ...nodes.slice(0, 4).map(get), { op: 'editorGetChildren', id: P })
    scripts.push(ops)
  }
  return scripts
}


function generatedFigjam(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const int = (n: number): number => Math.round(random() * n)
  const scripts: Op[][] = []
  const colors = ['black', 'red', 'white', 'lightBlue', 'yellow', 'gray', 'green', 'violet']
  for (let s = 0; s < 200; s++) {
    const ops: Op[] = [{ op: 'editorCreate' }]
    const nodes: string[] = []
    const owners: string[] = [P]
    let next = 3
    const frameCount = Math.floor(random() * 2)
    for (let i = 0; i < frameCount; i++) {
      ops.push(frame(P, int(50), int(50), 300 + int(100), 200 + int(100), random() < 0.4 ? { layoutMode: pick(['HORIZONTAL', 'VERTICAL']), itemSpacing: int(20) } : {}))
      owners.push(`0:${next}`)
      next++
    }
    const shapes: string[] = []
    const stickies: string[] = []
    const labels: string[] = []
    const count = 2 + Math.floor(random() * 4)
    for (let i = 0; i < count; i++) {
      const parent = pick(owners)
      if (random() < 0.6) {
        if (random() < 0.5) ops.push({ op: 'editorSetShapeWithTextKind', kind: pick(KINDS) })
        ops.push({ op: 'editorCreateShape', type: 'SHAPE_WITH_TEXT', x: int(100), y: int(100), w: 40 + int(200), h: 30 + int(150), parentId: parent })
        shapes.push(`0:${next}`)
        labels.push(`0:${next + 1}`)
        nodes.push(`0:${next}`)
        next += 2
        if (random() < 0.7) ops.push(upd(labels[labels.length - 1], { text: pick(['Hi', 'A longer label that wraps', 'Many words in this label so the shape must grow to hold all of them']) }))
      } else {
        ops.push({ op: 'editorCreateStickyNote', parentId: parent, x: int(300), y: int(300) })
        stickies.push(`0:${next}`)
        nodes.push(`0:${next}`)
        next += 3
      }
    }
    const some = (list: string[]): string[] => {
      const out: string[] = []
      const n = 1 + Math.floor(random() * 3)
      for (let i = 0; i < n; i++) out.push(random() < 0.05 ? 'missing' : pick(list.length ? list : ['missing']))
      return out
    }
    for (let i = 0; i < 18; i++) {
      const r = random()
      if (r < 0.1) ops.push({ op: 'editorChangeShapesWithTextKind', ids: some(shapes), kind: pick(KINDS) })
      else if (r < 0.2) ops.push({ op: 'editorSetShapesWithTextColor', ids: some(shapes), name: pick(colors) })
      else if (r < 0.27) ops.push({ op: 'editorSetShapesWithTextFillMode', ids: some(shapes), mode: pick(['fill', 'transparent', 'none']) })
      else if (r < 0.33) ops.push({ op: 'editorSetShapesWithTextLineStyle', ids: some(shapes), style: pick(['solid', 'dashed', 'none']) })
      else if (r < 0.38) ops.push({ op: 'editorSetShapesWithTextLineColor', ids: some(shapes), name: pick(colors) })
      else if (r < 0.46) ops.push({ op: 'editorSetShapesWithTextTextSize', ids: some(shapes), size: pick(['small', 'medium', 'large', 'extraLarge', 'huge']) })
      else if (r < 0.52) ops.push({ op: 'editorSetStickyColor', ids: some(stickies), color: { r: random(), g: random(), b: random(), a: 1 } })
      else if (r < 0.57) ops.push({ op: 'editorSetStickyTextSize', ids: some(stickies), size: pick(['small', 'large', 'huge']) })
      else if (r < 0.62) ops.push({ op: 'editorSetStickyAuthorVisible', ids: some(stickies), visible: random() < 0.5 })
      else if (r < 0.67) ops.push({ op: 'editorScaleStickyNote', id: pick(stickies.length ? stickies : ['missing']), scale: pick([0.5, 1, 1.5, 2]), x: int(100), y: int(100) })
      else if (r < 0.72) ops.push({ op: 'editorSetStickyWide', id: pick(stickies.length ? stickies : ['missing']), wide: random() < 0.5, anchor: pick(['left', 'right']) })
      else if (r < 0.76) ops.push({ op: 'editorAlignNodes', ids: some(nodes), axis: pick(['horizontal', 'vertical']), align: pick(['min', 'center', 'max']) })
      else if (r < 0.8) ops.push({ op: 'editorScaleNodes', ids: some(nodes), factor: pick([0.5, 1.5, 2]), anchor: 'center' })
      else if (r < 0.88) ops.push(UNDO)
      else if (r < 0.94) ops.push(REDO)
      else ops.push(get(pick(nodes.length ? nodes : ['missing'])))
    }
    ops.push(...END, ...nodes.slice(0, 4).map(get), ...labels.slice(0, 2).map(get), { op: 'editorGetChildren', id: P })
    scripts.push(ops)
  }
  return scripts
}

function generatedConnectors(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const int = (n: number): number => Math.round(random() * n)
  const scripts: Op[][] = []
  const colors = ['black', 'red', 'white', 'lightBlue', 'yellow', 'gray', 'green', 'violet']
  const caps = ['NONE', 'ARROW_LINES', 'CIRCLE_FILLED', 'DIAMOND_FILLED', 'TRIANGLE_FILLED', 'ROUND']
  for (let s = 0; s < 150; s++) {
    const ops: Op[] = [{ op: 'editorCreate' }]
    const layers = 2 + Math.floor(random() * 3)
    for (let i = 0; i < layers; i++) {
      ops.push(rect(P, int(400), int(300), 40 + int(120), 30 + int(80)))
    }
    const upper = 3 + layers + 12
    const anyId = (): string => `0:${3 + Math.floor(random() * (upper - 3))}`
    const mods = (): Op => (random() < 0.3 ? { pin: true } : random() < 0.2 ? { centre: true } : {})
    for (let i = 0; i < 10; i++) {
      const r = random()
      if (r < 0.3) {
        const [x1, y1, x2, y2] = [int(500), int(380), int(500), int(380)]
        ops.push({ op: 'editorConnectorBegin', x: x1, y: y1, ...mods() })
        if (random() < 0.8) ops.push({ op: 'editorConnectorDrag', x: int(500), y: int(380), ...mods() })
        if (random() < 0.8) ops.push({ op: 'editorConnectorRelease', x: x2, y: y2, moved: random() < 0.85, ...mods() })
        else ops.push({ op: 'editorConnectorCancel' })
      } else if (r < 0.38) ops.push({ op: 'editorSetConnectorLineType', ids: [anyId(), anyId()], lineType: pick(['CURVED', 'ELBOWED', 'STRAIGHT']) })
      else if (r < 0.46) ops.push({ op: 'editorSetConnectorCap', ids: [anyId()], end: pick(['start', 'end']), cap: pick(caps) })
      else if (r < 0.54) ops.push({ op: 'editorSetConnectorColor', ids: [anyId()], name: pick(colors) })
      else if (r < 0.6) ops.push({ op: 'editorSetConnectorThick', ids: [anyId()], thick: random() < 0.5 })
      else if (r < 0.66) ops.push({ op: 'editorSetConnectorDashed', ids: [anyId()], dashed: random() < 0.5 })
      else if (r < 0.78) {
        ops.push({ op: 'editorConnectorEndpointBegin', connectorId: anyId(), end: pick(['start', 'end']) })
        ops.push({ op: 'editorConnectorEndpointDrag', x: int(500), y: int(380), ...mods() })
        ops.push(random() < 0.7 ? { op: 'editorConnectorEndpointCommit' } : { op: 'editorConnectorEndpointCancel' })
      } else if (r < 0.81) {
        ops.push({ op: 'editorConnectorLineBegin', connectorId: anyId(), part: pick([{ kind: 'segment', index: int(3) }, { kind: 'curve' }, { kind: 'label' }]), x: int(500), y: int(380) })
        ops.push({ op: 'editorConnectorLineDrag', x: int(500), y: int(380) })
        ops.push(random() < 0.7 ? { op: 'editorConnectorLineCommit' } : { op: 'editorConnectorLineCancel' })
      } else if (r < 0.82) ops.push({ op: 'editorUpdateNode', id: anyId(), changes: { x: int(300), y: int(300) } })
      else if (r < 0.86)
        ops.push({
          op: 'bendConnectorThrough',
          connectorId: anyId(),
          points: Array.from({ length: int(3) }, () => ({ x: int(500), y: int(380) }))
        })
      else if (r < 0.92) ops.push(UNDO)
      else ops.push(REDO)
    }
    ops.push(...END)
    for (let i = 3; i < upper; i++) ops.push(get(`0:${i}`))
    scripts.push(ops)
  }
  return scripts
}

function generatedPen(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const int = (n: number): number => Math.round(random() * n)
  const scripts: Op[][] = []
  for (let s = 0; s < 150; s++) {
    const ops: Op[] = [{ op: 'editorCreate' }]
    if (random() < 0.4) ops.push(frame(P, int(100), int(100), 300, 300, random() < 0.5 ? { fills: [{ type: 'SOLID', color: { r: random(), g: random(), b: random(), a: 1 }, opacity: 1, visible: true }] } : {}))
    for (let i = 0; i < 14; i++) {
      const r = random()
      if (r < 0.3) ops.push({ op: 'editorPenAddVertex', x: int(300), y: int(300) })
      else if (r < 0.42) ops.push({ op: 'editorPenSetDragTangent', x: int(60) - 30, y: int(60) - 30, ...(random() < 0.3 ? { keepOpposite: random() < 0.5 } : {}), ...(random() < 0.2 ? { constrainToOpposite: true } : {}), ...(random() < 0.2 ? { oppositeTangent: random() < 0.3 ? null : { x: int(20) - 10, y: int(20) - 10 } } : {}) })
      else if (r < 0.48) ops.push({ op: 'editorPenSetPendingClose', closing: random() < 0.5 })
      else if (r < 0.52) ops.push({ op: 'editorPenSetClosingToFirst', closing: random() < 0.5 })
      else if (r < 0.56) ops.push({ op: 'editorPenSetKnotPosition', x: int(300), y: int(300) })
      else if (r < 0.62) ops.push({ op: 'editorPenCommit', closed: random() < 0.5 })
      else if (r < 0.64) ops.push({ op: 'editorPenCancel' })
      else if (r < 0.7) { ops.push({ op: 'editorPencilBegin', x: int(300), y: int(300) }); for (let k = 0; k < 2 + int(8); k++) ops.push({ op: 'editorPencilAddPoint', x: int(300), y: int(300), ...(random() < 0.2 ? { straight: true } : {}) }) }
      else if (r < 0.78) ops.push({ op: 'editorPencilCommit', ...(random() < 0.4 ? { parentId: pick(['0:3', 'missing']) } : {}) })
      else if (r < 0.8) ops.push({ op: 'editorPencilCancel' })
      else if (r < 0.84) ops.push({ op: 'editorUpdateNode', id: `0:${3 + int(4)}`, changes: { strokes: [{ type: 'SOLID', color: { r: random(), g: random(), b: random(), a: 1 }, weight: 1 + int(5), opacity: 1, visible: true, align: 'CENTER' }], strokeJoin: pick(['MITER', 'BEVEL', 'ROUND']) } })
      else if (r < 0.9) ops.push(UNDO)
      else if (r < 0.94) ops.push(REDO)
      else ops.push({ op: 'setTool', tool: pick(['PEN', 'SELECT', 'PENCIL']) })
    }
    ops.push(...END)
    for (let i = 3; i < 9; i++) ops.push(get(`0:${i}`))
    scripts.push(ops)
  }
  return scripts
}

// Arranging layers (`layout/arrange/`): ELK layouts through the shared sandbox, the line layouts,
// refusals, and undo.
hand(
  ...T(
    rect(P, 0, 0, 40, 20),
    rect(P, 100, 120, 60, 30),
    rect(P, 220, 40, 30, 50),
    {
      op: 'editorArrangeNodes',
      ids: ['0:3', '0:4', '0:5'],
      options: { layout: 'spread' }
    },
    get('0:3'),
    get('0:4'),
    get('0:5'),
    { op: 'editorState' },
    UNDO,
    get('0:3'),
    get('0:4'),
    get('0:5'),
    { op: 'editorState' },
    REDO,
    get('0:3')
  )
)
hand(
  ...T(
    ...TWO,
    ...draw(50, 30, 350, 230),
    {
      op: 'editorArrangeNodes',
      ids: ['0:3', '0:4'],
      options: { layout: 'flow', direction: 'LR', spacing: 80 }
    },
    get('0:3'),
    get('0:4'),
    get('0:6'),
    { op: 'editorState' }
  )
)
hand(
  ...T(
    { op: 'editorArrangeNodes', ids: [], options: { layout: 'row' } },
    { op: 'editorArrangeNodes', ids: ['0:3'], options: { layout: 'row' } },
    { op: 'editorArrangeNodes', ids: ['0:3', '0:4'], options: { layout: 'grid' } }
  )
)
// `arrangeLayers` reads `options.layout` before its first check
// (`layout/arrange/layers.ts:229`), so absent options is the driver's `TypeError`. `null` is the
// same read with the other message.
hand(
  ...T(
    rect(P, 0, 0, 10, 10),
    { op: 'editorArrangeNodes', ids: ['0:3'] },
    { op: 'editorArrangeNodes', ids: ['0:3'], options: null },
    { op: 'editorState' }
  )
)
// The moves land as one "Arrange" step, marked on each moved node (`source.editedFields`), and
// the action asks for a render in its `finally` (`alignment/arrange.ts:36`) before undo/redo.
hand(
  ...T(
    frame(P, 0, 0, 10, 10, { name: 'A' }),
    frame(P, 300, 0, 10, 10, { name: 'B' }),
    { op: 'editorArrangeNodes', ids: ['0:3', '0:4'], options: { layout: 'row' } },
    get('0:3'),
    get('0:4'),
    { op: 'editorEvents' },
    UNDO,
    get('0:3'),
    get('0:4'),
    { op: 'editorEvents' },
    REDO,
    get('0:3')
  )
)
// `arrangeNodes` records with `recordEdit(..., { ownStep: true })`: its step is pushed without
// taking the graph's source marks, so undo leaves the moved layers' `source.editedFields` as the
// layout set them (E11F hand case, kept by lane FLK-r).
HAND.push([
  { op: 'editorCreate' },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { x: 330, y: 251, width: 75, height: 99 } },
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { x: 355, y: 27, width: 73, height: 149 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:4', overrides: { x: 34, y: 60, width: 23, height: 40 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:4', overrides: { x: 71, y: 33, width: 25, height: 21 } },
  { op: 'createNode', type: 'SECTION', parent: '0:2', overrides: { x: 123, y: 55, width: 240, height: 180 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:7', overrides: { x: 10, y: 13, width: 67, height: 47 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:7', overrides: { x: 70, y: 22, width: 54, height: 58 } },
  { op: 'editorConnectorBegin', x: 120, y: 90, centre: true },
  { op: 'editorConnectorDrag', x: 367.5, y: 300.5, centre: true },
  { op: 'editorConnectorRelease', x: 367.5, '0': 300.5, moved: true, centre: true },
  { op: 'editorArrangeNodes', ids: ['0:3', '0:4', '0:7'], options: { layout: 'flow', columns: 2 } },
  UNDO,
  get('0:3'),
  get('0:4'),
  get('0:7'),
  REDO,
  { op: 'editorState' },
  { op: 'editorEventLog' },
  { op: 'editorEvents' }
])
// `addVectorFrameBeside` (`vector/vectorize/beside.ts`): the frame goes beside the layer, keeps
// how it draws, draws the shown paths, selects itself and records one undo step. The vectorizer
// service that traces pixels is milestone 3; these scripts hand it a finished result.
const VEC_NET = (size: number): Op => ({
  vertices: [{ x: 0, y: 0 }, { x: size, y: 0 }, { x: size, y: size }, { x: 0, y: size }],
  segments: [
    { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
  ],
  regions: []
})
const VEC_PATH = (size: number, extra: Op = {}): Op => ({
  vectorNetwork: VEC_NET(size),
  fills: [solid(1, 0, 0)],
  strokes: [],
  elements: [{ visible: true }],
  ...extra
})
const VECTORIZED = (size = 20, content: Op = {}, paths: Op[] = [VEC_PATH(size)]): Op => ({
  paths,
  texts: [],
  contentBounds: { x: 0, y: 0, width: size, height: size, ...content }
})
const vectorizeOp = (nodeId: unknown, vectorized: unknown): Op => ({
  op: 'editorAddVectorFrameBeside',
  nodeId,
  vectorized
})
const IMAGE_FRAME: Op[] = [
  node('FRAME', P, {
    name: 'Image',
    x: 10,
    y: 20,
    width: 100,
    height: 60,
    rotation: 0,
    fills: [solid(0, 0, 1)]
  })
]
hand(...IMAGE_FRAME, vectorizeOp('0:3', VECTORIZED()), { op: 'editorGetNode', id: '0:4' }, { op: 'editorGetChildren', id: '0:4' }, { op: 'editorGetNode', id: '0:3' })
hand(...IMAGE_FRAME, rect(P, 200, 20, 20, 20), vectorizeOp('0:3', VECTORIZED()), { op: 'editorGetNode', id: '0:4' })
hand(
  node('FRAME', P, { name: 'Turned', x: 40, y: 30, width: 80, height: 50, rotation: 30, opacity: 0.5 }),
  vectorizeOp('0:3', VECTORIZED()),
  { op: 'editorGetNode', id: '0:4' }
)
hand(
  node('GROUP', P, { name: 'Holder', x: 5, y: 5, width: 120, height: 90 }),
  node('FRAME', '0:3', { name: 'Inner', x: 10, y: 10, width: 60, height: 40 }),
  vectorizeOp('0:4', VECTORIZED()),
  { op: 'editorGetNode', id: '0:5' },
  { op: 'editorGetNode', id: '0:3' }
)
hand(
  node('SECTION', P, { name: 'Sheet', x: 0, y: 0, width: 300, height: 200 }),
  node('FRAME', '0:3', { name: 'In sheet', x: 20, y: 20, width: 50, height: 30 }),
  vectorizeOp('0:4', VECTORIZED()),
  { op: 'editorGetNode', id: '0:5' }
)
hand(...IMAGE_FRAME, vectorizeOp('0:3', VECTORIZED()), UNDO, { op: 'editorState' }, { op: 'editorGetNode', id: '0:3' }, REDO, { op: 'editorState' }, { op: 'editorGetNode', id: '0:4' })
hand(...IMAGE_FRAME, vectorizeOp('0:3', VECTORIZED(20, {}, [])), { op: 'editorGetChildren', id: '0:3' })
hand(
  ...IMAGE_FRAME,
  vectorizeOp('0:3', VECTORIZED(20, {}, [VEC_PATH(20), VEC_PATH(10, { elements: [{ visible: false }] }), VEC_PATH(5)])),
  { op: 'editorGetChildren', id: '0:4' }
)
hand(...IMAGE_FRAME, vectorizeOp('0:3', VECTORIZED(20, { x: 5, y: 6, width: 70, height: 40 })), { op: 'editorGetNode', id: '0:4' })
hand(...IMAGE_FRAME, vectorizeOp('0:3', VECTORIZED(200)), { op: 'editorGetNode', id: '0:4' })
hand(...IMAGE_FRAME, vectorizeOp('9:9', VECTORIZED()), { op: 'editorGetChildren', id: '0:3' })
hand(...IMAGE_FRAME, vectorizeOp('0:3', undefined))
hand(...IMAGE_FRAME, vectorizeOp('0:3', VECTORIZED()), UNDO, UNDO, REDO, REDO, { op: 'editorState' })
hand(
  node('FRAME', P, { name: 'Masked', x: 0, y: 0, width: 40, height: 40 }),
  node('RECTANGLE', P, { name: 'Mask', x: 0, y: 0, width: 40, height: 40, isMask: true }),
  node('FRAME', P, { name: 'Beside masks', x: 100, y: 0, width: 40, height: 40 }),
  vectorizeOp('0:5', VECTORIZED()),
  { op: 'editorGetNode', id: '0:6' }
)

/** Seeded arrangements: every layout, both line and ELK paths, sections, nested parents,
 * rotated parents, connectors, and refusals. */
function generatedArrange(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const int = (n: number): number => Math.floor(random() * (n + 1))
  const layouts = ['grid', 'row', 'column', 'flow', 'spread', 'pack', 'compact', 'tree', 'radial', 'network']
  const directions = ['TB', 'BT', 'LR', 'RL']
  const scripts: Op[][] = []
  for (let s = 0; s < 120; s++) {
    const ops: Op[] = [{ op: 'editorCreate' }]
    let next = 3
    const top: { id: string; x: number; y: number; w: number; h: number }[] = []
    const nested: string[] = []
    const sections: string[][] = []
    for (let i = 0; i < 2 + int(3); i++) {
      const id = `0:${next++}`
      const x = int(400)
      const y = int(300)
      if (random() < 0.4) {
        const w = 60 + int(140)
        const h = 50 + int(120)
        const rotation = random() < 0.25 ? int(350) : undefined
        ops.push(frame(P, x, y, w, h, rotation === undefined ? {} : { rotation }))
        top.push({ id, x, y, w, h })
        for (let j = 0; j < 1 + int(2); j++) {
          const child = `0:${next++}`
          nested.push(child)
          ops.push(rect(id, int(80), int(60), 20 + int(40), 15 + int(25)))
        }
      } else {
        const w = 30 + int(120)
        const h = 20 + int(80)
        ops.push(rect(P, x, y, w, h))
        top.push({ id, x, y, w, h })
      }
    }
    if (random() < 0.4) {
      const section = `0:${next++}`
      ops.push(node('SECTION', P, { x: int(200), y: int(200), width: 240, height: 180 }))
      top.push({ id: section, x: 0, y: 0, w: 240, h: 180 })
      const children: string[] = []
      for (let j = 0; j < 2; j++) {
        const child = `0:${next++}`
        nested.push(child)
        children.push(child)
        ops.push(rect(section, 10 + j * 60, int(60), 40 + int(40), 30 + int(30)))
      }
      sections.push([section, ...children])
    }
    for (let j = 0; j < int(3); j++) {
      if (top.length < 2) break
      const a = top[int(top.length - 1)]
      const b = top[int(top.length - 1)]
      if (a.id === b.id) continue
      const centre = (layer: { x: number; y: number; w: number; h: number }): [number, number] => [
        layer.x + layer.w / 2,
        layer.y + layer.h / 2
      ]
      ops.push({ op: 'editorConnectorBegin', x: centre(a)[0], y: centre(a)[1], centre: true })
      ops.push({ op: 'editorConnectorDrag', x: centre(b)[0], y: centre(b)[1], centre: true })
      ops.push({ op: 'editorConnectorRelease', x: centre(b)[0], y: centre(b)[1], moved: true, centre: true })
    }
    const targets = [...new Set(top.map((layer) => layer.id))]
    const uniqueTargets = [...new Set(targets)]
    const refusal = random() < 0.2 && nested.length > 0 && top.length > 0
    const arrangeIds = [
      ...new Set(
        refusal
          ? [top[0].id, nested[0]]
          : uniqueTargets.slice(0, 1 + int(Math.max(0, uniqueTargets.length - 1)))
      )
    ]
    ops.push({
      op: 'editorArrangeNodes',
      ids: arrangeIds,
      options: {
        layout: pick(layouts),
        direction: random() < 0.6 ? pick(directions) : undefined,
        spacing: random() < 0.6 ? 10 + int(90) : undefined,
        columns: random() < 0.4 ? 1 + int(4) : undefined
      }
    })
    if (random() < 0.3 && top.length > 1) {
      ops.push({
        op: 'editorArrangeNodes',
        ids: top.map((layer) => layer.id),
        options: { layout: pick(['row', 'column', 'grid']), columns: 1 + int(3) }
      })
    }
    ops.push(UNDO)
    for (const id of arrangeIds) ops.push(get(id))
    ops.push(REDO)
    ops.push(...END)
    scripts.push(ops)
  }
  return scripts
}

const lines = [...HAND, ...generated(SEED), ...generatedFigjam(SEED + 1),
  ...generatedConnectors(SEED + 2),
  ...generatedPen(SEED + 3), ...generatedArrange(SEED + 4)].map((ops) =>
  JSON.stringify({ fn: 'runEditorE5Script', args: [JSON.stringify(ops)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
