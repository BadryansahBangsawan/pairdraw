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
 * driver) or holds a shape with text or a connector. Only the last hand-written block (`D_HAND`)
 * sets `derivedLayout` or a `.fig` source.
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
const PREVIEW_GENERATED = 120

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

// node previews and the layout-mode actions (lane G), written after every case above so their
// lines keep their place
const PREVIEW_HAND: Op[][] = []
const undoRedo: Op[] = [{ op: 'undoAction' }, { op: 'editorState' }, { op: 'redoAction' }, { op: 'editorState' }]
const pos = (column: number, row: number, columnSpan = 1, rowSpan = 1): Op => ({ column, row, columnSpan, rowSpan })
const gridFrame = (extra: Op = {}): Op =>
  auto(P, 'GRID', {
    width: 360,
    height: 200,
    gridTemplateColumns: [track('FR', 1), track('FIXED', 60), track('FR', 2)],
    gridTemplateRows: [track('FIXED', 40), track('FR', 1)],
    ...extra
  })
// argument errors, no editor, and preview calls before any preview
PREVIEW_HAND.push([
  { op: 'setLayoutMode', id: '0:3', mode: 'HORIZONTAL' },
  { op: 'beginNodePreview' },
  { op: 'previewClosed' },
  { op: 'editorCreate' },
  { op: 'setLayoutMode', mode: 'HORIZONTAL' },
  { op: 'setLayoutMode', id: '0:3' },
  { op: 'setLayoutMode', id: '0:3', mode: 'horizontal' },
  { op: 'setLayoutMode', id: '0:3', mode: 3 },
  { op: 'setLayoutPositioning', ids: 'x', positioning: 'AUTO' },
  { op: 'setLayoutPositioning', ids: [], positioning: 'RELATIVE' },
  { op: 'setLayoutPositioning', positioning: 'AUTO' },
  { op: 'setGridPlacement', ids: [1] },
  { op: 'setGridPlacement', ids: ['0:3'], column: 'x' },
  { op: 'setGridPlacement', ids: ['0:3'], rowSpan: null },
  { op: 'removeGridTrack', id: '0:3', prop: 'columns', index: 0 },
  { op: 'removeGridTrack', id: '0:3', prop: 'gridTemplateRows' },
  { op: 'removeGridTrack', prop: 'gridTemplateRows', index: 0 },
  { op: 'beginNodePreview', label: 3 },
  { op: 'previewUpdate', id: '0:3', changes: { width: 1 } },
  { op: 'previewCommit' },
  { op: 'previewCancel' },
  { op: 'previewClosed' },
  { op: 'cancelNodePreviews' },
  { op: 'previewUpdate', changes: {} },
  { op: 'previewUpdate', id: '0:3', changes: 3 },
  { op: 'previewUpdate', id: '0:3', changes: { width: 'x' } },
  { op: 'setLayoutMode', id: 'missing', mode: 'GRID' },
  { op: 'setLayoutPositioning', ids: ['missing'], positioning: 'ABSOLUTE' },
  { op: 'setGridPlacement', ids: ['missing'], column: 2 },
  { op: 'removeGridTrack', id: 'missing', prop: 'gridTemplateColumns', index: 0 },
  ...END
])
// setLayoutMode: each mode from each mode, hugging and fixed, with undo and redo
for (const from of ['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID']) {
  for (const to of ['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID']) {
    for (const sizing of from === 'NONE' ? ['FIXED'] : ['FIXED', 'HUG']) {
      PREVIEW_HAND.push([
        { op: 'editorCreate' },
        auto(P, from, {
          primaryAxisSizing: sizing,
          counterAxisSizing: 'FIXED',
          itemSpacing: 7,
          paddingLeft: 5,
          layoutWrap: 'WRAP',
          ...(from === 'GRID' ? { gridTemplateColumns: [track('FR')], gridTemplateRows: [track('FR')] } : {})
        }),
        ...three(),
        rect('0:3', 120, 30, { gridPosition: pos(3, 2, 2, 1) }),
        run(),
        { op: 'setLayoutMode', id: '0:3', mode: to },
        { op: 'editorState' },
        ...undoRedo,
        ...END
      ])
    }
  }
}
// a grid that returns with fewer tracks than its placements; empty frames; a group
PREVIEW_HAND.push(
  [
    { op: 'editorCreate' },
    auto(P, 'HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
    rect('0:3', 20, 10, { gridPosition: pos(4, 3, 3, 2) }),
    rect('0:3', 20, 10, { gridPosition: pos(0, 2, 1, 5) }),
    rect('0:3', 20, 10, { gridPosition: pos(1, 1, 1, 1) }),
    rect('0:3', 20, 10, { gridPosition: null }),
    run(),
    { op: 'setLayoutMode', id: '0:3', mode: 'GRID' },
    ...undoRedo,
    ...END
  ],
  [
    { op: 'editorCreate' },
    auto(P, 'NONE', { primaryAxisSizing: 'HUG' }),
    { op: 'setLayoutMode', id: '0:3', mode: 'GRID' },
    { op: 'setLayoutMode', id: '0:3', mode: 'GRID' },
    { op: 'setLayoutMode', id: '0:3', mode: 'NONE' },
    { op: 'setLayoutMode', id: '0:3', mode: 'VERTICAL' },
    ...undoRedo,
    { op: 'undoAction' },
    { op: 'undoAction' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    rect(P, 20, 10, { x: 5, y: 5 }),
    rect(P, 30, 40, { x: 50, y: 15 }),
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'groupSelected' },
    { op: 'setLayoutMode', id: '0:5', mode: 'NONE' },
    { op: 'setLayoutMode', id: '0:5', mode: 'HORIZONTAL' },
    ...undoRedo,
    ...END
  ],
  [
    { op: 'editorCreate' },
    rect(P, 20, 10, { x: 5, y: 5 }),
    rect(P, 30, 40, { x: 50, y: 15 }),
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'groupSelected' },
    { op: 'setLayoutMode', id: '0:5', mode: 'GRID' },
    ...undoRedo,
    ...END
  ],
  [
    { op: 'editorCreate' },
    auto(P, 'HORIZONTAL', { primaryAxisSizing: 'HUG' }),
    ...three(),
    run(),
    { op: 'setReadOnly', readOnly: true },
    { op: 'setLayoutMode', id: '0:3', mode: 'NONE' },
    { op: 'setLayoutPositioning', ids: ['0:4'], positioning: 'ABSOLUTE' },
    { op: 'setGridPlacement', ids: ['0:4'], column: 1 },
    { op: 'removeGridTrack', id: '0:3', prop: 'gridTemplateRows', index: 0 },
    { op: 'beginNodePreview' },
    { op: 'cancelNodePreviews' },
    { op: 'setReadOnly', readOnly: false },
    { op: 'setLayoutMode', id: '0:3', mode: 'NONE' },
    ...END
  ],
  // a nested auto layout inside a hugging one: the mode change moves layers in both
  [
    { op: 'editorCreate' },
    auto(P, 'VERTICAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 4 }),
    node('FRAME', '0:3', { width: 50, height: 40, layoutMode: 'NONE' }),
    rect('0:4', 10, 10, { x: 3, y: 4 }),
    rect('0:4', 12, 30, { x: 20, y: 1 }),
    rect('0:3', 25, 25),
    run(),
    { op: 'setLayoutMode', id: '0:4', mode: 'HORIZONTAL' },
    { op: 'setLayoutMode', id: '0:4', mode: 'GRID' },
    { op: 'setLayoutMode', id: '0:3', mode: 'NONE' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorState' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    ...END
  ]
)
// setLayoutPositioning
PREVIEW_HAND.push(
  [
    { op: 'editorCreate' },
    auto(P, 'HORIZONTAL', { primaryAxisSizing: 'HUG', itemSpacing: 5 }),
    ...three(),
    node('FRAME', P, { width: 80, height: 80 }),
    rect('0:7', 10, 10),
    run(),
    { op: 'setLayoutPositioning', ids: ['0:4', 'missing', '0:8', '0:7', '0:5'], positioning: 'ABSOLUTE' },
    { op: 'editorState' },
    { op: 'setLayoutPositioning', ids: ['0:4'], positioning: 'ABSOLUTE' },
    { op: 'setLayoutPositioning', ids: ['0:6'], positioning: 'AUTO' },
    { op: 'setLayoutPositioning', ids: [], positioning: 'AUTO' },
    { op: 'setLayoutPositioning', ids: ['0:5', '0:4'], positioning: 'AUTO' },
    ...undoRedo,
    { op: 'undoAction' },
    { op: 'undoAction' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    auto(P, 'GRID', { gridTemplateColumns: [track('FR'), track('FR')], gridTemplateRows: [track('FR')] }),
    ...three(),
    { op: 'setLayoutPositioning', ids: ['0:5'], positioning: 'ABSOLUTE' },
    ...undoRedo,
    ...END
  ]
)
// setGridPlacement
PREVIEW_HAND.push(
  [
    { op: 'editorCreate' },
    gridFrame(),
    rect('0:3', 20, 10),
    rect('0:3', 20, 10, { gridPosition: pos(2, 1, 1, 1) }),
    rect('0:3', 20, 10, { gridPosition: null }),
    auto(P, 'HORIZONTAL'),
    rect('0:7', 20, 10),
    run(),
    { op: 'setGridPlacement', ids: ['0:4', '0:8', '0:3'], column: 2, row: 2 },
    { op: 'editorState' },
    { op: 'setGridPlacement', ids: ['0:4'], column: 2, row: 2 },
    { op: 'setGridPlacement', ids: ['0:5'], column: 0, row: 0, columnSpan: 1, rowSpan: 1 },
    { op: 'setGridPlacement', ids: ['0:6'] },
    { op: 'setGridPlacement', ids: ['0:6'], column: 0 },
    { op: 'setGridPlacement', ids: ['0:4', '0:5', '0:6'], columnSpan: 2.5, rowSpan: 1.4 },
    { op: 'setGridPlacement', ids: ['0:4'], column: -0.5, row: 1.5, columnSpan: 0 },
    { op: 'setGridPlacement', ids: ['0:4'], column: { $num: 'NaN' } },
    { op: 'setGridPlacement', ids: ['0:4'], column: { $num: 'NaN' } },
    { op: 'setGridPlacement', ids: ['0:6'], column: { $num: '-0' }, row: -0.4 },
    { op: 'setGridPlacement', ids: ['0:4', '0:5', '0:6'], column: 0, row: 0, columnSpan: 1, rowSpan: 1 },
    ...undoRedo,
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    ...END
  ]
)
// an infinite grid line, alone: taffy and Yoga may place it apart (see rust/research/layout-diffs-e2.md)
PREVIEW_HAND.push([
  { op: 'editorCreate' },
  gridFrame(),
  rect('0:3', 20, 10),
  rect('0:3', 20, 10, { gridPosition: pos(2, 1, 1, 1) }),
  run(),
  { op: 'setGridPlacement', ids: ['0:5'], row: { $num: 'Infinity' }, column: { $num: '-Infinity' } },
  ...undoRedo,
  ...END
])
// removeGridTrack
for (const prop of ['gridTemplateColumns', 'gridTemplateRows']) {
  PREVIEW_HAND.push([
    { op: 'editorCreate' },
    gridFrame(),
    rect('0:3', 20, 10, { gridPosition: pos(3, 2, 1, 1) }),
    rect('0:3', 20, 10, { gridPosition: pos(2, 1, 2, 2) }),
    rect('0:3', 20, 10, { gridPosition: pos(0, 2, 3, 1) }),
    rect('0:3', 20, 10),
    run(),
    { op: 'removeGridTrack', id: '0:3', prop, index: 5 },
    { op: 'removeGridTrack', id: '0:3', prop, index: -1 },
    { op: 'removeGridTrack', id: '0:3', prop, index: 0.5 },
    { op: 'removeGridTrack', id: '0:3', prop, index: { $num: 'NaN' } },
    { op: 'editorState' },
    { op: 'removeGridTrack', id: '0:3', prop, index: 1 },
    { op: 'editorState' },
    { op: 'removeGridTrack', id: '0:3', prop, index: 0 },
    { op: 'removeGridTrack', id: '0:3', prop, index: 0 },
    { op: 'removeGridTrack', id: '0:3', prop, index: 0 },
    { op: 'removeGridTrack', id: '0:4', prop, index: 0 },
    ...undoRedo,
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'setLayoutMode', id: '0:3', mode: 'HORIZONTAL' },
    { op: 'removeGridTrack', id: '0:3', prop, index: 0 },
    ...END
  ])
}
// node previews: commit, cancel, a second begin, no change, layout-only layers, groups
PREVIEW_HAND.push(
  [
    { op: 'editorCreate' },
    auto(P, 'HORIZONTAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 3 }),
    ...three(),
    run(),
    { op: 'beginNodePreview', label: 'Resize' },
    { op: 'previewClosed' },
    { op: 'previewUpdate', id: '0:4', changes: { width: 50 } },
    { op: 'previewUpdate', id: '0:4', changes: { width: 60, height: 12 } },
    { op: 'previewUpdate', id: 'missing', changes: { width: 60 } },
    { op: 'editorState' },
    { op: 'previewCommit' },
    { op: 'previewClosed' },
    { op: 'previewUpdate', id: '0:5', changes: { width: 90 } },
    { op: 'previewCommit' },
    { op: 'previewCancel' },
    ...undoRedo,
    { op: 'undoAction' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    auto(P, 'VERTICAL', { primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
    ...three(),
    run(),
    { op: 'beginNodePreview' },
    { op: 'previewUpdate', id: '0:5', changes: { height: 70, layoutGrow: 1 } },
    { op: 'previewUpdate', id: '0:3', changes: { itemSpacing: 9 } },
    { op: 'previewCancel' },
    { op: 'previewClosed' },
    { op: 'editorState' },
    { op: 'beginNodePreview', label: 'A' },
    { op: 'previewUpdate', id: '0:4', changes: { width: 5 } },
    { op: 'beginNodePreview', label: 'B' },
    { op: 'previewUpdate', id: '0:4', changes: { width: 7 } },
    { op: 'cancelNodePreviews' },
    { op: 'cancelNodePreviews' },
    { op: 'beginNodePreview', label: 'C' },
    { op: 'previewUpdate', id: '0:4', changes: { width: 8 } },
    { op: 'previewUpdate', id: '0:4', changes: { width: 20 } },
    { op: 'previewCommit' },
    { op: 'beginNodePreview', label: 'D' },
    { op: 'previewUpdate', id: '0:3', changes: { visible: false } },
    { op: 'previewUpdate', id: '0:6', changes: { layoutPositioning: 'ABSOLUTE', x: 100 } },
    { op: 'setLayoutMode', id: '0:3', mode: 'NONE' },
    { op: 'previewUpdate', id: '0:6', changes: { x: 200 } },
    { op: 'previewClosed' },
    ...undoRedo,
    ...END
  ],
  [
    { op: 'editorCreate' },
    rect(P, 20, 10, { x: 5, y: 5 }),
    rect(P, 30, 40, { x: 50, y: 15 }),
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'groupSelected' },
    { op: 'beginNodePreview', label: 'Move' },
    { op: 'previewUpdate', id: '0:3', changes: { x: -40, y: 90 } },
    { op: 'previewUpdate', id: '0:4', changes: { width: 300 } },
    { op: 'editorState' },
    { op: 'previewCommit' },
    ...undoRedo,
    { op: 'undoAction' },
    { op: 'beginNodePreview', label: 'Hide' },
    { op: 'previewUpdate', id: '0:3', changes: { visible: false } },
    { op: 'previewUpdate', id: '0:4', changes: { visible: false } },
    { op: 'previewCommit' },
    ...undoRedo,
    ...END
  ],
  [
    { op: 'editorCreate' },
    rect(P, 20, 10, { x: 5, y: 5, name: 'A' }),
    { op: 'beginNodePreview' },
    { op: 'previewUpdate', id: '0:3', changes: { x: 6 } },
    { op: 'previewUpdate', id: '0:3', changes: { x: 5 } },
    { op: 'previewCommit' },
    { op: 'editorState' },
    { op: 'beginNodePreview' },
    { op: 'previewUpdate', id: '0:3', changes: { x: 5 } },
    { op: 'previewCommit' },
    { op: 'beginNodePreview' },
    { op: 'previewCommit' },
    { op: 'beginNodePreview' },
    { op: 'previewUpdate', id: '0:3', changes: { name: 'B', opacity: 0.5, rotation: 30 } },
    { op: 'previewUpdate', id: '0:3', changes: { name: 'C', x: { $num: 'NaN' } } },
    { op: 'previewCommit' },
    ...undoRedo,
    { op: 'beginNodePreview' },
    { op: 'previewUpdate', id: P, changes: { layoutMode: 'HORIZONTAL' } },
    { op: 'previewClosed' },
    { op: 'previewUpdate', id: '0:3', changes: { parentId: '0:3' } },
    ...END
  ]
)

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

function generated(
  seed: number,
  count: number,
  update: 'updateNode' | 'editorUpdateNode',
  previews = false
): Op[][] {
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
      if (previews && random() < 0.4) {
        ops.push(...previewOps(frames, all, random, pick, int))
        continue
      }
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

/** One random layout-mode action or node preview run over `frames` and `all` layers. */
function previewOps(
  frames: string[],
  all: string[],
  random: () => number,
  pick: <T>(list: readonly T[]) => T,
  int: (lo: number, hi: number) => number
): Op[] {
  const r = random()
  if (r < 0.3) return [{ op: 'setLayoutMode', id: pick(frames), mode: pick(['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID']) }]
  if (r < 0.45) {
    const ids = all.filter(() => random() < 0.4)
    return [{ op: 'setLayoutPositioning', ids, positioning: pick(['AUTO', 'ABSOLUTE']) }]
  }
  if (r < 0.6) {
    const patch: Op = {}
    if (random() < 0.6) patch.column = pick([0, 1, 2, 3, 1.5])
    if (random() < 0.6) patch.row = pick([0, 1, 2, 4])
    if (random() < 0.4) patch.columnSpan = pick([1, 2, 3])
    if (random() < 0.4) patch.rowSpan = pick([1, 2])
    return [{ op: 'setGridPlacement', ids: [pick(all), pick(all)], ...patch }]
  }
  if (r < 0.7) {
    return [
      {
        op: 'removeGridTrack',
        id: pick(frames),
        prop: pick(['gridTemplateColumns', 'gridTemplateRows']),
        index: int(0, 2)
      }
    ]
  }
  const ops: Op[] = [{ op: 'beginNodePreview', label: pick(['Update', 'Resize']) }]
  for (let k = int(1, 3); k > 0; k--) {
    const changes: Op = {}
    if (random() < 0.5) changes.width = int(1, 150)
    if (random() < 0.4) changes.height = int(1, 120)
    if (random() < 0.3) changes.x = int(-20, 200)
    if (random() < 0.2) changes.itemSpacing = pick([0, 4, 9])
    if (random() < 0.15) changes.layoutGrow = pick([0, 1])
    if (random() < 0.1) changes.visible = random() < 0.5
    ops.push({ op: 'previewUpdate', id: pick(all), changes })
  }
  ops.push({ op: random() < 0.75 ? 'previewCommit' : 'previewCancel' })
  return ops
}

// --- Lane W: the editor's updateNode on every layer (`layout/update.rs`, nodes.ts:86) and the
// edits `setReadOnly(true)` ends (create.ts:343). Appended last, so the line numbers that
// `rust/research/layout-diffs-e2.md` lists stay put. Frames here do not lay out their children.
const W_STROKE = { ...stroke('INSIDE', 4), cap: 'ROUND', join: 'BEVEL', dashPattern: [2, 2] }
const W_GET = (...ids: string[]): Op[] => ids.map((id) => ({ op: 'editorGetNode', id }))
const W_HAND: Op[][] = [
  // Inside an instance: the edit records an override, the layout runs for the instance.
  [
    { op: 'editorCreate' },
    node('COMPONENT', P, { x: 0, y: 0, width: 100, height: 60 }),
    rect('0:3', 20, 10, { x: 5, y: 5 }),
    { op: 'createInstance', componentId: '0:3', parent: P },
    { op: 'editorUpdateNode', id: '0:6', changes: { width: 40, opacity: 0.5 } },
    { op: 'editorUpdateNode', id: '0:6', changes: { opacity: 0.5 } },
    { op: 'editorUpdateNode', id: '0:5', changes: { x: 30 } },
    ...W_GET('0:5', '0:6'),
    ...END
  ],
  // Strokes rewrite their line fields; a shared style is left.
  [
    { op: 'editorCreate' },
    rect(P, 40, 40, { fillStyleId: 'S:fill', strokeStyleId: 'S:stroke' }),
    { op: 'editorUpdateNode', id: '0:3', changes: { strokes: [W_STROKE] } },
    ...W_GET('0:3'),
    { op: 'editorUpdateNode', id: '0:3', changes: { fills: [] } },
    { op: 'editorUpdateNode', id: '0:3', changes: { strokeWeight: 1, strokeAlign: 'OUTSIDE' } },
    ...W_GET('0:3'),
    ...END
  ],
  // Layer modes reconcile the variable layouts inside the layer.
  [
    { op: 'editorCreate' },
    { op: 'addCollection', collection: { id: 'c1', name: 'Theme', modes: [{ modeId: 'm1', name: 'A' }, { modeId: 'm2', name: 'B' }], defaultModeId: 'm1', variableIds: [] } },
    { op: 'addVariable', variable: { id: 'v1', name: 'size', type: 'FLOAT', collectionId: 'c1', valuesByMode: { m1: 10, m2: 30 }, description: '', hiddenFromPublishing: false } },
    node('FRAME', P, { x: 0, y: 0, width: 200, height: 100 }),
    rect('0:3', 10, 10),
    { op: 'bindVariable', nodeId: '0:4', field: 'width', variableId: 'v1' },
    { op: 'editorUpdateNode', id: '0:3', changes: { variableModes: { c1: 'm2' } } },
    ...W_GET('0:3', '0:4'),
    { op: 'editorUpdateNode', id: '0:3', changes: { variableModes: { c1: 'm1' }, name: 'Themed' } },
    ...W_GET('0:4'),
    ...END
  ],
  // Going read-only records a nudge run still waiting for its timer.
  [
    { op: 'editorCreate' },
    rect(P, 20, 10, { x: 5, y: 5 }),
    { op: 'select', ids: ['0:3'] },
    { op: 'nudgeSelected', dx: 3, dy: 0 },
    { op: 'nudgeSelected', dx: 0, dy: 2 },
    { op: 'editorState' },
    { op: 'setReadOnly', readOnly: true },
    { op: 'editorState' },
    { op: 'nudgeSelected', dx: 1, dy: 0 },
    { op: 'editorUpdateNode', id: '0:3', changes: { x: 0 } },
    { op: 'runLayoutForParents', ids: [P] },
    { op: 'wrapInAutoLayout' },
    { op: 'flushNudge' },
    { op: 'runLayoutForNode', id: '0:3' },
    { op: 'setReadOnly', readOnly: false },
    { op: 'undoAction' },
    ...W_GET('0:3'),
    ...END
  ],
  // Going read-only cancels an open preview.
  [
    { op: 'editorCreate' },
    rect(P, 20, 10, { x: 5, y: 5 }),
    { op: 'beginNodePreview', label: 'Resize' },
    { op: 'previewUpdate', id: '0:3', changes: { width: 50 } },
    ...W_GET('0:3'),
    { op: 'setReadOnly', readOnly: true, comments: true },
    { op: 'previewClosed' },
    ...W_GET('0:3'),
    { op: 'setReadOnly', readOnly: false },
    { op: 'previewCommit' },
    ...W_GET('0:3'),
    ...END
  ],
  // `wrapInAutoLayout`: a row of siblings, a column, one layer, nothing, non-siblings.
  [
    { op: 'editorCreate' },
    rect(P, 20, 10, { x: 50, y: 5 }),
    rect(P, 30, 15, { x: 10, y: 5 }),
    rect(P, 25, 12, { x: 90, y: 8 }),
    rect(P, 5, 5, { x: 300, y: 300 }),
    { op: 'select', ids: ['0:3', '0:4', '0:5'] },
    { op: 'wrapInAutoLayout' },
    { op: 'editorGetChildren', id: P },
    { op: 'editorGetChildren', id: '0:7' },
    ...W_GET('0:7', '0:3', '0:4', '0:5'),
    { op: 'undoAction' },
    { op: 'editorGetChildren', id: P },
    ...W_GET('0:3', '0:4', '0:5'),
    { op: 'redoAction' },
    { op: 'editorGetChildren', id: P },
    ...W_GET('0:7', '0:3'),
    { op: 'clearSelection' },
    { op: 'wrapInAutoLayout' },
    { op: 'select', ids: ['0:6'] },
    { op: 'wrapInAutoLayout' },
    ...W_GET('0:8'),
    { op: 'select', ids: ['0:6', '0:3'] },
    { op: 'wrapInAutoLayout' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    node('FRAME', P, { x: 0, y: 0, width: 300, height: 300 }),
    rect('0:3', 20, 10, { x: 10, y: 10 }),
    rect('0:3', 20, 30, { x: 12, y: 40 }),
    rect('0:3', 20, 10, { x: 8, y: 90 }),
    node('ELLIPSE', '0:3', { x: 40, y: 200, width: 10, height: 10, rotation: 30 }),
    { op: 'select', ids: ['0:7', '0:5', '0:4', '0:6'] },
    { op: 'wrapInAutoLayout' },
    { op: 'editorGetChildren', id: '0:3' },
    { op: 'editorGetChildren', id: '0:8' },
    ...W_GET('0:8', '0:4', '0:5', '0:6', '0:7'),
    { op: 'undoAction' },
    { op: 'editorGetChildren', id: '0:3' },
    ...W_GET('0:4', '0:7'),
    ...END
  ]
]

/**
 * Geometry a file saved (`layout/derived.ts`): layers with a `.fig` source or a `derivedLayout`,
 * made before the editor exists (as a file's layers load) or after it (edits the editor's graph
 * events mark), then laid out again after field edits, flow changes and moves.
 */
const FIG_PAYLOAD: Op = {
  rawSize: null,
  rawTransform: null,
  rawNodeFields: {},
  layout: null,
  symbolOverrides: [],
  componentPropAssignments: [],
  derivedSymbolData: [],
  derivedSymbolDataLayoutVersion: null,
  uniformScaleFactor: null
}
const source = (format: 'fig' | null, editedFields: string[] = []): Op => ({
  format,
  id: null,
  orderKey: null,
  editedFields,
  fig: FIG_PAYLOAD
})
const fig = (editedFields: string[] = []): Op => source('fig', editedFields)
const D_GET = (...ids: string[]): Op[] => ids.map((id) => ({ op: 'getNode', id }))
const ALL: Op = { op: 'computeAllLayouts' }
/** A saved row `0:3` holding a frame, a rect, a text and a rotated rect, each with saved geometry. */
const savedRow = (frame: Op = {}, kids: Op = {}): Op[] => [
  node('FRAME', P, {
    x: 0, y: 0, width: 300, height: 80, layoutMode: 'HORIZONTAL', itemSpacing: 10,
    paddingLeft: 5, paddingTop: 5, source: fig(), derivedLayout: { width: 300, height: 80 },
    ...frame
  }),
  node('FRAME', '0:3', {
    x: 7, y: 6, width: 40, height: 30, source: fig(),
    derivedLayout: { x: 7, y: 6, width: 40, height: 30 }, ...kids
  }),
  rect('0:3', 25, 20, { x: 61, y: 9, source: fig(), derivedLayout: { x: 61, y: 9, width: 25, height: 20 }, ...kids }),
  node('TEXT', '0:3', {
    text: 'Saved', x: 90, y: 5, width: 33, height: 14, source: fig(),
    derivedLayout: { x: 90, y: 5, width: 31, height: 14 }, ...kids
  }),
  rect('0:3', 12, 12, { x: 140, y: 20, rotation: 30, source: fig(), derivedLayout: { x: 141, y: 21 }, ...kids })
]
const SAVED_IDS = ['0:3', '0:4', '0:5', '0:6', '0:7']

const D_HAND: Op[][] = [
  // Loaded before the editor: layout keeps what was saved, twice.
  [...savedRow(), { op: 'editorCreate' }, ALL, ...D_GET(...SAVED_IDS), ALL, ...D_GET(...SAVED_IDS), ...END],
  // The same with derived geometry but no `.fig` source.
  [
    ...savedRow({ source: source(null) }, { source: source(null) }),
    { op: 'editorCreate' }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  // A `.fig` frame whose children have no saved geometry.
  [
    node('FRAME', P, { x: 0, y: 0, width: 200, height: 60, layoutMode: 'VERTICAL', source: fig() }),
    rect('0:3', 30, 10, { x: 3, y: 4 }),
    rect('0:3', 40, 10, { x: 5, y: 30 }),
    { op: 'editorCreate' }, ALL, ...D_GET('0:3', '0:4', '0:5'), ...END
  ],
  // Made after the editor exists: the creations change the flow, so layout lays it out.
  [{ op: 'editorCreate' }, ...savedRow(), ALL, ...D_GET(...SAVED_IDS), ...END],
  // A child's layout edited, or the frame's: the frame stops keeping saved geometry.
  [
    ...savedRow({}, {}), { op: 'editorCreate' }, ALL,
    { op: 'updateNode', id: '0:5', changes: { width: 50 } }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  [
    ...savedRow(), { op: 'editorCreate' }, ALL,
    { op: 'updateNode', id: '0:3', changes: { itemSpacing: 20 } }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  [
    ...savedRow({ source: fig(['itemSpacing']) }), { op: 'editorCreate' }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  [
    ...savedRow({}, { source: fig(['visible']) }), { op: 'editorCreate' }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  // A field that does not affect layout keeps it.
  [
    ...savedRow(), { op: 'editorCreate' }, ALL,
    { op: 'updateNode', id: '0:5', changes: { name: 'Renamed', opacity: 0.5 } }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  // Flow changes: a layer leaves the flow (absolute), is reordered, deleted, or added.
  [
    ...savedRow(), { op: 'editorCreate' }, ALL,
    { op: 'updateNode', id: '0:5', changes: { layoutPositioning: 'ABSOLUTE' } }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  [
    ...savedRow(), { op: 'editorCreate' }, ALL,
    { op: 'setChildOrder', parentId: '0:3', order: ['0:5', '0:4', '0:6', '0:7'], label: 'Reorder' },
    ...D_GET(...SAVED_IDS), ALL, ...D_GET(...SAVED_IDS), { op: 'undoAction' }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  [
    ...savedRow(), { op: 'editorCreate' }, ALL,
    { op: 'deleteNode', id: '0:6' }, ALL, ...D_GET('0:3', '0:4', '0:5', '0:7'), ...END
  ],
  [
    ...savedRow(), { op: 'editorCreate' }, ALL,
    rect('0:3', 10, 10), { op: 'runLayoutForNode', id: '0:3' }, ...D_GET(...SAVED_IDS, '0:8'), ...END
  ],
  // A flow changed before the editor existed: layout sees it against the flow it first saw.
  [
    ...savedRow(), { op: 'editorCreate' }, ALL,
    { op: 'updateNode', id: '0:7', changes: { visible: false } }, ALL, ...D_GET(...SAVED_IDS), ...END
  ],
  // Hugging frames: the saved size, the stretched cross size kept, padding left to the file.
  [
    node('FRAME', P, {
      x: 0, y: 0, width: 120, height: 90, layoutMode: 'VERTICAL', primaryAxisSizing: 'HUG',
      counterAxisSizing: 'HUG', paddingLeft: 30, paddingRight: 30, paddingTop: 40, paddingBottom: 40,
      source: fig(), derivedLayout: { width: 120, height: 90 }
    }),
    rect('0:3', 40, 10, { layoutAlignSelf: 'STRETCH', source: fig(), derivedLayout: { x: 30, y: 40, width: 60 } }),
    rect('0:3', 20, 10, { source: fig(), derivedLayout: { x: 30, y: 50, width: 20, height: 10 } }),
    { op: 'editorCreate' }, ALL, ...D_GET('0:3', '0:4', '0:5'), ...END
  ],
  [
    node('FRAME', P, {
      x: 0, y: 0, width: 50, height: 20, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG',
      counterAxisSizing: 'HUG', paddingLeft: 30, source: fig(), derivedLayout: { width: 50 }
    }),
    rect('0:3', 40, 10, { source: fig() }),
    { op: 'editorCreate' }, ALL, ...D_GET('0:3', '0:4'),
    { op: 'updateNode', id: '0:4', changes: { height: 30 } }, ALL, ...D_GET('0:3', '0:4'), ...END
  ],
  // A hugging auto layout child with saved geometry laid out on its own (detached), nested.
  [
    node('FRAME', P, { x: 0, y: 0, width: 300, height: 100, layoutMode: 'HORIZONTAL', source: fig() }),
    node('FRAME', '0:3', {
      x: 0, y: 0, width: 80, height: 40, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG',
      itemSpacing: 4, source: fig(), derivedLayout: { x: 2, y: 3, width: 70, height: 40 }
    }),
    rect('0:4', 30, 20, { source: fig(), derivedLayout: { x: 0, y: 0, width: 30, height: 20 } }),
    rect('0:4', 30, 20, { source: fig(), derivedLayout: { x: 34, y: 0, width: 30, height: 20 } }),
    rect('0:3', 10, 10, { source: fig(), derivedLayout: { x: 90, y: 0 } }),
    { op: 'editorCreate' }, ALL, ...D_GET('0:3', '0:4', '0:5', '0:6', '0:7'),
    { op: 'updateNode', id: '0:5', changes: { width: 50 } }, ALL, ...D_GET('0:3', '0:4', '0:5', '0:6', '0:7'), ...END
  ],
  // A grid holding saved layers, and a fig instance whose insides layout leaves alone.
  [
    node('FRAME', P, {
      x: 0, y: 0, width: 200, height: 100, layoutMode: 'GRID', source: fig(),
      gridTemplateColumns: [{ sizing: 'FR', value: 1 }, { sizing: 'FR', value: 1 }],
      gridTemplateRows: [{ sizing: 'FR', value: 1 }], derivedLayout: { width: 200, height: 100 }
    }),
    rect('0:3', 30, 20, { source: fig(), derivedLayout: { x: 1, y: 2, width: 30, height: 20 } }),
    rect('0:3', 30, 20, { source: fig(), derivedLayout: { x: 101, y: 2, width: 30, height: 20 } }),
    { op: 'editorCreate' }, ALL, ...D_GET('0:3', '0:4', '0:5'), ...END
  ],
  // Inner flows first: a nested saved frame changed marks the frame around it.
  [
    node('FRAME', P, { x: 0, y: 0, width: 300, height: 100, layoutMode: 'VERTICAL', source: fig() }),
    node('FRAME', '0:3', { x: 0, y: 0, width: 100, height: 40, layoutMode: 'HORIZONTAL', source: fig() }),
    rect('0:4', 30, 20, { x: 4, y: 4, source: fig() }),
    rect('0:4', 30, 20, { x: 50, y: 4, source: fig() }),
    rect('0:3', 30, 20, { x: 9, y: 60, source: fig() }),
    { op: 'editorCreate' }, ALL, ...D_GET('0:3', '0:4', '0:5', '0:6', '0:7'),
    { op: 'updateNode', id: '0:6', changes: { layoutPositioning: 'ABSOLUTE' } }, ALL,
    ...D_GET('0:3', '0:4', '0:5', '0:6', '0:7'), ...END
  ]
]

/** The layers panel's drop (`reorderChildWithUndo`), appended after the earlier groups. */
const R_GET = (...ids: string[]): Op[] => [...ids.map((id) => ({ op: 'getNode', id })), { op: 'getChildren', id: P }]
const reorder = (id: string, parentId: string, index: unknown): Op => ({ op: 'reorderChildWithUndo', id, parentId, index })
const R_HAND: Op[][] = [
  // no editor, argument errors, missing layers
  [
    reorder('0:3', P, 0),
    { op: 'editorCreate' },
    rect(P, 10, 10),
    { op: 'reorderChildWithUndo' },
    { op: 'reorderChildWithUndo', id: '0:3' },
    { op: 'reorderChildWithUndo', id: '0:3', parentId: P },
    { op: 'reorderChildWithUndo', id: 3, parentId: P, index: 0 },
    reorder('0:3', P, 'x'),
    reorder('missing', P, 0),
    reorder('0:3', 'missing', 0),
    ...R_GET('0:3'), ...END
  ],
  // siblings on the page: front to back, back to front, past the end, fractional and negative
  [
    { op: 'editorCreate' },
    rect(P, 10, 10, { x: 0 }), rect(P, 20, 10, { x: 30 }), rect(P, 30, 10, { x: 60 }),
    reorder('0:5', P, 0), ...R_GET('0:5'),
    reorder('0:5', P, 2), ...R_GET('0:5'),
    reorder('0:3', P, 9), ...R_GET('0:3'),
    reorder('0:4', P, 0.5), ...R_GET('0:4'),
    reorder('0:4', P, -1), ...R_GET('0:4'),
    { op: 'undoAction' }, ...R_GET('0:4'),
    { op: 'undoAction' }, { op: 'undoAction' }, ...R_GET('0:3', '0:4', '0:5'),
    { op: 'redoAction' }, ...R_GET('0:3', '0:4', '0:5'), ...END
  ],
  // into a frame and out again: the layer keeps where it is drawn
  [
    { op: 'editorCreate' },
    node('FRAME', P, { x: 100, y: 50, width: 200, height: 100, rotation: 30 }),
    rect('0:3', 20, 20, { x: 5, y: 5 }),
    rect(P, 30, 30, { x: 150, y: 80, rotation: 10, flipX: true }),
    reorder('0:5', '0:3', 0), ...R_GET('0:3', '0:4', '0:5'),
    reorder('0:4', P, 1), ...R_GET('0:3', '0:4', '0:5'),
    { op: 'undoAction' }, ...R_GET('0:3', '0:4', '0:5'),
    { op: 'undoAction' }, ...R_GET('0:3', '0:4', '0:5'),
    { op: 'redoAction' }, { op: 'redoAction' }, ...R_GET('0:3', '0:4', '0:5'), ...END
  ],
  // into an auto layout at an index, between flows, and back out
  [
    { op: 'editorCreate' },
    auto(P, 'HORIZONTAL', { itemSpacing: 10, primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
    ...three(),
    auto(P, 'VERTICAL', { x: 300, itemSpacing: 4, primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
    rect('0:7', 15, 15),
    rect(P, 25, 25, { x: 400, y: 300 }),
    run(), run('0:7'),
    reorder('0:9', '0:3', 1), ...R_GET('0:3', '0:4', '0:9'),
    reorder('0:4', '0:7', 0), ...R_GET('0:3', '0:4', '0:7', '0:8'),
    reorder('0:5', '0:3', 2), ...R_GET('0:3', '0:5'),
    reorder('0:9', P, 0), ...R_GET('0:3', '0:9'),
    { op: 'undoAction' }, { op: 'undoAction' }, ...R_GET('0:3', '0:4', '0:5', '0:7', '0:9'),
    { op: 'undoAction' }, { op: 'undoAction' }, ...R_GET('0:3', '0:4', '0:5', '0:7', '0:9'),
    { op: 'redoAction' }, ...R_GET('0:3', '0:4', '0:7'), ...END
  ],
  // out of a group and into another: both groups fit their layers, in one step
  [
    { op: 'editorCreate' },
    rect(P, 10, 10, { x: 0, y: 0 }), rect(P, 10, 10, { x: 50, y: 40 }),
    { op: 'select', ids: ['0:3', '0:4'] }, { op: 'groupSelected' },
    rect(P, 10, 10, { x: 200, y: 0 }), rect(P, 10, 10, { x: 260, y: 90 }),
    { op: 'select', ids: ['0:6', '0:7'] }, { op: 'groupSelected' },
    ...R_GET('0:5', '0:8'),
    reorder('0:4', P, 0), ...R_GET('0:3', '0:4', '0:5'),
    reorder('0:3', '0:8', 1), ...R_GET('0:3', '0:5', '0:8'),
    { op: 'undoAction' }, ...R_GET('0:3', '0:5', '0:8'),
    { op: 'undoAction' }, ...R_GET('0:3', '0:4', '0:5'),
    { op: 'redoAction' }, ...R_GET('0:4', '0:5'), ...END
  ],
  // a frame into its own child and a component into its instance are refused or throw
  [
    { op: 'editorCreate' },
    node('FRAME', P, { x: 0, y: 0, width: 100, height: 100 }),
    node('FRAME', '0:3', { x: 10, y: 10, width: 50, height: 50 }),
    node('COMPONENT', P, { x: 200, y: 0, width: 60, height: 60 }),
    { op: 'createInstance', componentId: '0:5', parent: P },
    reorder('0:3', '0:4', 0), ...R_GET('0:3', '0:4'),
    reorder('0:5', '0:6', 0), ...R_GET('0:5', '0:6'),
    reorder('0:5', '0:5', 0), ...R_GET('0:5'), ...END
  ]
]

/** The Design panel's numbers (`geometry/figma.ts`), appended after the reorder group. */
const PANEL_READS = (...ids: string[]): Op[] =>
  ids.flatMap((id) => [{ op: 'panelPosition', id }, { op: 'panelRotation', id }])
const PANEL_CHANGES = (id: string, x: number, y: number, degrees: number): Op[] => [
  { op: 'panelPositionChange', id, axis: 'x', value: x },
  { op: 'panelPositionChange', id, axis: 'y', value: y },
  { op: 'panelRotationChange', id, degrees }
]
const G_HAND: Op[][] = [
  // numbers as the panel shows them, argument errors, a missing layer
  [
    ...[0, -0, -0.001, 0.005, 0.015, 1.005, 33.333, -33.335, 0.126, 1e21, -1e-7, 123456.789].map(
      (value) => ({ op: 'panelNumber', value })
    ),
    { op: 'panelNumber' },
    { op: 'panelNumber', value: 'x' },
    { op: 'panelPosition' },
    { op: 'panelPosition', id: 'missing' },
    { op: 'panelRotation', id: 'missing' },
    { op: 'panelPositionChange', id: 'missing', axis: 'x', value: 1 },
    { op: 'panelPositionChange', id: P, axis: 'z', value: 1 },
    { op: 'panelRotationChange', id: 'missing', degrees: 1 },
    { op: 'panelRotationChange', id: P }
  ],
  // turned, flipped and nested layers, groups, frames
  [
    node('FRAME', P, { x: 100, y: 50, width: 200, height: 120, rotation: 30 }),
    rect('0:3', 40, 20, { x: 10, y: 10, rotation: -45 }),
    node('GROUP', '0:3', {}),
    rect('0:5', 30, 30, { x: 50, y: 60, rotation: 180, flipX: true }),
    rect(P, 50, 40, { x: -20, y: 300, rotation: 90, flipY: true }),
    node('FRAME', P, { x: 400, y: 0, width: 100, height: 100, flipX: true, rotation: 10 }),
    rect('0:8', 20, 10, { x: 5, y: 5, rotation: 170 }),
    rect(P, 33.3333, 10.126, { x: 0.004, y: -0.006 }),
    ...PANEL_READS('0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10'),
    ...PANEL_CHANGES('0:3', 0, 0, 0),
    ...PANEL_CHANGES('0:4', 12.5, -3, 90),
    ...PANEL_CHANGES('0:6', 100, 100, -180),
    ...PANEL_CHANGES('0:7', 1, 2, 179.999),
    ...PANEL_CHANGES('0:9', -7, 400, 45),
    ...PANEL_CHANGES('0:10', 0, 0, 720)
  ]
]

/** What a Design panel number field makes of typed text, appended after the panel numbers. */
const expr = (expression: string, current: unknown, extra: Op = {}): Op => ({
  op: 'evaluateNumberExpression', expression, current, ...extra
})
const N_HAND: Op[][] = [
  [
    ...['24', ' 16 ', '1.5', '.5', '5.', '1e3', '1E-2', '2e', '1.2.3', '', '   ', 'abc', '10px', '(1+2)*3',
      '((4)', '2*(3+4)/7', '-3', '--3', '+-+4', '1/0', '0/0', '10 / 4', '1e400', '\u00a012\u00a0',
      '\ufeff7', '3 4', '٣', '1_000', '0x10', 'Infinity', 'NaN', '7)'].map((e) => expr(JSON.parse(`"${e}"`), 10)),
    ...['+5', '-5', '*2', '/4', '/0', '+', '* (2+1)', '-(-1)'].map((e) => expr(e, 10)),
    expr('+5', 10, { mixed: true }), expr('5', 10, { mixed: true }), expr('+5', { $num: 'NaN' }),
    expr('*3', { $num: '-0' }), expr('-1', 0.1), expr('*1', 1e21), expr('+1', -2.5e-7),
    ...['50%', '12.5%', '%', '(10+10)%', '1e400%', '-5%', '+5%'].map((e) => expr(e, 10, { max: 200 })),
    expr('50%', 10), expr('50%', 10, { max: { $num: 'Infinity' } }), expr('50%', 10, { max: 1e308 }),
    { op: 'evaluateNumberExpression' }, { op: 'evaluateNumberExpression', expression: '1' },
    { op: 'evaluateNumberExpression', expression: 1, current: 0 },
    { op: 'evaluateNumberExpression', expression: '1', current: 0, mixed: 'yes' },
    ...[0, -0, 1, 0.1 + 0.2, 1 / 3, 123456789.123456789, 99999999999999.95, 1e-7, -2.0000000000000004,
      1e21, 5e-324, 1.7976931348623157e308, { $num: 'NaN' }, { $num: 'Infinity' }, 0.000123456789012345678,
      9.999999999999995, 12.345678901234567].map((value) => ({ op: 'normalizeNumberValue', value })),
    ...[[5, 0, 10], [-1, 0, 10], [11, 0, 10], [5], [5, 10, 0], [{ $num: 'NaN' }, 0, 1], [5, { $num: 'NaN' }],
      [-0, 0], [0, -0]].map(([value, min, max]) => ({ op: 'clampNumberValue', value, min, max })),
    { op: 'clampNumberValue' }, { op: 'normalizeNumberValue', value: 'x' }
  ]
]

const lines = [
  ...HAND,
  ...generated(SEED, GENERATED, 'updateNode'),
  ...generated(SEED + 1, EDITOR_GENERATED, 'editorUpdateNode'),
  ...PREVIEW_HAND,
  ...generated(SEED + 2, PREVIEW_GENERATED, 'editorUpdateNode', true),
  ...W_HAND,
  ...D_HAND,
  ...R_HAND,
  ...G_HAND,
  ...N_HAND
].map((ops) =>
  JSON.stringify({ fn: 'runEditorE2Script', args: [JSON.stringify(ops)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
