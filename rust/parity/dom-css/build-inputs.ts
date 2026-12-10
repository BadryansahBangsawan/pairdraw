/**
 * Writes the recording inputs of `dom-css-graph-rs` (`rust/parity/dom-css/graph.ts`) as JSON lines
 * on stdout: hand-written cases per op and error path, then scripts from a fixed-seed generator.
 *
 *     bun rust/parity/dom-css/build-inputs.ts > rust/dom-css-graph-rs/inputs.jsonl
 */
const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runDomCssScript', args: [JSON.stringify(ops)] }))

/** The first page every fresh graph holds. */
const PAGE = '0:2'

const RED = { r: 1, g: 0, b: 0, a: 1 }
const stroke = (weight: number, visible = true, color = RED, opacity = 1) => ({
  type: 'SOLID',
  color,
  opacity,
  visible,
  weight,
  align: 'INSIDE'
})
const frame = (parent: string, overrides: Record<string, unknown> = {}, type = 'FRAME') => ({
  op: 'createNode',
  type,
  parent,
  overrides
})

// ---- fixed-seed generator (mulberry32) ----
let seed = 0x9e3779b9
function random(): number {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
const chance = (p: number) => random() < p
const NUMBERS = [0, 1, 2, 3, 7.5, 10, 12.345678, 33.3333, 50, 100, 120, 200, 333.333, 400, 1000, -5, -12.5]
const CONSTRAINTS = ['MIN', 'MAX', 'CENTER', 'STRETCH', 'SCALE']
const TRACK_SIZING = ['FR', 'FIXED', 'AUTO']

function tracks(): unknown[] {
  const count = pick([0, 1, 2, 3])
  if (chance(0.3)) return Array.from({ length: count }, () => ({ sizing: 'FR', value: 1 }))
  return Array.from({ length: count }, () => ({
    sizing: pick(TRACK_SIZING),
    value: pick([0, 1, 2, 1.5, 120, 33.3])
  }))
}

function strokes(): unknown[] {
  const kind = pick(['none', 'one', 'hidden', 'two', 'transparent'])
  if (kind === 'none') return []
  if (kind === 'one') return [stroke(pick([0, 1, 2.5, 4]))]
  if (kind === 'hidden') return [stroke(3, false)]
  if (kind === 'transparent') return [stroke(2, true, { r: 0, g: 0.5, b: 1, a: 1 }, 0.4)]
  return [stroke(1, false), stroke(5, true, { r: 0, g: 1, b: 0, a: 1 })]
}

function layer(parent: string, type = 'FRAME'): ReturnType<typeof frame> {
  const o: Record<string, unknown> = {
    x: pick(NUMBERS),
    y: pick(NUMBERS),
    width: pick(NUMBERS),
    height: pick(NUMBERS),
    horizontalConstraint: pick(CONSTRAINTS),
    verticalConstraint: pick(CONSTRAINTS)
  }
  if (chance(0.5)) o.strokes = strokes()
  if (chance(0.3)) {
    o.independentStrokeWeights = true
    o.borderTopWeight = pick([0, 1, 3])
    o.borderRightWeight = pick([0, 2, 5])
    o.borderBottomWeight = pick([0, 1.5, 4])
    o.borderLeftWeight = pick([0, 2.5, 6])
  }
  if (type === 'FRAME') {
    o.layoutMode = pick(['NONE', 'NONE', 'HORIZONTAL', 'VERTICAL', 'GRID'])
    if (chance(0.5)) {
      o.gridTemplateColumns = tracks()
      o.gridTemplateRows = tracks()
      o.gridColumnGap = pick([0, 4, 8.5, -2])
      o.gridRowGap = pick([0, 4, 12.25])
    }
  }
  if (chance(0.3)) o.layoutPositioning = 'ABSOLUTE'
  if (chance(0.4)) {
    o.gridPosition = {
      column: pick([0, 1, 2, 3]),
      columnSpan: pick([1, 1, 2, 3]),
      row: pick([0, 1, 2]),
      rowSpan: pick([1, 2, 4])
    }
  }
  if (chance(0.3)) o.name = pick(['', type, 'Card', 'FRAME', 'Header Row', 'ünï'])
  return frame(parent, o, type)
}

// ---- hand-written cases ----
script([
  frame(PAGE, { width: 100, height: 50, strokes: [stroke(3)] }),
  { op: 'borderWidths', id: '0:3' },
  { op: 'borderWidths', id: PAGE },
  { op: 'borderWidths', id: 'missing' },
  { op: 'borderWidths' },
  { op: 'borderWidths', id: 5 }
])
script([
  frame(PAGE, {
    independentStrokeWeights: true,
    borderTopWeight: 1,
    borderRightWeight: 2,
    borderBottomWeight: 3,
    borderLeftWeight: 4,
    strokes: [stroke(9)]
  }),
  { op: 'borderWidths', id: '0:3' },
  { op: 'updateNode', id: '0:3', changes: { strokes: [stroke(9, false)] } },
  { op: 'borderWidths', id: '0:3' }
])
script([
  { op: 'textCaseToCSS', value: 'UPPER' },
  { op: 'textCaseToCSS', value: 'LOWER' },
  { op: 'textCaseToCSS', value: 'TITLE' },
  { op: 'textCaseToCSS', value: 'ORIGINAL' },
  { op: 'textCaseToCSS', value: 'SMALL_CAPS' },
  { op: 'textCaseToCSS' },
  { op: 'textCaseToCSS', value: null },
  { op: 'textCaseToCSS', value: 3 }
])
script([
  frame(PAGE, { name: 'Card' }),
  frame(PAGE, { name: 'FRAME' }),
  frame(PAGE, { name: '' }),
  frame(PAGE, { name: 'RECTANGLE' }, 'RECTANGLE'),
  frame(PAGE, { name: 'RECTANGLE' }, 'ELLIPSE'),
  { op: 'ownLayerName', id: '0:3' },
  { op: 'ownLayerName', id: '0:4' },
  { op: 'ownLayerName', id: '0:5' },
  { op: 'ownLayerName', id: '0:6' },
  { op: 'ownLayerName', id: '0:7' },
  { op: 'ownLayerName', id: PAGE },
  { op: 'ownLayerName', id: 'nope' }
])
script([
  frame(PAGE, {
    gridTemplateColumns: [
      { sizing: 'FR', value: 1 },
      { sizing: 'FR', value: 1 }
    ],
    gridTemplateRows: [
      { sizing: 'FIXED', value: 40 },
      { sizing: 'AUTO', value: 0 },
      { sizing: 'FR', value: 2 }
    ],
    gridColumnGap: 8,
    gridRowGap: 12.5
  }),
  { op: 'addGridContainer', id: '0:3' },
  { op: 'addGridContainer', id: '0:3', css: 'field', style: { display: 'flex', color: 'red' } },
  { op: 'addGridContainer', id: '0:3', css: 'var', style: { 'row-gap': 'x' } },
  { op: 'addGridContainer', id: '0:3', css: 'nope' },
  { op: 'addGridContainer', id: '0:3', css: 4 },
  { op: 'addGridContainer', id: '0:3', style: { a: 1 } },
  { op: 'addGridContainer', id: '0:3', style: [] },
  { op: 'addGridContainer', id: '0:3', style: { '2': 'two', b: 'b', '1': 'one' } },
  { op: 'addGridContainer', id: PAGE },
  { op: 'addGridContainer', id: 'gone', css: 'nope', style: { a: 1 } },
  { op: 'addGridContainer', id: 'gone', css: 'nope' },
  { op: 'addGridContainer', id: '0:3', css: 'nope', style: [] }
])
script([
  frame(PAGE, { gridPosition: { column: 2, columnSpan: 3, row: 1, rowSpan: 2 } }),
  frame(PAGE, { gridPosition: { column: 0, columnSpan: 1, row: 0, rowSpan: 1 } }),
  frame(PAGE, { gridPosition: null }),
  { op: 'addGridPlacement', id: '0:3' },
  { op: 'addGridPlacement', id: '0:3', style: { 'grid-column': 'x', z: 'z' } },
  { op: 'addGridPlacement', id: '0:4' },
  { op: 'addGridPlacement', id: '0:5' },
  { op: 'addGridPlacement', id: 'none' }
])
script([
  frame(PAGE, { width: 200, height: 100, layoutMode: 'NONE', strokes: [stroke(5)] }),
  frame('0:3', { x: 20, y: 10, width: 50, height: 30, horizontalConstraint: 'STRETCH' }),
  frame('0:3', { x: 20, y: 10, width: 50, height: 30, verticalConstraint: 'SCALE' }),
  frame('0:3', { x: 20, y: 10, width: 50, height: 30, horizontalConstraint: 'MAX', verticalConstraint: 'CENTER' }),
  { op: 'constraintSizes', id: '0:4', parent: '0:3', axis: 'width' },
  { op: 'constraintSizes', id: '0:4', parent: '0:3', axis: 'height' },
  { op: 'constraintSizes', id: '0:5', parent: '0:3', axis: 'height' },
  { op: 'constraintSizes', id: '0:4', axis: 'width' },
  { op: 'constraintSizes', id: '0:4', parent: null, axis: 'width' },
  { op: 'constraintSizes', id: '0:4', parent: '0:3', axis: 'depth' },
  { op: 'constraintSizes', id: '0:4', parent: 'gone', axis: 'width' },
  { op: 'placement', id: '0:4', parent: '0:3' },
  { op: 'placement', id: '0:4', parent: PAGE },
  { op: 'placement', id: '0:4' },
  { op: 'placement', id: '0:3' },
  { op: 'addPositioning', id: '0:4', parent: '0:3' },
  { op: 'addPositioning', id: '0:5', parent: '0:3', style: { position: 'static', top: '9px' } },
  { op: 'addPositioning', id: '0:6', parent: '0:3' },
  { op: 'addPositioning', id: '0:3' },
  { op: 'addPositioning', id: '0:3', parent: PAGE }
])

// ---- behaviours, layer kinds, owner variants, token collections ----
const store = (key: string, value: unknown) => ({
  pluginId: 'pairdraw',
  key,
  value: typeof value === 'string' ? value : JSON.stringify(value)
})
const variantProperty = (id: string, name: string, options: string[], defaultValue = options[0]) => ({
  id,
  name,
  type: 'VARIANT',
  defaultValue,
  variantOptions: options
})
const SET_PROPERTIES = [
  variantProperty('checked', 'Checked', ['On', 'Off'], 'Off'),
  variantProperty('state', 'State', ['Rest', 'Hover', 'Disabled'], 'Rest'),
  variantProperty('filled', 'Filled', ['Yes', 'No'], 'No'),
  variantProperty('size', 'Size', ['S', 'M', 'L']),
  { id: 'label#1:0', name: 'Label', type: 'TEXT', defaultValue: 'Go' },
  { id: 'flag#1:1', name: 'Flag', type: 'BOOLEAN', defaultValue: 'false' }
]
const behaviour = (kind: string, extra: Record<string, unknown> = {}) => ({
  kind,
  booleans: {},
  numbers: {},
  parts: {},
  ...extra
})
const BEHAVIOUR_CASES: unknown[] = [
  behaviour('toggle', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' } } }),
  behaviour('checkbox', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' } } }),
  behaviour('switch', {
    booleans: {
      value: { propertyId: 'checked', on: 'On', off: 'Off' },
      disabled: { propertyId: 'state', on: 'Disabled', off: 'Rest' },
      open: { propertyId: 'checked', on: 'Off', off: 'On' }
    }
  }),
  behaviour('textField', {
    booleans: { filled: { propertyId: 'filled', on: 'Yes', off: 'No' } },
    states: { propertyId: 'state', rest: 'Rest', disabled: 'Disabled', hover: 'Hover' }
  }),
  behaviour('textField', {
    booleans: { filled: { propertyId: 'filled', on: 'Yes' }, value: { propertyId: 'filled', on: 'Yes', off: 'No' } },
    states: { propertyId: 'state' }
  }),
  behaviour('button', { states: { propertyId: 'state', disabled: 'Disabled' } }),
  behaviour('button', { states: { propertyId: 'missing', rest: 'x' } }),
  behaviour('toggle', {
    booleans: {
      value: { propertyId: 'size', on: 'S', off: 'M' },
      a: { propertyId: 'checked', on: 'On' },
      b: { propertyId: 'checked', off: 'Off' },
      c: { propertyId: 'label#1:0', on: 'On', off: 'Off' },
      d: { propertyId: 'nope', on: 'On', off: 'Off' },
      e: { propertyId: 'checked', on: 'On', off: 'On' },
      f: { propertyId: 'checked', on: 'On', off: 'Missing' }
    }
  }),
  behaviour('toggle', {
    booleans: {
      first: { propertyId: 'checked', on: 'On', off: 'Off' },
      second: { propertyId: 'checked', on: 'Off', off: 'On' }
    }
  }),
  behaviour('progress', { numbers: { value: { min: 0, max: 100, step: 1, default: 0 } }, parts: { track: 'a' } }),
  behaviour('checkbox', {
    booleans: { 'ünï': { propertyId: 'checked', on: 'On', off: 'Off' }, value: { propertyId: 'checked', on: 'On', off: 'Off' } }
  })
]
const FIXTURE_UNREADABLE = ['not json', '[]', '{"kind":"nope","booleans":{},"numbers":{},"parts":{}}', '']
for (const [at, value] of [...BEHAVIOUR_CASES, ...FIXTURE_UNREADABLE].entries()) {
  script([
    frame(PAGE, { name: 'Control', componentPropertyDefinitions: SET_PROPERTIES }, 'COMPONENT_SET'),
    frame('0:3', { name: 'Checked=On', componentPropertyValues: { Checked: 'On' } }, 'COMPONENT'),
    frame('0:3', {
      name: 'Checked=Off',
      componentPropertyDefinitions: [variantProperty('extra', 'Extra', ['A', 'B'])]
    }, 'COMPONENT'),
    { op: 'updateNode', id: '0:3', changes: { pluginData: [store('behaviour', value)] } },
    { op: 'behaviourArgs', id: '0:3' },
    { op: 'behaviourArgs', id: '0:4' },
    { op: 'updateNode', id: '0:4', changes: { pluginData: [store('behaviour', value)] } },
    { op: 'behaviourArgs', id: '0:4' },
    ...(at % 3 === 0 ? [{ op: 'updateNode', id: '0:3', changes: { pluginData: [] } }, { op: 'behaviourArgs', id: '0:3' }] : []),
    { op: 'ownerVariants', id: '0:3' },
    { op: 'ownerVariants', id: '0:4' },
    { op: 'ownerVariants', id: '0:5' },
    { op: 'ownerVariants', id: PAGE }
  ])
}
script([
  { op: 'behaviourArgs' },
  { op: 'behaviourArgs', id: 'gone' },
  { op: 'ownerVariants', id: 'gone' },
  { op: 'behaviourArgs', id: PAGE },
  frame(PAGE, { name: 'Lone', pluginData: [store('behaviour', behaviour('button'))] }, 'COMPONENT'),
  { op: 'behaviourArgs', id: '0:3' },
  { op: 'ownerVariants', id: '0:3' }
])
script([
  frame(PAGE, { name: 'Set' }, 'COMPONENT_SET'),
  frame('0:3', { name: 'A' }, 'COMPONENT'),
  frame('0:3', { name: 'B' }, 'FRAME'),
  frame('0:3', { name: 'C' }, 'COMPONENT'),
  frame(PAGE, { name: 'Standalone' }, 'COMPONENT'),
  { op: 'createInstance', componentId: '0:4', parent: PAGE },
  { op: 'createInstance', componentId: '0:7', parent: PAGE },
  frame(PAGE, { name: 'Icon', pluginData: [store('icon', { name: 'mdi:cat' })] }),
  frame(PAGE, { name: 'BadIcon', pluginData: [store('icon', { name: 'nope' })] }),
  frame(PAGE, { name: 'Plain' }),
  { op: 'layerKind', id: '0:8' },
  { op: 'layerKind', id: '0:9' },
  { op: 'layerKind', id: '0:10' },
  { op: 'layerKind', id: '0:11' },
  { op: 'layerKind', id: '0:12' },
  { op: 'layerKind', id: '0:3' },
  { op: 'layerKind' },
  { op: 'layerKind', id: null },
  { op: 'layerKind', id: 'gone' },
  { op: 'layerKind', id: 7 },
  { op: 'updateNode', id: '0:8', changes: { componentId: '0:99' } },
  { op: 'layerKind', id: '0:8' },
  { op: 'updateNode', id: '0:8', changes: { componentId: null } },
  { op: 'layerKind', id: '0:8' },
  { op: 'ownerVariants', id: '0:3' },
  { op: 'ownerVariants', id: '0:7' }
])
script([
  { op: 'collectionVariables' },
  { op: 'createCollection', name: 'Colors' },
  { op: 'createCollection', name: 'Sizes' },
  { op: 'collectionVariables' },
  { op: 'createVariable', name: 'red', type: 'COLOR', collectionId: '0:3', value: RED },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: '0:4', value: 8 },
  { op: 'createVariable', name: 'blue', type: 'COLOR', collectionId: '0:3', value: { r: 0, g: 0, b: 1, a: 1 } },
  { op: 'collectionVariables' },
  { op: 'removeVariable', id: '0:6' },
  { op: 'collectionVariables' },
  { op: 'removeCollection', id: '0:3' },
  { op: 'collectionVariables' },
  { op: 'removeCollection', id: '0:4' },
  { op: 'collectionVariables' }
])

// ---- variant conditions, drawsAsMain, shownText ----
const VALUE_SETS = [
  { Checked: 'On', State: 'Rest', Filled: 'Yes', Size: 'S' },
  { Checked: 'Off', State: 'Hover', Filled: 'No', Size: 'M' },
  { Checked: 'On', State: 'Disabled', Filled: 'No', Size: 'L' },
  { Checked: 'Off', State: 'Pressed', Filled: 'Yes', Size: '' },
  { Checked: 'Off', State: 'Rest', Filled: 'No' },
  { Checked: 'Other', State: 'Focus', Filled: 'Maybe', Size: 'S' }
]
const FOCUS_BEHAVIOURS = [
  behaviour('textField', {
    booleans: { filled: { propertyId: 'filled', on: 'Yes', off: 'No' } },
    states: { propertyId: 'state', rest: 'Rest', disabled: 'Disabled', hover: 'Hover', focus: 'Focus', pressed: 'Pressed' }
  }),
  behaviour('button', { states: { propertyId: 'state', hover: 'Hover', pressed: 'Pressed', focus: 'Focus' } }),
  behaviour('slider', { states: { propertyId: 'state', focus: 'Focus' } }),
  ...BEHAVIOUR_CASES
]
for (const [at, value] of FOCUS_BEHAVIOURS.entries()) {
  script([
    frame(PAGE, { name: 'Control', componentPropertyDefinitions: SET_PROPERTIES, pluginData: [store('behaviour', value)] }, 'COMPONENT_SET'),
    ...VALUE_SETS.map((values, index) =>
      frame('0:3', { name: `V${index}`, componentPropertyValues: values }, 'COMPONENT')
    ),
    { op: 'variantConditions', id: '0:3', variants: ['0:4', '0:5', '0:6', '0:7', '0:8', '0:9'] },
    { op: 'variantConditions', id: '0:3', variants: [] },
    ...(at % 4 === 0 ? [{ op: 'variantConditions', id: '0:4', variants: ['0:5'] }] : []),
    { op: 'variantConditions', id: '0:3', variants: ['gone'] },
    { op: 'variantConditions', id: '0:3', variants: 'x' },
    { op: 'variantConditions', id: 'gone', variants: [] }
  ])
}
script([
  { op: 'variantConditions', variants: [] },
  { op: 'variantConditions', id: PAGE },
  { op: 'variantConditions', id: PAGE, variants: [PAGE] },
  frame(PAGE, { name: 'Lone' }, 'COMPONENT'),
  { op: 'variantConditions', id: '0:3', variants: ['0:3'] }
])

const LOOKS = [
  {},
  { opacity: 0.5 },
  { cornerRadius: 4 },
  { fills: [{ type: 'SOLID', color: RED, opacity: 1, visible: true }] },
  { fontSize: 14 },
  { itemSpacing: 8 },
  { layoutMode: 'HORIZONTAL' },
  { paddingTop: 4 },
  { visible: false },
  { name: 'renamed' }
]
for (let round = 0; round < 120; round++) {
  const look = pick(LOOKS)
  const childLook = pick(LOOKS)
  const textMain = pick(['Go', 'Stop'])
  const textInst = pick(['Go', 'Stop'])
  const bindText = chance(0.5)
  const bindVisible = chance(0.4)
  script([
    frame(PAGE, { name: 'Comp', componentPropertyDefinitions: [{ id: 'label#1:0', name: 'Label', type: 'TEXT', defaultValue: 'Go' }, { id: 'flag#1:1', name: 'Flag', type: 'BOOLEAN', defaultValue: 'true' }] }, 'COMPONENT'),
    frame('0:3', { name: 'Label', text: textMain, componentPropertyReferences: [
      ...(bindText ? [{ field: 'TEXT', propertyId: 'label#1:0' }] : []),
      ...(bindVisible ? [{ field: 'VISIBLE', propertyId: 'flag#1:1' }] : [])
    ] }, 'TEXT'),
    frame('0:3', { name: 'Inner' }),
    { op: 'createInstance', componentId: '0:3', parent: PAGE },
    { op: 'updateNode', id: '0:6', changes: look },
    ...(chance(0.6) ? [{ op: 'updateNode', id: '0:7', changes: { text: textInst } }] : []),
    ...(chance(0.5) ? [{ op: 'updateNode', id: '0:7', changes: { visible: chance(0.5) } }] : []),
    ...(chance(0.5) ? [{ op: 'updateNode', id: '0:8', changes: childLook }] : []),
    ...(chance(0.3) ? [{ op: 'updateNode', id: '0:7', changes: { text: textInst, fontSize: 20 } }] : []),
    { op: 'drawsAsMain', instance: '0:6', main: '0:3' },
    { op: 'drawsAsMain', instance: '0:3', main: '0:3' },
    { op: 'drawsAsMain', instance: '0:6', main: '0:6' },
    { op: 'shownText', instance: '0:6', propertyId: 'label#1:0' },
    { op: 'shownText', instance: '0:6', propertyId: 'nope' },
    ...(chance(0.6) ? [{ op: 'updateNode', id: '0:6', changes: { componentPropertyAssignments: { 'label#1:0': pick(['Go', 'Hi', '']) } } }, { op: 'shownText', instance: '0:6', propertyId: 'label#1:0' }] : []),
    { op: 'shownText', instance: PAGE, propertyId: 'label#1:0' },
    { op: 'getNode', id: '0:6' }
  ])
}
script([
  { op: 'drawsAsMain', instance: 'gone', main: PAGE },
  { op: 'drawsAsMain', instance: PAGE, main: 'gone' },
  { op: 'drawsAsMain', instance: PAGE },
  { op: 'drawsAsMain', main: PAGE },
  { op: 'drawsAsMain', instance: PAGE, main: PAGE },
  { op: 'shownText', instance: 'gone', propertyId: 'x' },
  { op: 'shownText', instance: PAGE },
  { op: 'shownText', instance: PAGE, propertyId: 'x' },
  { op: 'shownText', propertyId: 'x' }
])

// ---- CSS flow (import/flow.ts) ----
const TRACK_VALUES = [
  'repeat(3, 1fr)', '1fr 2fr', '100px auto', 'minmax(0, 1fr) 200px', 'repeat(2, minmax(100px, 1fr))',
  'none', 'subgrid', 'auto-fit', 'repeat(auto-fit, 100px)', 'repeat(30, 1fr)', '10rem 5em', '1.5fr',
  '-5px', '12', ' 1fr  2fr ', 'REPEAT(2, 1FR)', 'fit-content(100px)', 'min-content', '50%',
  'repeat(2, repeat(2, 1fr))', 'repeat( 2 , 1fr )', 'repeat(0, 1fr)', 'repeat(1.5, 1fr)',
  'repeat(2,)', 'repeat(,1fr)', '1.2.3fr', '.fr', '', 'auto auto auto', 'MAX-CONTENT', 'minmax(10px)',
  'minmax(', 'minmax(1fr, 2px', 'repeat(0x2, 1fr)', 'repeat(1e1, 1fr)', 'repeat(25, 1fr)', '1fr 2fr'
]
const LINE_VALUES = [
  'span 2', '1 / 3', '2 / span 2', '1 / span 3', 'span', '3', '', '1/3', 'SPAN 2', '1 /3', 'auto',
  '2 / 1', '0 / 4', ' span   4 ', 'span 2 / 3', '1 / 2 / 3', '10 / 12', 'span 0', '1 / span', '99999999999999999999 / 1'
]
const AREA_VALUES = ['2 / 1 / 4 / 3', '1 / 2', '3', '1 / 2 / 3', ' 1 / 2 ', '1 / 2 / 3 / 4 / 5', '', '1 / 2 / 3 / ', '/ 1', '2 / / 4']
const DIRECTIONS = ['row', 'column', 'row-reverse', 'column-reverse', 'column ', '', 'ROW', 'nonsense']
const JUSTIFY = ['center', 'flex-start', 'end', 'space-between', 'space-around', 'between', 'normal', 'safe center', 'stretch', '', 'left']
const ALIGN_ITEMS = ['center', 'flex-start', 'flex-end', 'stretch', 'normal', 'baseline', 'first baseline', 'safe end', 'start', 'nonsense', '']
const ALIGN_CONTENT = ['center', 'flex-start', 'flex-end', 'start', 'end', 'space-between', 'stretch', 'normal', 'safe center', 'unsafe  end', 'safe', 'space-around', '', ' Center ', 'center end']
const LENGTHS = ['100px', '10rem', '50%', 'auto', '12', '1.5px', '100%', ' 100% ', '', 'calc(1px + 2px)', '3em', '-4px']
const GAPS = ['0', '0px', '8px', '2rem', '1em', 'normal', '8px 4px']
const SPACES = ['nowrap', 'pre', 'normal', 'pre-wrap', ' nowrap ', '']
const ALIGNS = ['left', 'start', 'right', 'end', 'center', 'justify', ' Center ', '']
const FLEX_GROW = ['0', '1', '2.5', '-1', 'auto', 'x']
const FLEX = ['1', 'auto', '0 1 auto', '2 2', 'none', '1 1 0%', ' auto ', '0', '']
const DISPLAYS = ['block', 'inline', 'inline-block', 'flex', 'grid', 'inline-flex', 'inline-grid', 'none', 'table']
const TAGS = ['div', 'button', 'BUTTON', 'span', 'a', undefined]

function cssStyle(): Record<string, string> {
  const style: Record<string, string> = {}
  const set = (key: string, values: readonly string[], p = 0.4) => {
    if (chance(p)) style[key] = pick(values)
  }
  set('grid-template-columns', TRACK_VALUES)
  set('grid-template-rows', TRACK_VALUES, 0.25)
  set('grid-column', LINE_VALUES, 0.3)
  set('grid-row', LINE_VALUES, 0.3)
  set('grid-area', AREA_VALUES, 0.3)
  set('flex-direction', DIRECTIONS)
  set('justify-content', JUSTIFY)
  set('align-items', ALIGN_ITEMS)
  set('align-content', ALIGN_CONTENT, 0.5)
  set('flex-wrap', ['wrap', 'nowrap', 'wrap-reverse', ' wrap'], 0.3)
  set('width', LENGTHS, 0.5)
  set('height', LENGTHS, 0.5)
  set('gap', GAPS, 0.3)
  set('row-gap', GAPS, 0.2)
  set('column-gap', GAPS, 0.2)
  set('white-space', SPACES, 0.3)
  set('text-align', ALIGNS, 0.3)
  set('flex-grow', FLEX_GROW, 0.3)
  set('flex', FLEX, 0.3)
  return style
}

for (let round = 0; round < 420; round++) {
  const ops: unknown[] = []
  const ids: string[] = []
  let next = 3
  const make = (parent: string, type: string, overrides: Record<string, unknown>) => {
    ops.push(frame(parent, overrides, type))
    ids.push(`0:${next}`)
    return `0:${next++}`
  }
  const parent = make(PAGE, 'FRAME', {
    layoutMode: pick(['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID']),
    layoutWrap: pick(['NO_WRAP', 'WRAP', 'WRAP']),
    counterAxisAlign: pick(['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']),
    primaryAxisAlign: pick(['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN']),
    primaryAxisSizing: pick(['FIXED', 'HUG']),
    counterAxisSizing: pick(['FIXED', 'HUG']),
    width: pick([0, 100, 300]),
    height: pick([0, 80, 200])
  })
  const kids = 1 + Math.floor(random() * 4)
  for (let i = 0; i < kids; i++) {
    const type = pick(['FRAME', 'FRAME', 'TEXT', 'RECTANGLE'])
    const o: Record<string, unknown> = {
      layoutAlignSelf: pick(['AUTO', 'AUTO', 'MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']),
      layoutGrow: pick([0, 0, 1]),
      width: pick([0, 40, 120]),
      height: pick([0, 20, 60])
    }
    if (chance(0.25)) o.layoutPositioning = 'ABSOLUTE'
    if (type === 'FRAME') {
      o.layoutMode = pick(['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID'])
      o.primaryAxisSizing = pick(['FIXED', 'HUG'])
      o.counterAxisSizing = pick(['FIXED', 'HUG'])
      o.counterAxisAlign = pick(['MIN', 'CENTER', 'STRETCH'])
    }
    if (type === 'TEXT') o.textAutoResize = pick(['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT', 'TRUNCATE'])
    make(parent, type, o)
  }
  for (let i = 0; i < 7; i++) {
    const id = chance(0.35) ? parent : pick(ids)
    const style = cssStyle()
    const which = pick(['applyGridPlacement', 'applyContainerLayout', 'applyWrappedAlignContent', 'applyFlowSizing', 'applyFlowSizing'])
    const op: Record<string, unknown> = { op: which, id, style }
    if (which === 'applyContainerLayout') {
      op.flow = pick(['block', 'flex', 'grid', 'inline'])
      const tag = pick(TAGS)
      if (tag !== undefined) op.tag = tag
    }
    if (which === 'applyFlowSizing') {
      op.display = pick(DISPLAYS)
      op.parentFlow = pick(['none', 'block', 'flex', 'grid', 'inline'])
    }
    ops.push(op)
  }
  script(ops)
}
script([
  frame(PAGE, { layoutMode: 'VERTICAL' }),
  frame('0:3', {}),
  { op: 'applyGridPlacement', id: 'gone', style: {} },
  { op: 'applyGridPlacement', id: '0:4', style: { 'grid-column': 'span 2' } },
  { op: 'applyGridPlacement', id: '0:4', style: 5 },
  { op: 'applyGridPlacement', id: '0:4', style: { 'grid-row': 4 } },
  { op: 'applyGridPlacement' },
  { op: 'applyContainerLayout', id: '0:4', style: {} },
  { op: 'applyContainerLayout', id: '0:4', style: {}, flow: 'table' },
  { op: 'applyContainerLayout', id: 'gone', style: {}, flow: 'table' },
  { op: 'applyContainerLayout', id: '0:4', style: [], flow: 'table' },
  { op: 'applyContainerLayout', id: '0:4', tag: 5, style: {}, flow: 'flex' },
  { op: 'applyContainerLayout', id: '0:4', style: { 'flex-direction': 'column' }, flow: 'flex' },
  { op: 'applyWrappedAlignContent', id: '0:3', style: { height: '100px', 'align-content': 'center' } },
  { op: 'applyWrappedAlignContent', id: '0:3' },
  { op: 'applyWrappedAlignContent', id: 'gone' },
  { op: 'applyFlowSizing', id: '0:4', style: {}, display: 'block', parentFlow: 'block' },
  { op: 'applyFlowSizing', id: '0:4', style: {}, parentFlow: 'block' },
  { op: 'applyFlowSizing', id: '0:4', style: {}, display: 'block', parentFlow: 'weird' },
  { op: 'applyFlowSizing', id: '0:4', style: {}, display: 'block' },
  { op: 'applyFlowSizing', id: 'gone', style: {}, display: 'block', parentFlow: 'none' }
])

// ---- text: paragraphs and letter spacing ----
const LIST_TYPES = ['NONE', 'NONE', 'ORDERED', 'UNORDERED']
function paragraph(): Record<string, unknown> {
  const p: Record<string, unknown> = { listType: pick(LIST_TYPES), indentation: pick([0, 1, 2, 3]) }
  if (chance(0.2)) p.paragraphSpacing = pick([0, 4, 8])
  if (chance(0.15)) p.listSpacing = pick([0, 4, 8])
  if (chance(0.15)) p.paragraphIndent = pick([0, 12, 24])
  return p
}
for (let round = 0; round < 160; round++) {
  const count = pick([0, 1, 2, 3, 4, 6])
  const paragraphs = Array.from({ length: count }, paragraph)
  const gaps = [0, 4, 8, 8, 12, 16, 12.5, 0.5, -3, 1e21]
  script([
    frame(PAGE, { name: 'T' }, 'TEXT'),
    {
      op: 'applyParagraphs',
      id: '0:3',
      fields: { textParagraphs: paragraphs },
      spaceAfter: Array.from({ length: count }, () => pick(gaps)),
      indents: Array.from({ length: count }, () => pick([0, 0, 16, 24, 8.5])),
      ...(chance(0.5) ? { hangingList: chance(0.5) } : {})
    },
    { op: 'getNode', id: '0:3' }
  ])
}
script([
  frame(PAGE, {}, 'TEXT'),
  { op: 'applyParagraphs', id: '0:3', fields: { textParagraphs: [] }, spaceAfter: [], indents: [] },
  { op: 'applyParagraphs', id: '0:3', spaceAfter: [], indents: [] },
  { op: 'applyParagraphs', id: '0:3', spaceAfter: [], indents: [], hangingList: true },
  { op: 'applyParagraphs', id: '0:3', fields: {}, spaceAfter: [1], indents: [] },
  { op: 'applyParagraphs', id: '0:3', fields: { textParagraphs: [{ listType: 'NONE', indentation: 1 }] }, spaceAfter: [1], indents: [] },
  { op: 'applyParagraphs', id: '0:3', fields: { textParagraphs: [{ listType: 'NONE', indentation: 1 }] }, spaceAfter: ['x'], indents: [0] },
  { op: 'applyParagraphs', id: '0:3', fields: { textParagraphs: [{ listType: 'NONE', indentation: 1 }] }, spaceAfter: 4, indents: [0] },
  { op: 'applyParagraphs', id: '0:3', fields: { textParagraphs: [{ listType: 'BAD', indentation: 1 }] }, spaceAfter: [1], indents: [0] },
  { op: 'applyParagraphs', id: '0:3', fields: { textParagraphs: [{ listType: 'NONE', indentation: 1 }, { listType: 'NONE', indentation: 1 }] }, spaceAfter: [{ $num: 'NaN' }, { $num: 'NaN' }], indents: [{ $num: '-0' }, { $num: 'Infinity' }] },
  { op: 'applyParagraphs', id: '0:3', fields: { textParagraphs: [{ listType: 'ORDERED', indentation: 1 }, { listType: 'ORDERED', indentation: 1 }, { listType: 'NONE', indentation: 1 }] }, spaceAfter: [3, 3, 9], indents: [0, 0, 5], hangingList: 'yes' },
  { op: 'applyParagraphs', id: 'gone', fields: {}, spaceAfter: [], indents: [] },
  { op: 'applyParagraphs', fields: {}, spaceAfter: [], indents: [] },
  { op: 'getNode', id: '0:3' }
])
const SPACINGS = [
  { unit: 'PIXELS', value: 0 }, { unit: 'PIXELS', value: 2 }, { unit: 'PERCENT', value: 5 },
  { unit: 'PERCENT', value: 10 }, { unit: 'PIXELS', value: 1.6 }, { unit: 'PERCENT', value: 0 }
]
for (let round = 0; round < 160; round++) {
  const length = pick([0, 5, 12, 20])
  const runs = Array.from({ length: pick([0, 1, 2, 3, 4]) }, () => {
    const style: Record<string, unknown> = {}
    if (chance(0.7)) style.letterSpacing = pick(SPACINGS)
    if (chance(0.5)) style.fontSize = pick([12, 16, 20, 32])
    if (chance(0.2)) style.fontWeight = 700
    return { start: pick([0, 0, 2, 5, 8, 15, 30]), length: pick([0, 1, 3, 5, 12, 40]), style }
  })
  script([
    frame(PAGE, {
      text: 'x'.repeat(length),
      letterSpacing: pick(SPACINGS),
      fontSize: pick([12, 16, 20]),
      styleRuns: runs
    }, 'TEXT'),
    { op: 'uniformLetterSpacing', id: '0:3' },
    ...(chance(0.3) ? [{ op: 'updateNode', id: '0:3', changes: { text: 'héllo 👍' } }, { op: 'uniformLetterSpacing', id: '0:3' }] : [])
  ])
}
script([
  { op: 'uniformLetterSpacing', id: 'gone' },
  { op: 'uniformLetterSpacing' },
  frame(PAGE, { text: 'abc', letterSpacing: { unit: 'PIXELS', value: 1 }, styleRuns: [{ start: 0, length: 3, style: { letterSpacing: { unit: 'PERCENT', value: 10 }, fontSize: 10 } }], fontSize: 10 }, 'TEXT'),
  { op: 'uniformLetterSpacing', id: '0:3' },
  frame(PAGE, { text: 'abc', letterSpacing: { unit: 'PIXELS', value: 1 }, styleRuns: [{ start: 0, length: 2, style: { letterSpacing: { unit: 'PIXELS', value: 1 } } }, { start: 2, length: 1, style: { letterSpacing: { unit: 'PERCENT', value: 10 }, fontSize: 10 } }], fontSize: 10 }, 'TEXT'),
  { op: 'uniformLetterSpacing', id: '0:4' },
  frame(PAGE, { text: 'abc', letterSpacing: { unit: 'PIXELS', value: 1 }, styleRuns: [{ start: { $num: 'NaN' }, length: 3, style: {} }] }, 'TEXT'),
  { op: 'uniformLetterSpacing', id: '0:5' }
])

// ---- generated scripts ----
for (let round = 0; round < 260; round++) {
  const ops: unknown[] = []
  const ids: string[] = [PAGE]
  let next = 3
  const create = (parent: string, type = 'FRAME') => {
    ops.push(layer(parent, type))
    ids.push(`0:${next}`)
    return `0:${next++}`
  }
  const containers = [PAGE]
  const count = 2 + Math.floor(random() * 5)
  for (let i = 0; i < count; i++) {
    const parent = pick(containers)
    const type = pick(['FRAME', 'FRAME', 'RECTANGLE', 'TEXT', 'GROUP'])
    const id = create(parent, type)
    if (type === 'FRAME') containers.push(id)
  }
  for (let i = 0; i < 8; i++) {
    const id = pick(ids.slice(1))
    const parent = chance(0.8) ? pick(ids) : undefined
    const op: Record<string, unknown> = { id }
    if (parent !== undefined) op.parent = parent
    const which = pick([
      'borderWidths',
      'ownLayerName',
      'addGridContainer',
      'addGridPlacement',
      'constraintSizes',
      'placement',
      'addPositioning'
    ])
    if (which === 'constraintSizes') op.axis = pick(['width', 'height'])
    if (which.startsWith('add') && chance(0.5)) op.style = { display: 'block', top: '1px' }
    if (which === 'addGridContainer') op.css = pick(['literal', 'field', 'var'])
    ops.push({ op: which, ...op })
  }
  script(ops)
}

process.stdout.write(`${rows.join('\n')}\n`)
