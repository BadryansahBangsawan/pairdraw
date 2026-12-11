/**
 * Writes the recording inputs of `dom-css-project-rs` (`rust/parity/dom-css/project.ts`) as JSON
 * lines on stdout: S1 op scripts that build a graph and ask for its projection, hand cases per
 * branch and per decline.
 *
 *     bun rust/parity/dom-css/project/build-inputs.ts > rust/parity/dom-css/project/inputs.jsonl
 */
const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runProjectScript', args: [JSON.stringify(ops)] }))

const PAGE = '0:2'
const frame = (id: number, overrides: Record<string, unknown> = {}, parent = PAGE, type = 'FRAME') => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const project = (nodeIds: string[], options: Record<string, unknown> = {}) => ({
  op: 'sceneNodesToDesignDocument',
  nodeIds,
  tokens: false,
  ...options
})

const RED = { r: 1, g: 0, b: 0, a: 1 }
const INK = { r: 0.07, g: 0.09, b: 0.15, a: 1 }

// ---- boxes and paint ------------------------------------------------------------------------
script([frame(3, { name: 'Card', width: 300, height: 120 }), project(['0:3'])])
script([
  frame(3, {
    name: 'Box',
    width: 16,
    height: 37,
    fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }],
    strokes: [{ type: 'SOLID', visible: true, opacity: 1, color: INK, weight: 2, align: 'INSIDE' }]
  }),
  project(['0:3'])
])
script([
  frame(3, {
    width: 40,
    height: 40,
    cornerRadius: 8,
    independentCorners: true,
    topLeftRadius: 8,
    topRightRadius: 4,
    bottomRightRadius: 2,
    bottomLeftRadius: 2
  }),
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'ELLIPSE', parent: PAGE, overrides: { width: 20, height: 20 } },
  project(['0:3'])
])
script([
  frame(3, {
    width: 100,
    height: 50,
    fills: [
      {
        type: 'GRADIENT_LINEAR',
        visible: true,
        opacity: 1,
        gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 },
        gradientStops: [
          { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
          { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
        ]
      }
    ]
  }),
  project(['0:3'])
])
script([
  frame(3, {
    width: 100,
    height: 50,
    fills: [
      {
        type: 'GRADIENT_RADIAL',
        visible: true,
        opacity: 1,
        gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 },
        gradientStops: [
          { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
          { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
        ]
      }
    ]
  }),
  project(['0:3'])
])
script([
  frame(3, {
    width: 50,
    height: 50,
    effects: [
      { type: 'DROP_SHADOW', visible: true, color: INK, offset: { x: 0, y: 4 }, radius: 8, spread: 2 },
      { type: 'INNER_SHADOW', visible: true, color: RED, offset: { x: 1, y: 1 }, radius: 2, spread: 0 },
      { type: 'LAYER_BLUR', visible: true, color: INK, offset: { x: 0, y: 0 }, radius: 4, spread: 0 }
    ],
    opacity: 0.5,
    blendMode: 'MULTIPLY'
  }),
  project(['0:3'])
])
// ---- layout ---------------------------------------------------------------------------------
script([
  frame(3, {
    width: 400,
    height: 100,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 16,
    counterAxisSpacing: 8,
    paddingTop: 12,
    paddingRight: 10,
    paddingBottom: 12,
    paddingLeft: 10,
    primaryAxisAlign: 'CENTER',
    counterAxisAlign: 'MAX',
    layoutWrap: 'WRAP',
    primaryAxisSizing: 'FIXED',
    counterAxisSizing: 'HUG',
    clipsContent: true
  }),
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { width: 20, height: 20 } },
  project(['0:3'])
])
script([
  frame(3, { width: 200, height: 100, layoutMode: 'VERTICAL', itemSpacing: 4, maxWidth: 300, minHeight: 40 }),
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { width: 50, height: 20, layoutGrow: 1 } },
  project(['0:3'])
])
script([
  frame(3, {
    width: 200,
    height: 100,
    layoutMode: 'GRID',
    gridTemplateColumns: [
      { sizing: 'FR', value: 1 },
      { sizing: 'FR', value: 1 }
    ],
    gridTemplateRows: [{ sizing: 'FIXED', value: 40 }],
    gridColumnGap: 8,
    gridRowGap: 4
  }),
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:3',
    overrides: { width: 20, height: 20, gridPosition: { column: 1, columnSpan: 2, row: 0, rowSpan: 0 } }
  },
  project(['0:3'])
])
script([
  frame(3, {
    width: 100,
    height: 60,
    rotation: 15,
    layoutDirection: 'RTL',
    layoutMode: 'HORIZONTAL',
    primaryAxisAlign: 'SPACE_BETWEEN',
    counterAxisAlign: 'BASELINE'
  }),
  project(['0:3'])
])
// absolute placement with constraints
script([
  frame(3, { width: 200, height: 100, layoutMode: 'NONE' }),
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:3',
    overrides: { x: 10, y: 20, width: 30, height: 40, layoutPositioning: 'ABSOLUTE', horizontalConstraint: 'MIN', verticalConstraint: 'CENTER' }
  },
  project(['0:3'])
])
// ---- text -----------------------------------------------------------------------------------
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { x: 0, y: 0, width: 120, height: 20, text: 'VAR', fontSize: 12, fontWeight: 400, fontFamily: 'Inter', lineHeight: { unit: 'PIXELS', value: 20 } } },
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { width: 120, height: 20, text: 'Hi', fontSize: 16, textAutoResize: 'WIDTH_AND_HEIGHT', letterSpacing: { unit: 'PERCENT', value: 10 }, textAlignHorizontal: 'CENTER', maxLines: 1 } },
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { width: 120, height: 20, text: '', fontSize: 16 } },
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { width: 120, height: 20, text: 'X', fontSize: 16, textDecoration: 'UNDERLINE', textDecorationStyle: 'WAVY', textDecorationThickness: 2, textUnderlineOffset: 3, textDecorationSkipInk: false } },
  project(['0:3'])
])
// ---- modes and errors -----------------------------------------------------------------------
script([frame(3, { width: 10, height: 10 }), project(['0:3'], { includeSourceIds: false })])
script([frame(3, { name: 'Box', width: 10, height: 10 }), project(['0:3'], { includeLayerNames: true })])
script([frame(3, { width: 12.345678, height: 5, cornerRadius: 1.234567, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }] }), project(['0:3'])])
script([frame(3, { width: 10, height: 10 }), { op: 'sceneNodesToDesignDocument', nodeIds: ['0:3'] }])
script([frame(3, { width: 10, height: 10 }), project(['0:3'], { tokens: true })])
script([project(['0:3'])])
script([frame(3, { width: 10, height: 10 }), { op: 'sceneNodesToDesignDocument', nodeIds: 4, tokens: false }])
// ---- masks ----------------------------------------------------------------------------------
script([
  frame(3, { width: 100, height: 100, layoutMode: 'NONE' }),
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { x: 10, y: 10, width: 20, height: 20, isMask: true, maskType: 'VECTOR' } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { x: 0, y: 0, width: 50, height: 50 } },
  project(['0:3'])
])
script([
  frame(3, { width: 100, height: 100, layoutMode: 'NONE' }),
  { op: 'createNode', type: 'ELLIPSE', parent: '0:3', overrides: { x: 10, y: 10, width: 20, height: 20, isMask: true, maskType: 'VECTOR' } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { x: 0, y: 0, width: 50, height: 50 } },
  project(['0:3'])
])

for (const row of rows) console.log(row)
