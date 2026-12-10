/**
 * Writes `e2/inputs.jsonl` for the E2 driver (`../e2.ts`): one
 * `{"fn":"runEditorE2Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: the driver's argument errors, then one or more scripts per layout
 *    feature (direction, wrap, gaps, padding, alignment, fixed/hug/fill sizing, min/max, absolute
 *    children, nesting, grid, text without a measurer, RTL, negative gaps and padding, strokes in
 *    layout, aspect ratio, constraints, the depth guard) and per E1 command that lays out an
 *    auto-layout parent;
 * 2. generated scripts (mulberry32, seed `SEED`): a page of auto-layout frames with random layout
 *    fields and children, then random layout runs, field edits, reorders, nudges, undo and redo.
 *
 * 3. generated scripts as in 2 (seed `SEED + 1`) whose field edits go through the editor's
 *    `editorUpdateNode`, which lays out after writing, layout mode changes included.
 *
 * Every script that nudges ends the run with `flushNudge`, `undoAction` or `redoAction` before its
 * last state, so no TS commit timer is left to fire.
 *
 * No script reads `editorView` (layout-scoped render counting is not per event in the Rust
 * driver), sets `derivedLayout` or a `.fig` source, or holds a shape with text or a connector.
 * The output is a pure function of this file: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/e2/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const SEED = 20261213
const GENERATED = 200
const EDITOR_GENERATED = 120
const GENERATED_LENGTH = 14

type Op = Record<string, unknown>

const P = '0:2'
const node = (type: string, parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type, parent, overrides })
const auto = (parent: string, mode: string, extra: Op = {}): Op =>
  node('FRAME', parent, { x: 10, y: 20, width: 200, height: 100, layoutMode: mode, ...extra })
const rect = (parent: string, w: number, h: number, extra: Op = {}): Op =>
  node('RECTANGLE', parent, { width: w, height: h, ...extra })
const text = (parent: string, extra: Op = {}): Op => node('TEXT', parent, { text: 'Hello layout', ...extra })
const stroke = (align: string, weight: number): Op => ({
  type: 'SOLID',
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 1,
  visible: true,
  align,
  weight
})
const run = (id = '0:3'): Op => ({ op: 'runLayoutForNode', id })
const END: Op[] = [{ op: 'editorState' }, { op: 'editorEvents' }]

/** A frame `0:3` of `mode` with `extra`, children built by `kids`, laid out, then `after`. */
function frameCase(mode: string, extra: Op, kids: Op[], after: Op[] = []): Op[] {
  return [{ op: 'editorCreate' }, auto(P, mode, extra), ...kids, run(), ...after, ...END]
}

const three = (parent = '0:3'): Op[] => [rect(parent, 20, 10), rect(parent, 30, 15), rect(parent, 40, 20)]

const HAND: Op[][] = [
  // no editor and argument errors
  [
    { op: 'computeLayout', id: P },
    { op: 'computeAllLayouts' },
    { op: 'runLayoutForNode', id: P },
    { op: 'runLayoutForParents', ids: [P] },
    { op: 'editorCreate' },
    { op: 'computeLayout' },
    { op: 'computeLayout', id: 3 },
    { op: 'computeAllLayouts', scopeId: 4 },
    { op: 'runLayoutForNode' },
    { op: 'runLayoutForParents', ids: 'x' },
    { op: 'runLayoutForParents', ids: [1] },
    { op: 'runLayoutForParents' },
    { op: 'computeLayout', id: 'missing' },
    { op: 'computeAllLayouts', scopeId: 'missing' },
    { op: 'runLayoutForNode', id: 'missing' },
    { op: 'runLayoutForParents', ids: ['missing', P, P] },
    { op: 'computeAllLayouts' },
    ...END
  ]
]

// direction, hug and fixed sizing, alignment
for (const mode of ['HORIZONTAL', 'VERTICAL']) {
  for (const primaryAxisAlign of ['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN']) {
    for (const counterAxisAlign of ['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']) {
      HAND.push(frameCase(mode, { primaryAxisAlign, counterAxisAlign, itemSpacing: 7 }, three()))
    }
  }
  for (const primaryAxisSizing of ['FIXED', 'HUG']) {
    for (const counterAxisSizing of ['FIXED', 'HUG']) {
      HAND.push(
        frameCase(
          mode,
          { primaryAxisSizing, counterAxisSizing, paddingTop: 3, paddingRight: 5, paddingBottom: 7, paddingLeft: 11, itemSpacing: 4 },
          three()
        )
      )
      // fill children: grow on the main axis, stretch across
      HAND.push(
        frameCase(mode, { primaryAxisSizing, counterAxisSizing, itemSpacing: 6 }, [
          rect('0:3', 20, 10, { layoutGrow: 1 }),
          rect('0:3', 30, 15, { layoutAlignSelf: 'STRETCH' }),
          rect('0:3', 40, 20, { layoutGrow: 2, layoutAlignSelf: 'STRETCH' })
        ])
      )
    }
  }
  // fractional shares
  HAND.push(
    frameCase(mode, { width: 100, height: 100, itemSpacing: 0 }, [
      rect('0:3', 1, 1, { layoutGrow: 1 }),
      rect('0:3', 1, 1, { layoutGrow: 1 }),
      rect('0:3', 1, 1, { layoutGrow: 1 })
    ])
  )
  // min and max
  HAND.push(
    frameCase(mode, { itemSpacing: 5, minWidth: 250, maxHeight: 60 }, [
      rect('0:3', 20, 10, { layoutGrow: 1, maxWidth: 30, maxHeight: 40 }),
      rect('0:3', 30, 15, { layoutGrow: 1, minWidth: 90, minHeight: 50 }),
      rect('0:3', 40, 20)
    ])
  )
  // absolute and hidden children
  HAND.push(
    frameCase(mode, { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 5 }, [
      rect('0:3', 20, 10),
      rect('0:3', 30, 15, { layoutPositioning: 'ABSOLUTE', x: 70, y: 80 }),
      rect('0:3', 40, 20, { visible: false }),
      rect('0:3', 50, 25)
    ])
  )
  // wrap
  for (const counterAxisAlignContent of ['AUTO', 'SPACE_BETWEEN']) {
    for (const counterAxisAlign of ['MIN', 'CENTER', 'MAX', 'STRETCH']) {
      HAND.push(
        frameCase(
          mode,
          { layoutWrap: 'WRAP', width: 90, height: 90, counterAxisAlignContent, counterAxisAlign, itemSpacing: 5, counterAxisSpacing: 8 },
          [...three(), ...three(), rect('0:3', 25, 12)]
        )
      )
    }
  }
  // negative gap and padding
  HAND.push(frameCase(mode, { itemSpacing: -8, primaryAxisSizing: 'HUG' }, three()))
  HAND.push(frameCase(mode, { itemSpacing: 4, paddingLeft: -10, paddingTop: -6, paddingRight: 3 }, three()))
  HAND.push(frameCase(mode, { itemSpacing: -4, paddingBottom: -5, layoutWrap: 'WRAP', width: 70 }, [...three(), ...three()]))
  // RTL
  HAND.push(frameCase(mode, { layoutDirection: 'RTL', itemSpacing: 3, paddingLeft: 4, paddingRight: 9 }, three()))
  HAND.push(
    frameCase(mode, { layoutDirection: 'RTL', itemSpacing: -6, primaryAxisSizing: 'HUG' }, [
      ...three(),
      rect('0:3', 10, 10, { layoutPositioning: 'ABSOLUTE', x: 5, y: 6 })
    ])
  )
  // strokes included in layout
  HAND.push(
    frameCase(
      mode,
      { strokesIncludedInLayout: true, strokes: [stroke('INSIDE', 3)], primaryAxisSizing: 'HUG', itemSpacing: 2 },
      [rect('0:3', 20, 10, { strokes: [stroke('OUTSIDE', 2)] }), rect('0:3', 30, 15, { strokes: [stroke('CENTER', 4)] })]
    )
  )
  HAND.push(
    frameCase(
      mode,
      {
        strokesIncludedInLayout: true,
        strokes: [stroke('CENTER', 2)],
        independentStrokeWeights: true,
        borderTopWeight: 1,
        borderRightWeight: 2,
        borderBottomWeight: 3,
        borderLeftWeight: 4,
        counterAxisSizing: 'HUG'
      },
      three()
    )
  )
  // text without a measurer
  HAND.push(
    frameCase(mode, { itemSpacing: 3, primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }, [
      text('0:3', { textAutoResize: 'WIDTH_AND_HEIGHT', width: 0, height: 0 }),
      text('0:3', { textAutoResize: 'WIDTH_AND_HEIGHT', width: 40, height: 18 }),
      text('0:3', { textAutoResize: 'HEIGHT', width: 50, height: 0, fontSize: 20 }),
      text('0:3', { textAutoResize: 'HEIGHT', width: 50, height: 0, lineHeight: { value: 150, unit: 'PERCENT' } }),
      text('0:3', { textAutoResize: 'NONE', width: 30, height: 12, layoutAlignSelf: 'STRETCH' }),
      text('0:3', { textAutoResize: 'TRUNCATE', width: 30, height: 12 }),
      text('0:3', { textAutoResize: 'HEIGHT', width: 60, height: 20, layoutGrow: 1 })
    ])
  )
  // aspect ratio
  HAND.push(
    frameCase(mode, { itemSpacing: 2, counterAxisAlign: 'STRETCH' }, [
      rect('0:3', 20, 10, { targetAspectRatio: { x: 2, y: 1 }, layoutGrow: 1 }),
      rect('0:3', 30, 30, { targetAspectRatio: { x: 1, y: 1 } }),
      rect('0:3', 16, 9, { targetAspectRatio: { x: 16, y: 9 }, layoutAlignSelf: 'STRETCH' })
    ])
  )
  // nested auto layout
  HAND.push([
    { op: 'editorCreate' },
    auto(P, mode, { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 5, paddingLeft: 2 }),
    auto('0:3', mode === 'HORIZONTAL' ? 'VERTICAL' : 'HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 3 }),
    rect('0:4', 10, 10),
    rect('0:4', 12, 14),
    auto('0:3', mode, { primaryAxisSizing: 'FIXED', counterAxisSizing: 'FIXED', width: 50, height: 40, layoutGrow: 1 }),
    rect('0:7', 10, 10, { layoutGrow: 1 }),
    auto('0:3', mode, { primaryAxisSizing: 'HUG', counterAxisSizing: 'FIXED', layoutAlignSelf: 'STRETCH' }),
    rect('0:9', 8, 8, { layoutAlignSelf: 'STRETCH' }),
    run('0:3'),
    { op: 'updateNode', id: '0:5', changes: { width: 33 } },
    run('0:5'),
    { op: 'computeAllLayouts' },
    ...END
  ])
}

// grid
const track = (sizing: string, value = 1): Op => ({ sizing, value })
for (const sizing of [
  ['FIXED', 'FIXED'],
  ['HUG', 'HUG'],
  ['FIXED', 'HUG']
]) {
  HAND.push(
    frameCase(
      'GRID',
      {
        primaryAxisSizing: sizing[0],
        counterAxisSizing: sizing[1],
        width: 300,
        height: 200,
        gridTemplateColumns: [track('FR', 1), track('FIXED', 60), track('FR', 2), track('AUTO')],
        gridTemplateRows: [track('FIXED', 40), track('FR', 1)],
        gridColumnGap: 6,
        gridRowGap: 4,
        paddingLeft: 5,
        paddingTop: 3
      },
      [
        rect('0:3', 20, 10),
        rect('0:3', 30, 15, { gridPosition: { column: 2, row: 1, columnSpan: 2, rowSpan: 1 } }),
        rect('0:3', 25, 12, { gridChildHorizontalAlign: 'CENTER', gridChildVerticalAlign: 'MAX' }),
        rect('0:3', 18, 18, { gridChildHorizontalAlign: 'MAX' }),
        rect('0:3', 10, 10, { layoutPositioning: 'ABSOLUTE', x: 3, y: 4 }),
        rect('0:3', 10, 10, { visible: false }),
        rect('0:3', 22, 8, { gridPosition: { column: 0, row: 0, columnSpan: 2, rowSpan: 1 } })
      ]
    )
  )
}
HAND.push(
  frameCase('GRID', { layoutDirection: 'RTL', gridTemplateColumns: [track('FIXED', 50), track('FIXED', 70)], gridColumnGap: 10 }, [
    rect('0:3', 20, 10),
    rect('0:3', 30, 15),
    rect('0:3', 25, 12)
  ])
)
HAND.push([
  { op: 'editorCreate' },
  auto(P, 'VERTICAL', { primaryAxisSizing: 'HUG', itemSpacing: 4 }),
  node('FRAME', '0:3', { width: 120, height: 80, layoutMode: 'GRID', gridTemplateColumns: [track('FR', 1), track('FR', 1)], gridTemplateRows: [track('AUTO')] }),
  rect('0:4', 20, 30),
  rect('0:4', 30, 40),
  auto('0:4', 'HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
  rect('0:7', 5, 5),
  run('0:3'),
  { op: 'computeAllLayouts', scopeId: '0:3' },
  ...END
])

// a hugging frame that resizes places its absolute children by their constraints
HAND.push(
  frameCase('HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }, [
    rect('0:3', 20, 10),
    rect('0:3', 10, 10, { layoutPositioning: 'ABSOLUTE', x: 150, y: 5, horizontalConstraint: 'MAX', verticalConstraint: 'CENTER' }),
    rect('0:3', 10, 10, { layoutPositioning: 'ABSOLUTE', x: 20, y: 50, horizontalConstraint: 'STRETCH', verticalConstraint: 'SCALE' })
  ], [{ op: 'updateNode', id: '0:4', changes: { width: 80 } }, run('0:4'), run('0:3')])
)

// the depth guard: 130 nested hugging frames
{
  const ops: Op[] = [{ op: 'editorCreate' }]
  let parent = P
  for (let i = 0; i < 130; i++) {
    ops.push(auto(parent, i % 2 ? 'VERTICAL' : 'HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', paddingLeft: 1 }))
    parent = `0:${3 + i}`
  }
  ops.push(rect(parent, 5, 5), run('0:3'), { op: 'computeLayout', id: '0:10' }, { op: 'computeAllLayouts' }, ...END)
  HAND.push(ops)
  const fixed: Op[] = [{ op: 'editorCreate' }]
  parent = P
  for (let i = 0; i < 130; i++) {
    fixed.push(auto(parent, 'HORIZONTAL', { width: 300 - i, height: 300 - i }))
    parent = `0:${3 + i}`
  }
  fixed.push(run('0:3'), ...END)
  HAND.push(fixed)
}

// E1 commands that lay out an auto-layout parent
HAND.push(
  frameCase('HORIZONTAL', { itemSpacing: 5, primaryAxisSizing: 'HUG' }, three(), [
    { op: 'setChildOrder', parentId: '0:3', order: ['0:6', '0:4', '0:5'], label: 'Reorder' },
    { op: 'select', ids: ['0:4'] },
    { op: 'bringToFront' },
    { op: 'sendBackward' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'setNodeVisibility', id: '0:5', visible: false },
    { op: 'undoAction' },
    { op: 'select', ids: ['0:5', '0:6'] },
    { op: 'groupSelected' },
    { op: 'undoAction' },
    { op: 'select', ids: ['0:4'] },
    { op: 'moveToPage', pageId: P }
  ])
)

// arrow-key nudges: reorders in a flow (row, column, RTL), moves outside one, locked and
// absolute layers, runs that end with flushNudge, undo or redo
const nudges = (ops: Op[]): Op[] => [...ops, ...END]
for (const mode of ['HORIZONTAL', 'VERTICAL']) {
  for (const layoutDirection of ['LTR', 'RTL']) {
    HAND.push(
      nudges([
        { op: 'editorCreate' },
        auto(P, mode, { itemSpacing: 5, primaryAxisSizing: 'HUG', layoutDirection }),
        ...three(),
        rect('0:3', 9, 9, { layoutPositioning: 'ABSOLUTE', x: 3, y: 3 }),
        rect('0:3', 11, 11),
        run(),
        { op: 'nudgeSelected', dx: 1, dy: 0 },
        { op: 'select', ids: ['0:4'] },
        { op: 'nudgeSelected', dx: 1, dy: 0 },
        { op: 'nudgeSelected', dx: 0, dy: 1 },
        { op: 'nudgeSelected', dx: 10, dy: 10 },
        { op: 'flushNudge' },
        { op: 'flushNudge' },
        { op: 'select', ids: ['0:5', '0:6'] },
        { op: 'nudgeSelected', dx: -1, dy: -1 },
        { op: 'nudgeSelected', dx: -1, dy: -1 },
        { op: 'nudgeSelected', dx: -1, dy: -1 },
        { op: 'undoAction' },
        { op: 'redoAction' },
        { op: 'select', ids: ['0:7', '0:8'] },
        { op: 'nudgeSelected', dx: 1, dy: 1 },
        { op: 'nudgeSelected', dx: 0, dy: 0 },
        { op: 'undoAction' },
        { op: 'undoAction' },
        { op: 'redoAction' }
      ])
    )
  }
}
HAND.push(
  nudges([
    { op: 'nudgeSelected', dx: 1, dy: 0 },
    { op: 'flushNudge' },
    { op: 'editorCreate' },
    { op: 'nudgeSelected', dx: 1 },
    { op: 'nudgeSelected', dx: 'x', dy: 0 },
    { op: 'nudgeSelected', dx: 1, dy: 0 },
    { op: 'flushNudge' },
    rect(P, 10, 10, { x: 5, y: 5 }),
    rect(P, 10, 10, { x: 50, y: 5, locked: true }),
    node('GROUP', P, {}),
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'nudgeSelected', dx: 1, dy: 0 },
    { op: 'nudgeSelected', dx: 1, dy: 0 },
    { op: 'flushNudge' },
    { op: 'select', ids: ['0:4'] },
    { op: 'nudgeSelected', dx: 5, dy: 5 },
    { op: 'flushNudge' },
    { op: 'select', ids: ['0:3'] },
    { op: 'groupSelected' },
    { op: 'nudgeSelected', dx: 0, dy: 3 },
    { op: 'select', ids: ['0:3'] },
    { op: 'nudgeSelected', dx: 2, dy: 0 },
    { op: 'flushNudge' },
    { op: 'undoAction' },
    { op: 'undoAction' }
  ])
)
// a nudge that reorders inside a hugging frame nested in another flow
HAND.push(
  nudges([
    { op: 'editorCreate' },
    auto(P, 'VERTICAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 4 }),
    auto('0:3', 'HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 2 }),
    rect('0:4', 10, 30),
    rect('0:4', 20, 10),
    rect('0:3', 5, 5),
    run('0:3'),
    { op: 'select', ids: ['0:5'] },
    { op: 'nudgeSelected', dx: 1, dy: 0 },
    { op: 'nudgeSelected', dx: 0, dy: 1 },
    { op: 'select', ids: ['0:4'] },
    { op: 'nudgeSelected', dx: 0, dy: 1 },
    { op: 'flushNudge' },
    { op: 'undoAction' },
    { op: 'redoAction' }
  ])
)

// the editor's updateNode: layout fields, sizing, layout mode changes, a child's size in a
// hugging parent, showing and hiding in a flow and in a group, nested frames, a missing layer,
// argument errors, and undo of a step around it
for (const mode of ['HORIZONTAL', 'VERTICAL', 'GRID']) {
  HAND.push(
    frameCase(mode, { itemSpacing: 4, primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }, three(), [
      { op: 'editorUpdateNode', id: '0:3', changes: { itemSpacing: 12, paddingLeft: 6, paddingTop: 2 } },
      { op: 'editorUpdateNode', id: '0:4', changes: { width: 50, height: 7 } },
      { op: 'editorUpdateNode', id: '0:5', changes: { visible: false } },
      { op: 'editorUpdateNode', id: '0:5', changes: { visible: true, layoutGrow: 1 } },
      { op: 'editorUpdateNode', id: '0:3', changes: { primaryAxisSizing: 'FIXED', width: 300 } },
      { op: 'editorUpdateNode', id: '0:6', changes: { layoutPositioning: 'ABSOLUTE', x: 7, y: 9 } },
      { op: 'editorUpdateNode', id: '0:3', changes: { layoutMode: 'NONE' } },
      { op: 'editorUpdateNode', id: '0:4', changes: { x: 100 } },
      { op: 'editorUpdateNode', id: '0:3', changes: { layoutMode: mode === 'GRID' ? 'HORIZONTAL' : 'GRID' } },
      { op: 'editorUpdateNode', id: '0:3', changes: { layoutMode: mode, layoutWrap: 'WRAP', width: 40 } }
    ])
  )
}
HAND.push([
  { op: 'editorUpdateNode', id: P, changes: {} },
  { op: 'editorCreate' },
  { op: 'editorUpdateNode', changes: {} },
  { op: 'editorUpdateNode', id: 4, changes: {} },
  { op: 'editorUpdateNode', id: P, changes: 3 },
  { op: 'editorUpdateNode', id: 'missing', changes: { width: 3 } },
  { op: 'editorUpdateNode', id: P, changes: null },
  auto(P, 'VERTICAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 3 }),
  auto('0:3', 'HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 2 }),
  rect('0:4', 10, 10),
  rect('0:4', 20, 15),
  node('GROUP', P, {}),
  rect('0:7', 10, 10, { x: 200, y: 200 }),
  rect('0:7', 10, 10, { x: 230, y: 240 }),
  run('0:3'),
  { op: 'editorUpdateNode', id: '0:5', changes: { width: 40, height: 30 } },
  { op: 'editorUpdateNode', id: '0:4', changes: { paddingLeft: 9, counterAxisAlign: 'CENTER' } },
  { op: 'editorUpdateNode', id: '0:9', changes: { visible: false } },
  { op: 'editorUpdateNode', id: '0:9', changes: { visible: true, width: 30 } },
  { op: 'editorUpdateNode', id: '0:8', changes: { x: 150 } },
  { op: 'setChildOrder', parentId: '0:4', order: ['0:6', '0:5'], label: 'Reorder' },
  { op: 'editorUpdateNode', id: '0:6', changes: { layoutGrow: 1 } },
  { op: 'undoAction' },
  { op: 'redoAction' },
  ...END
])

/** mulberry32: a small deterministic PRNG. */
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

function generated(seed: number, count: number, update: 'updateNode' | 'editorUpdateNode'): Op[][] {
  const editor = update === 'editorUpdateNode'
  const random = mulberry32(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)] as T
  const int = (lo: number, hi: number) => lo + Math.floor(random() * (hi - lo + 1))
  const layoutFields = (): Op => {
    const fields: Op = {}
    if (random() < 0.6) fields.primaryAxisSizing = pick(['FIXED', 'HUG'])
    if (random() < 0.6) fields.counterAxisSizing = pick(['FIXED', 'HUG'])
    if (random() < 0.5) fields.primaryAxisAlign = pick(['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN'])
    if (random() < 0.5) fields.counterAxisAlign = pick(['MIN', 'CENTER', 'MAX', 'STRETCH'])
    if (random() < 0.5) fields.itemSpacing = pick([0, 2, 5, 8, 10, 12.5, -4])
    if (random() < 0.3) fields.counterAxisSpacing = pick([0, 3, 6])
    if (random() < 0.3) fields.layoutWrap = pick(['WRAP', 'NO_WRAP'])
    if (random() < 0.4) fields.paddingLeft = pick([0, 4, 8, 16])
    if (random() < 0.4) fields.paddingTop = pick([0, 4, 8, 16])
    if (random() < 0.3) fields.paddingRight = pick([0, 3, 12])
    if (random() < 0.3) fields.paddingBottom = pick([0, 3, 12])
    if (random() < 0.1) fields.layoutDirection = pick(['LTR', 'RTL', 'AUTO'])
    if (editor && random() < 0.15) fields.layoutMode = pick(['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID'])
    return fields
  }
  const childFields = (): Op => {
    const fields: Op = {}
    if (random() < 0.3) fields.layoutGrow = pick([0, 1, 2])
    if (random() < 0.3) fields.layoutAlignSelf = pick(['AUTO', 'MIN', 'CENTER', 'MAX', 'STRETCH'])
    if (random() < 0.08) fields.layoutPositioning = pick(['ABSOLUTE', 'AUTO'])
    if (random() < 0.08) fields.visible = random() < 0.5
    if (random() < 0.1) fields.minWidth = pick([null, 10, 30])
    if (random() < 0.1) fields.maxWidth = pick([null, 25, 60])
    if (random() < 0.08) fields.minHeight = pick([null, 12])
    return fields
  }
  const scripts: Op[][] = []
  for (let n = 0; n < count; n++) {
    const ops: Op[] = [{ op: 'editorCreate' }]
    const frames: string[] = []
    const all: string[] = []
    let next = 3
    const add = (type: string, parent: string, overrides: Op) => {
      ops.push(node(type, parent, overrides))
      const id = `0:${next++}`
      all.push(id)
      return id
    }
    const roots = int(1, 2)
    for (let r = 0; r < roots; r++) {
      const id = add('FRAME', P, {
        x: int(0, 400),
        y: int(0, 400),
        width: int(40, 300),
        height: int(30, 200),
        layoutMode: pick(['HORIZONTAL', 'VERTICAL', 'HORIZONTAL', 'VERTICAL', 'GRID', 'NONE']),
        ...layoutFields()
      })
      frames.push(id)
    }
    const count = int(2, 9)
    for (let c = 0; c < count; c++) {
      const parent = pick(frames)
      if (random() < 0.25 && frames.length < 6) {
        frames.push(
          add('FRAME', parent, {
            width: int(10, 120),
            height: int(10, 90),
            layoutMode: pick(['HORIZONTAL', 'VERTICAL', 'NONE']),
            ...layoutFields(),
            ...childFields()
          })
        )
      } else {
        add(pick(['RECTANGLE', 'ELLIPSE', 'RECTANGLE']), parent, { width: int(1, 80), height: int(1, 60), x: int(0, 50), y: int(0, 50), ...childFields() })
      }
    }
    for (let i = 0; i < GENERATED_LENGTH; i++) {
      const r = random()
      if (r < 0.25) ops.push(run(pick(all)))
      else if (r < 0.32) ops.push({ op: 'computeLayout', id: pick(frames) })
      else if (r < 0.37) ops.push({ op: 'computeAllLayouts', ...(random() < 0.5 ? { scopeId: pick(frames) } : {}) })
      else if (r < 0.42) ops.push({ op: 'runLayoutForParents', ids: [pick(frames), pick(all)] })
      else if (r < 0.62) ops.push({ op: update, id: pick(frames), changes: layoutFields() })
      else if (r < 0.75) {
        const changes = childFields()
        if (random() < 0.5) changes.width = int(1, 150)
        if (random() < 0.5) changes.height = int(1, 120)
        ops.push({ op: update, id: pick(all), changes })
      } else if (r < 0.82) {
        const parent = pick(frames)
        ops.push({ op: 'setChildOrder', parentId: parent, order: [...all].filter(() => random() < 0.5), label: 'Reorder' })
      } else if (r < 0.88) {
        ops.push({ op: 'select', ids: [pick(all)] }, { op: pick(['bringForward', 'sendBackward', 'bringToFront', 'sendToBack']) })
      } else if (r < 0.91) {
        ops.push({ op: 'select', ids: [pick(all), pick(all)] })
        for (let k = int(1, 3); k > 0; k--) {
          ops.push({ op: 'nudgeSelected', dx: pick([-10, -1, 0, 1, 10]), dy: pick([-1, 0, 1]) })
        }
        if (random() < 0.6) ops.push({ op: 'flushNudge' })
      } else if (r < 0.96) ops.push({ op: 'undoAction' })
      else ops.push({ op: 'redoAction' })
    }
    ops.push({ op: 'flushNudge' }, ...END)
    scripts.push(ops)
  }
  return scripts
}

const lines = [
  ...HAND,
  ...generated(SEED, GENERATED, 'updateNode'),
  ...generated(SEED + 1, EDITOR_GENERATED, 'editorUpdateNode')
].map((ops) =>
  JSON.stringify({ fn: 'runEditorE2Script', args: [JSON.stringify(ops)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
