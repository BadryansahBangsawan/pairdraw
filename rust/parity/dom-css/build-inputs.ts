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

// ---- stateTailwindClasses / stateStylesToTailwind (states/tailwind.ts) --------------------
script([
  frame(3, { name: 'Card', width: 200, height: 100, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 } }], strokes: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 0, g: 0, b: 0, a: 1 }, weight: 1, align: 'INSIDE' }] }),
  frame(4, { name: 'Label', width: 80, height: 20 }, '0:3'),
  { op: 'stateTailwindClasses', id: '0:3' }
])
script([
  frame(3, { name: 'Card', width: 200, height: 100, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 } }] }),
  frame(4, { name: 'Label', width: 80, height: 20 }, '0:3'),
  { op: 'stateStylesToTailwind', id: '0:3' }
])
script([
  frame(3, { name: 'Card', width: 200, height: 100, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 } }] }),
  { op: 'stateTailwindClasses', id: '0:3', themeVariables: ['--brand'] }
])
script([{ op: 'stateStylesToTailwind', id: 'nope' }])

// ---- backgroundPaint arguments -----------------------------------------------------------
script([{ op: 'backgroundPaint', style: {}, width: 'x', height: 1 }])
script([{ op: 'backgroundPaint', style: {}, width: 1, height: 'x' }])
script([{ op: 'backgroundPaint', width: 1, height: 1 }])

// ---- stateStyles with combined variant conditions ----------------------------------------
const STATE_SET = [variantProperty('state', 'State', ['Rest', 'Hover']), variantProperty('checked', 'Checked', ['Off', 'On'])]
const stateControl = (values: Record<string, string>, fill: unknown) => [
  frame(PAGE, {
    name: 'Button',
    componentPropertyDefinitions: STATE_SET,
    pluginData: [store('behaviour', behaviour('button', {
      booleans: { checked: { propertyId: 'Checked', on: 'On', off: 'Off' } },
      states: { propertyId: 'State', rest: 'Rest', hover: 'Hover' }
    }))]
  }, 'COMPONENT_SET'),
  frame('0:3', { name: 'Rest=Off', componentPropertyValues: values }, 'COMPONENT'),
  frame('0:4', { name: 'Face', width: 100, height: 30, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: fill }] }),
  { op: 'stateStyles', id: '0:3' }
]
script(stateControl({ State: 'Rest', Checked: 'Off' }, { r: 1, g: 0, b: 0, a: 1 }))
script(stateControl({ State: 'Hover', Checked: 'Off' }, { r: 0, g: 0, b: 1, a: 1 }))
script(stateControl({ State: 'Hover', Checked: 'On' }, { r: 0, g: 1, b: 0, a: 1 }))
script([
  frame(PAGE, {
    name: 'Pair',
    componentPropertyDefinitions: STATE_SET,
    pluginData: [store('behaviour', behaviour('button', {
      booleans: { checked: { propertyId: 'Checked', on: 'On', off: 'Off' } },
      states: { propertyId: 'State', rest: 'Rest', hover: 'Hover' }
    }))]
  }, 'COMPONENT_SET'),
  frame('0:3', { name: 'Rest=Off', componentPropertyValues: { State: 'Rest', Checked: 'Off' } }, 'COMPONENT'),
  frame('0:3', { name: 'Hover=Off', componentPropertyValues: { State: 'Hover', Checked: 'Off' } }, 'COMPONENT'),
  frame('0:3', { name: 'Rest=On', componentPropertyValues: { State: 'Rest', Checked: 'On' } }, 'COMPONENT'),
  frame('0:3', { name: 'Hover=On', componentPropertyValues: { State: 'Hover', Checked: 'On' } }, 'COMPONENT'),
  frame('0:3', { name: 'A', width: 10, height: 10, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 } }] }),
  frame('0:6', { name: 'B', width: 10, height: 10, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 0, g: 1, b: 0, a: 1 } }] }),
  { op: 'stateStyles', id: '0:3' }
])

// ---- restLayerOf (behaviours/states/model.ts) ---------------------------------------------
script([
  frame(3, { name: 'Card', width: 200, height: 100 }, PAGE, 'COMPONENT'),
  frame(4, { name: 'Label', width: 80, height: 20 }, '0:3'),
  { op: 'restLayerOf', id: '0:3', path: [0] }
])
script([
  frame(3, { name: 'Card', width: 200, height: 100 }, PAGE, 'COMPONENT'),
  { op: 'restLayerOf', id: '0:3', path: [] }
])
script([{ op: 'restLayerOf', id: 'nope', path: [] }])

// ---- layerClassNames (behaviours/states/names.ts) ----------------------------------------
script([
  frame(3, { name: 'Card', width: 200, height: 100 }),
  frame(4, { name: 'Label', width: 80, height: 20 }, '0:3', 'TEXT'),
  { op: 'layerClassNames', id: '0:3' }
])
script([
  frame(3, { name: 'Set', width: 200, height: 100 }, PAGE, 'COMPONENT_SET'),
  frame(4, { name: 'Rest', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  frame(5, { name: 'Face', width: 200, height: 100 }, '0:4'),
  frame(6, { name: 'Label', width: 80, height: 20 }, '0:5'),
  frame(7, { name: 'Label', width: 80, height: 20 }, '0:5'),
  { op: 'layerClassNames', id: '0:3' }
])
script([{ op: 'layerClassNames', id: 'nope' }])

// ---- stateStyles (behaviours/states/model.ts) --------------------------------------------
script([
  frame(3, { name: 'Card', width: 200, height: 100 }),
  frame(4, { name: 'Label', width: 80, height: 20 }, '0:3', 'TEXT'),
  { op: 'stateStyles', id: '0:3' }
])
script([
  frame(3, { name: 'Button', width: 120, height: 40 }, PAGE, 'COMPONENT'),
  frame(4, { name: 'Face', width: 120, height: 40 }, '0:3'),
  { op: 'stateStyles', id: '0:3' }
])
script([
  frame(3, { name: 'Set', width: 200, height: 100 }, PAGE, 'COMPONENT_SET'),
  frame(4, { name: 'Rest', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  frame(5, { name: 'Hover', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  { op: 'stateStyles', id: '0:3' }
])
script([{ op: 'stateStyles', id: 'nope' }])

// ---- behaviourControls (behaviours/controls.ts) ----
/** Builds a graph through ops and tracks the ids `createNode` and `createInstance` hand out. */
class Fixture {
  ops: unknown[] = []
  next = 3
  kids = new Map<string, string[]>()
  names = new Map<string, string>()
  create(parent: string, type: string, overrides: Record<string, unknown> = {}): string {
    const id = `0:${this.next++}`
    this.ops.push(frame(parent, overrides, type))
    this.kids.set(id, [])
    this.kids.get(parent)?.push(id)
    this.names.set(id, String(overrides.name ?? type))
    return id
  }
  /** An instance of `componentId` in `parent`, and each original layer's copy. */
  instance(componentId: string, parent: string): { id: string; copy: Map<string, string> } {
    const id = `0:${this.next++}`
    this.ops.push({ op: 'createInstance', componentId, parent })
    this.kids.set(id, [])
    this.kids.get(parent)?.push(id)
    this.names.set(id, this.names.get(componentId) ?? '')
    const copy = new Map<string, string>()
    const walk = (source: string, target: string) => {
      for (const child of this.kids.get(source) ?? []) {
        const made = `0:${this.next++}`
        copy.set(child, made)
        this.kids.set(made, [])
        this.kids.get(target)?.push(made)
        this.names.set(made, this.names.get(child) ?? '')
        walk(child, made)
      }
    }
    walk(componentId, id)
    return { id, copy }
  }
}
const slotRef = (name: string) => [{ field: 'SLOT_CONTENT', propertyId: `${name}#s` }]
const SLOT_NAMES = ['track', 'range', 'thumb', 'list', 'panels', 'items', 'trigger', 'content', 'deep', 'increment']
const CONTROL_PROPERTIES = [
  variantProperty('checked', 'Checked', ['On', 'Off'], 'Off'),
  variantProperty('state', 'State', ['Rest', 'Hover', 'Disabled'], 'Rest'),
  variantProperty('tab', 'Tab', ['One', 'Two', 'Three'], 'One'),
  variantProperty('bare', 'Bare', [], ''),
  { id: 'flag#b', name: 'Flag', type: 'BOOLEAN', defaultValue: 'false' },
  { id: 'flagon#b', name: 'FlagOn', type: 'BOOLEAN', defaultValue: 'true' },
  { id: 'label#t', name: 'Label', type: 'TEXT', defaultValue: 'Hello' },
  ...SLOT_NAMES.map((name) => ({ id: `${name}#s`, name, type: 'SLOT', defaultValue: '' }))
]
interface ControlSpec {
  /** The set's behaviour as stored; `undefined` stores none. */
  behaviour: unknown
  /** The values of the set's two variants. */
  values?: [Record<string, string>, Record<string, string>]
  /** Layers in the first instance's items slot that are controls. */
  itemCount?: number
  /** `componentPropertyAssignments` of each instance, in order. */
  assignments?: Array<Record<string, string> | null>
  /** Names of the three instances. */
  names?: [string, string, string]
}
interface ControlIds {
  root: string
  set: string
  v0: string
  v1: string
  /** The three instances: two in the root, the third in the group frame. */
  instances: string[]
  group: string
}
function controlFixture(f: Fixture, spec: ControlSpec): ControlIds {
  const itemSet = f.create(PAGE, 'COMPONENT_SET', {
    name: 'Item',
    componentPropertyDefinitions: [variantProperty('checked', 'Checked', ['On', 'Off'], 'Off')],
    pluginData: [
      store('behaviour', behaviour('radio', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' } } }))
    ]
  })
  const item = f.create(itemSet, 'COMPONENT', { name: 'Checked=On', componentPropertyValues: { Checked: 'On' } })
  const inner = f.create(PAGE, 'COMPONENT_SET', {
    name: 'Inner',
    componentPropertyDefinitions: [variantProperty('state', 'State', ['Rest', 'Hover'], 'Rest')],
    pluginData: [store('behaviour', behaviour('button', { states: { propertyId: 'state', rest: 'Rest' } }))]
  })
  const innerVariant = f.create(inner, 'COMPONENT', { name: 'State=Rest', componentPropertyValues: { State: 'Rest' } })
  f.create(innerVariant, 'FRAME', { name: 'Hidden', componentPropertyReferences: slotRef('track') })
  const set = f.create(PAGE, 'COMPONENT_SET', {
    name: 'Control',
    componentPropertyDefinitions: CONTROL_PROPERTIES,
    pluginData: spec.behaviour === undefined ? [] : [store('behaviour', spec.behaviour)]
  })
  const [values0, values1] = spec.values ?? [{ Checked: 'On', State: 'Rest', Tab: 'Two' }, { State: 'Disabled' }]
  const v0 = f.create(set, 'COMPONENT', { name: 'V0', componentPropertyValues: values0 })
  const v1 = f.create(set, 'COMPONENT', { name: 'V1', componentPropertyValues: values1 })
  f.create(v0, 'TEXT', {
    name: 'Label',
    text: 'Hello',
    componentPropertyReferences: [{ field: 'TEXT', propertyId: 'label#t' }]
  })
  f.create(v0, 'FRAME', { name: 'Marker', componentPropertyReferences: [{ field: 'VISIBLE', propertyId: 'flag#b' }] })
  const track = f.create(v0, 'FRAME', { name: 'Track', componentPropertyReferences: slotRef('track') })
  f.create(track, 'FRAME', { name: 'Range', componentPropertyReferences: slotRef('range') })
  for (const name of ['thumb', 'list', 'panels', 'items', 'trigger', 'content', 'increment'])
    f.create(v0, 'FRAME', { name: name[0].toUpperCase() + name.slice(1), componentPropertyReferences: slotRef(name) })
  const plain = f.create(v0, 'FRAME', { name: 'Plain' })
  f.create(plain, 'FRAME', { name: 'Deep', componentPropertyReferences: slotRef('deep') })
  f.instance(innerVariant, v0)
  f.create(v1, 'TEXT', {
    name: 'Label',
    text: 'Hi',
    componentPropertyReferences: [{ field: 'TEXT', propertyId: 'label#t' }]
  })

  const root = f.create(PAGE, 'FRAME', { name: 'Root' })
  const first = f.instance(v0, root)
  const second = f.instance(v1, root)
  const group = f.create(root, 'FRAME', { name: 'Group/100%#1' })
  const third = f.instance(v0, group)
  const instances = [first.id, second.id, third.id]
  spec.names?.forEach((name, at) => f.ops.push({ op: 'updateNode', id: instances[at], changes: { name } }))
  ;(spec.assignments ?? []).forEach((assignment, at) => {
    if (assignment)
      f.ops.push({ op: 'updateNode', id: instances[at], changes: { componentPropertyAssignments: assignment } })
  })
  // The first instance's slots get content: items (controls and decoration), tab triggers,
  // tab panels and a collapsible's content.
  const slotOf = (name: string) => {
    const original = f.kids.get(v0)?.find((id) => f.names.get(id) === name)
    return original ? first.copy.get(original) : undefined
  }
  const items = slotOf('Items')
  if (items) {
    for (let at = 0; at < (spec.itemCount ?? 2); at++) f.instance(item, items)
    f.create(items, 'FRAME', { name: 'Decoration' })
  }
  for (const [slot, names] of [
    ['List', ['Tab A', 'Tab B', 'Tab B']],
    ['Panels', ['Panel A', 'Panel B']],
    ['Content', ['Body']]
  ] as const) {
    const frameId = slotOf(slot)
    if (frameId) for (const name of names) f.create(frameId, 'FRAME', { name })
  }
  return { root, set, v0, v1, instances, group }
}
const ON_OFF = { propertyId: 'checked', on: 'On', off: 'Off' }
const CONTROL_BEHAVIOURS: Array<[string, Record<string, unknown>]> = [
  ['tabs', behaviour('tabs', { booleans: { value: { propertyId: 'tab' } }, parts: { list: 'list#s', panels: 'panels#s' } })],
  ['tabs, list only', behaviour('tabs', { booleans: { value: { propertyId: 'tab' } }, parts: { list: 'list#s' } })],
  ['tabs, no parts', behaviour('tabs', { booleans: { value: { propertyId: 'tab' } } })],
  ['tabs, no value', behaviour('tabs', { parts: { list: 'list#s', panels: 'panels#s' } })],
  ['tabs, value without options', behaviour('tabs', { booleans: { value: { propertyId: 'bare' } }, parts: { list: 'list#s' } })],
  ['tabs, value not a variant', behaviour('tabs', { booleans: { value: { propertyId: 'flag#b' } }, parts: { list: 'list#s' } })],
  ['tabs, value missing', behaviour('tabs', { booleans: { value: { propertyId: 'nope' } }, parts: { list: 'list#s' } })],
  ['tabs, parts unbound', behaviour('tabs', { booleans: { value: { propertyId: 'tab' } }, parts: { list: 'nope#s', panels: '' } })],
  ['collapsible', behaviour('collapsible', { booleans: { open: ON_OFF }, parts: { trigger: 'trigger#s', content: 'content#s' } })],
  ['collapsible, no content', behaviour('collapsible', { booleans: { open: ON_OFF }, parts: { trigger: 'trigger#s' } })],
  ['radioGroup', behaviour('radioGroup', { parts: { items: 'items#s' } })],
  ['toggleGroup', behaviour('toggleGroup', { booleans: { disabled: { propertyId: 'flag#b' } }, parts: { items: 'items#s' } })],
  ['accordion, no items', behaviour('accordion', { parts: { items: 'nope#s' } })],
  ['button', behaviour('button', { booleans: { disabled: { propertyId: 'state', on: 'Disabled', off: 'Rest' } } })],
  [
    'slider',
    behaviour('slider', {
      numbers: { value: { min: 0, max: 100, step: 1, default: 50 } },
      parts: { track: 'track#s', range: 'range#s', thumb: 'thumb#s' }
    })
  ],
  [
    'switch, booleans of every type',
    behaviour('switch', {
      booleans: {
        value: ON_OFF,
        disabled: { propertyId: 'flag#b' },
        extra: { propertyId: 'flagon#b' },
        absent: { propertyId: 'gone' },
        noOn: { propertyId: 'checked' },
        state: { propertyId: 'state', on: 'Hover' }
      },
      parts: { thumb: 'thumb#s' }
    })
  ],
  ['checkbox, integer-like keys', behaviour('checkbox', { booleans: { value: ON_OFF, 2: ON_OFF, 1: { propertyId: 'flag#b' } }, parts: { indicator: 'deep#s' } })],
  ['numberField, parts', behaviour('numberField', { texts: { text: { propertyId: 'label#t' } }, parts: { increment: 'increment#s', decrement: 'range#s' } })],
  ['textField, text', behaviour('textField', { texts: { value: { propertyId: 'label#t' } } })],
  ['textField, text unbound', behaviour('textField', { texts: { value: { propertyId: 'nope' }, other: { propertyId: '' }, third: { propertyId: 'flag#b' } } })],
  ['states, rest and disabled', behaviour('button', { states: { propertyId: 'state', rest: 'Hover', disabled: 'Rest' } })],
  ['states, authored rest', behaviour('button', { states: { propertyId: 'state', hover: 'Hover', disabled: 'Disabled' } })],
  ['states, empty disabled', behaviour('button', { states: { propertyId: 'state', rest: '', disabled: '' } })],
  ['states, not a variant', behaviour('button', { states: { propertyId: 'flag#b' } })],
  ['states, missing', behaviour('button', { states: { propertyId: 'nope' } })],
  ['progress', behaviour('progress', { numbers: { value: { min: 0, max: 1, step: 0.1, default: 0.5 } }, parts: { track: 'track#s', indicator: 'range#s' } })],
  ['unreadable', 'not json' as unknown as Record<string, unknown>],
  ['null behaviour', null as unknown as Record<string, unknown>],
  ['no behaviour', undefined as unknown as Record<string, unknown>]
]
const controlsRoots = (f: ControlIds) => [
  f.root,
  f.instances[0],
  f.instances[2],
  f.group,
  PAGE,
  f.set,
  'gone',
  ''
]
// With two item instances of one component the text lookup is ambiguous and throws; with none it
// finds the text layers.
for (const itemCount of [2, 0]) {
  for (const [, value] of CONTROL_BEHAVIOURS) {
    const fixture = new Fixture()
    const ids = controlFixture(fixture, {
      behaviour: value,
      itemCount,
      assignments: [{ 'flag#b': 'true' }, null, { 'flag#b': 'false', 'flagon#b': 'false' }]
    })
    script([...fixture.ops, ...controlsRoots(ids).map((root) => ({ op: 'behaviourControls', root }))])
  }
}

// ---- applyStacking (import/stacking.ts) ----
const BLUE_FILL = { type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }
const HIDDEN_FILL = { ...BLUE_FILL, visible: false }
interface Kid {
  overrides?: Record<string, unknown>
  style?: Record<string, string>
}
/** A parent frame (0:3) with children 0:4... and `applyStacking` over `parts` of them. */
function stackingScenario(
  parent: Record<string, unknown>,
  kids: Kid[],
  parentStyle: Record<string, string> = {},
  parts: number[] = kids.map((_, at) => at),
  extra: unknown[] = []
): unknown[] {
  return [
    frame(PAGE, parent),
    ...kids.map((kid) => frame('0:3', kid.overrides ?? {})),
    ...extra,
    {
      op: 'applyStacking',
      id: '0:3',
      style: parentStyle,
      parts: parts.map((at) => ({ id: `0:${4 + at}`, style: kids[at].style ?? {} }))
    },
    { op: 'getNode', id: '0:3' }
  ]
}
const ABS = { layoutPositioning: 'ABSOLUTE' }
const positioned = (z?: string, position = 'absolute'): Kid => ({
  overrides: ABS,
  style: z === undefined ? { position } : { position, 'z-index': z }
})
const FLOW: Kid = { style: {} }
const FILLED = { layoutMode: 'NONE', width: 200, height: 100, fills: [BLUE_FILL], cornerRadius: 6 }
// Nothing to do: no parts, nothing positioned, all positioned at level 0 with no flow box after.
script(stackingScenario(FILLED, [], {}))
script(stackingScenario(FILLED, [FLOW, FLOW]))
script(stackingScenario(FILLED, [positioned(), positioned('0'), positioned('auto'), positioned('')]))
script(stackingScenario(FILLED, [positioned(), FLOW]))
script(stackingScenario({ ...FILLED, layoutMode: 'HORIZONTAL' }, [{ overrides: {}, style: { position: 'absolute', 'z-index': '3' } }, FLOW]))
// Painted out of order by z-index, with and without a flow box.
script(stackingScenario(FILLED, [positioned('2'), FLOW, positioned('1'), positioned('-1'), positioned('-3'), positioned('1')]))
script(stackingScenario({ ...FILLED, layoutMode: 'VERTICAL' }, [positioned('2'), FLOW, positioned('-1'), positioned('0')]))
script(stackingScenario({ ...FILLED, layoutMode: 'GRID' }, [positioned('5'), FLOW, FLOW, positioned('-2')]))
// A flow box before a positioned level-0 box and after one.
script(stackingScenario(FILLED, [FLOW, positioned('0')]))
script(stackingScenario(FILLED, [positioned('0'), FLOW, positioned('4')]))
script(stackingScenario(FILLED, [positioned('0'), FLOW]))
// A positioned box that cannot move (flow parent, not absolute) counts as a flow box.
script(stackingScenario({ ...FILLED, layoutMode: 'HORIZONTAL' }, [{ style: { position: 'relative', 'z-index': '2' } }, { overrides: ABS, style: { position: 'absolute', 'z-index': '-1' } }]))
// Positions: static, relative, fixed, sticky, empty, padded, missing.
for (const position of ['static', 'relative', 'fixed', 'sticky', '', '  absolute  ', 'Absolute', 'inherit'])
  script(stackingScenario(FILLED, [{ overrides: ABS, style: { position, 'z-index': '-2' } }, FLOW]))
script(stackingScenario(FILLED, [{ overrides: ABS, style: { 'z-index': '-2' } }, FLOW]))
// z-index values.
for (const z of ['-1', ' -1 ', '+2', '1.5', '2px', 'abc', '', 'auto', '-0', '0', '10', '99999999999999999999', '-99999999999999999999', '1e3', '0x10', '٣', ' ', 'Infinity', '-5']) {
  script(stackingScenario(FILLED, [positioned(z), FLOW, positioned('1')]))
}
// A negative layer lifts the container's fills unless the container forms a stacking context.
const NEGATIVE: Kid[] = [positioned('-1'), FLOW]
const CONTEXTS: Array<Record<string, string>> = [
  {},
  { position: 'fixed' },
  { position: 'sticky' },
  { position: 'relative' },
  { position: 'relative', 'z-index': '1' },
  { position: 'relative', 'z-index': 'auto' },
  { position: 'static', 'z-index': '1' },
  { 'z-index': '1' },
  { opacity: '0.5' },
  { opacity: '1' },
  { opacity: ' 0.999 ' },
  { opacity: '.5' },
  { opacity: '5e-1' },
  { opacity: '0.5abc' },
  { opacity: 'abc' },
  { opacity: '' },
  { opacity: '-1' },
  { opacity: '-Infinity' },
  { opacity: '+Infinity' },
  { opacity: '1.' },
  { opacity: '.' },
  { opacity: '1e' },
  { opacity: '0e5' },
  { opacity: '50%' },
  { transform: 'none' },
  { transform: 'rotate(5deg)' },
  { transform: '' },
  { transform: ' none ' },
  { filter: 'none' },
  { filter: 'blur(2px)' },
  { filter: '' },
  { isolation: 'isolate' },
  { isolation: 'auto' },
  { isolation: ' isolate ' },
  { 'mix-blend-mode': 'normal' },
  { 'mix-blend-mode': 'multiply' },
  { 'mix-blend-mode': '' },
  { position: 'fixed', opacity: '0.5', transform: 'x' }
]
for (const style of CONTEXTS) script(stackingScenario(FILLED, NEGATIVE, style))
// The lifted background: fills, corners, sizes, parent layout, visible and hidden fills.
const BACKGROUND_PARENTS: Array<Record<string, unknown>> = [
  FILLED,
  { ...FILLED, layoutMode: 'HORIZONTAL' },
  { ...FILLED, layoutMode: 'GRID' },
  { ...FILLED, fills: [HIDDEN_FILL] },
  { ...FILLED, fills: [HIDDEN_FILL, BLUE_FILL] },
  { ...FILLED, fills: [] },
  { ...FILLED, independentCorners: true, topLeftRadius: 1, topRightRadius: 2, bottomRightRadius: 3, bottomLeftRadius: 4 },
  { ...FILLED, width: 0, height: 0 },
  { ...FILLED, width: 33.5, height: { $num: '-0' } },
  { ...FILLED, strokes: [stroke(2)], effects: [] }
]
for (const parent of BACKGROUND_PARENTS) script(stackingScenario(parent, [positioned('-2'), FLOW, positioned('-1'), positioned('3')]))
// More than one negative layer keeps the lifted background below the flow.
script(stackingScenario(FILLED, [FLOW, positioned('-1'), FLOW, positioned('-1'), positioned('-4')]))
// Parts that are not the parent's children, repeated, the parent itself, an ancestor, a subset, other order.
script(stackingScenario(FILLED, [positioned('1'), FLOW, positioned('-1')], {}, [2, 0]))
script(stackingScenario(FILLED, [positioned('1'), FLOW, positioned('-1')], {}, [2, 2, 0, 0, 1]))
script(stackingScenario(FILLED, [positioned('-1'), FLOW], {}, [1, 0]))
script(stackingScenario(FILLED, [positioned('-1'), FLOW], {}, [], [frame(PAGE, {})]))
script([
  frame(PAGE, FILLED),
  frame(PAGE, {}),
  { op: 'applyStacking', id: '0:3', parts: [{ id: '0:4', style: { position: 'absolute', 'z-index': '-1' } }, { id: '0:3', style: { position: 'absolute' } }] },
  { op: 'applyStacking', id: '0:3', parts: [{ id: '0:2', style: { position: 'absolute', 'z-index': '-1' } }, { id: '0:4', style: {} }] },
  { op: 'applyStacking', id: '0:3', parts: [{ id: '0:2', style: { position: 'absolute', 'z-index': '2' } }] },
  { op: 'getNode', id: '0:3' }
])
// A container that cannot hold children (a slice), and nodes layout leaves out.
script([
  frame(PAGE, {}, 'SLICE'),
  frame(PAGE, {}),
  { op: 'applyStacking', id: '0:3', parts: [{ id: '0:4', style: { position: 'absolute', 'z-index': '-1' } }, { id: '0:4', style: {} }] },
  { op: 'applyStacking', id: '0:3', parts: [] }
])
script([
  frame(PAGE, { ...FILLED, layoutMode: 'NONE' }, 'GROUP'),
  frame('0:3', {}, 'RECTANGLE'),
  frame('0:3', {}, 'TEXT'),
  { op: 'applyStacking', id: '0:3', style: { opacity: '0.4' }, parts: [{ id: '0:4', style: { position: 'absolute', 'z-index': '-1' } }, { id: '0:5', style: {} }] },
  { op: 'getNode', id: '0:3' }
])
// Op argument errors.
script([
  frame(PAGE, FILLED),
  frame('0:3', {}),
  { op: 'applyStacking' },
  { op: 'applyStacking', id: 'gone', parts: [] },
  { op: 'applyStacking', id: '0:3' },
  { op: 'applyStacking', id: '0:3', parts: 'x' },
  { op: 'applyStacking', id: '0:3', parts: [5] },
  { op: 'applyStacking', id: '0:3', parts: [null] },
  { op: 'applyStacking', id: '0:3', parts: [[]] },
  { op: 'applyStacking', id: '0:3', parts: [{}] },
  { op: 'applyStacking', id: '0:3', parts: [{ id: 'gone' }] },
  { op: 'applyStacking', id: '0:3', parts: [{ id: '0:4', style: 'x' }] },
  { op: 'applyStacking', id: '0:3', parts: [{ id: '0:4', style: { position: 1 } }] },
  { op: 'applyStacking', id: '0:3', style: [], parts: [{ id: '0:4' }] },
  { op: 'applyStacking', id: '0:3', style: { opacity: 1 }, parts: [{ id: '0:4' }] },
  { op: 'applyStacking', id: '0:3', parts: [] },
  { op: 'applyStacking', id: '0:3', parts: [{ id: '0:4' }, { id: '0:4', style: { position: 'absolute', 'z-index': '-1' } }, { id: 'gone' }] },
  { op: 'getNode', id: '0:3' }
])
// Generated rounds.
const Z_VALUES = ['-3', '-1', '0', '1', '2', '5', 'auto', '', '1.5', 'x', '-0']
const POSITIONS = ['absolute', 'absolute', 'relative', 'fixed', 'static', '', 'sticky']
const PARENT_STYLES: Array<Record<string, string>> = [{}, {}, { opacity: '0.5' }, { position: 'fixed' }, { transform: 'scale(1)' }, { 'z-index': '2', position: 'relative' }, { isolation: 'isolate' }, { filter: 'blur(1px)' }, { 'mix-blend-mode': 'screen' }]
for (let round = 0; round < 260; round++) {
  const count = 1 + Math.floor(random() * 6)
  const kids: Kid[] = Array.from({ length: count }, () => {
    const style: Record<string, string> = {}
    if (chance(0.7)) style.position = pick(POSITIONS)
    if (chance(0.6)) style['z-index'] = pick(Z_VALUES)
    return { overrides: chance(0.5) ? ABS : {}, style }
  })
  const order = Array.from({ length: count }, (_, at) => at)
  if (chance(0.3)) order.reverse()
  const parts = chance(0.8) ? order : order.filter(() => chance(0.7))
  script(
    stackingScenario(
      {
        layoutMode: pick(['NONE', 'NONE', 'HORIZONTAL', 'VERTICAL', 'GRID']),
        width: pick([0, 100, 250.5]),
        height: pick([0, 40, 80]),
        fills: pick([[BLUE_FILL], [], [HIDDEN_FILL], [HIDDEN_FILL, BLUE_FILL]]),
        cornerRadius: pick([0, 4, 12]),
        independentCorners: chance(0.3),
        topLeftRadius: pick([0, 2]),
        bottomRightRadius: pick([0, 8])
      },
      kids,
      pick(PARENT_STYLES),
      parts
    )
  )
}

// ---- textCaseToCSS, layerKind, collectionVariables: every branch (added by lane D2) ----
// textCaseToCSS (export/text.ts:103 UPPER, :104 LOWER, :105 TITLE, :106 anything else), also as a
// text layer's own `textCase`.
script(
  ['UPPER', 'LOWER', 'TITLE', 'ORIGINAL', 'SMALL_CAPS', 'SMALL_CAPS_FORCED', 'upper', 'Lower', ' TITLE', 'TITLE ', '', 0, 1, true, false, [], ['UPPER'], {}, { $undefined: true }, { $num: 'NaN' }].map(
    (value) => ({ op: 'textCaseToCSS', value })
  )
)
script([
  frame(PAGE, { textCase: 'UPPER' }, 'TEXT'),
  frame(PAGE, { textCase: 'LOWER' }, 'TEXT'),
  frame(PAGE, { textCase: 'TITLE' }, 'TEXT'),
  frame(PAGE, { textCase: 'ORIGINAL' }, 'TEXT'),
  frame(PAGE, {}, 'TEXT'),
  { op: 'getNode', id: '0:3' },
  { op: 'textCaseToCSS', value: 'UPPER' },
  { op: 'textCaseToCSS', value: 'TITLE' }
])
// layerKind (behaviours/states/layers.ts:44 no node, :46-:49 an instance and its owner or none,
// :50-:51 an icon or none), over every shape of component chain.
const ICONS: Array<unknown> = [
  { name: 'mdi:cat' },
  { name: 'lucide:arrow-right', glyph: 'abc' },
  { name: 'material-symbols:home', options: { wght: 400, FILL: 'x' } },
  { name: 'sf:house.fill' },
  { name: 'Bad Name' },
  { name: '' },
  { name: 5 },
  { nope: 1 },
  { name: 'mdi:cat', glyph: 3 },
  { name: 'mdi:cat', options: [] },
  { name: 'mdi:cat', extra: true },
  'not json',
  '[]',
  'null',
  '""'
]
script([
  frame(PAGE, { name: 'Set' }, 'COMPONENT_SET'),
  frame('0:3', { name: 'A' }, 'COMPONENT'),
  frame('0:3', { name: 'B' }, 'COMPONENT'),
  frame(PAGE, { name: 'Alone' }, 'COMPONENT'),
  frame(PAGE, { name: 'Frame' }),
  { op: 'createInstance', componentId: '0:4', parent: PAGE },
  { op: 'createInstance', componentId: '0:5', parent: PAGE },
  { op: 'createInstance', componentId: '0:6', parent: PAGE },
  // Instances of an instance, a frame, a set, a missing layer and nothing.
  frame(PAGE, { componentId: '0:8' }, 'INSTANCE'),
  frame(PAGE, { componentId: '0:7' }, 'INSTANCE'),
  frame(PAGE, { componentId: '0:3' }, 'INSTANCE'),
  frame(PAGE, { componentId: 'gone' }, 'INSTANCE'),
  frame(PAGE, { componentId: null }, 'INSTANCE'),
  ...[3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, PAGE, '0:1', 'gone', ''].map((id) => ({ op: 'layerKind', id: typeof id === 'number' ? `0:${id}` : id })),
  { op: 'updateNode', id: '0:9', changes: { componentId: '0:4' } },
  { op: 'layerKind', id: '0:9' },
  { op: 'updateNode', id: '0:9', changes: { componentId: '0:7' } },
  { op: 'layerKind', id: '0:9' },
  { op: 'updateNode', id: '0:9', changes: { componentId: '0:9' } },
  { op: 'layerKind', id: '0:9' },
  { op: 'updateNode', id: '0:9', changes: { componentId: '0:10' } },
  { op: 'updateNode', id: '0:10', changes: { componentId: '0:9' } },
  { op: 'layerKind', id: '0:9' },
  { op: 'layerKind', id: '0:10' },
  { op: 'updateNode', id: '0:10', changes: { componentId: '0:6' } },
  { op: 'layerKind', id: '0:10' },
  { op: 'updateNode', id: '0:10', changes: { componentId: '0:3' } },
  { op: 'layerKind', id: '0:10' },
  { op: 'updateNode', id: '0:10', changes: { componentId: '' } },
  { op: 'layerKind', id: '0:10' },
  { op: 'deleteNode', id: '0:4' },
  { op: 'layerKind', id: '0:8' },
  { op: 'layerKind', id: '0:11' },
  { op: 'layerKind', id: '0:4' },
  { op: 'layerKind', id: null },
  { op: 'layerKind', id: undefined },
  { op: 'layerKind', id: 3 },
  { op: 'layerKind', id: true },
  { op: 'layerKind', id: [] }
])
for (const [at, icon] of ICONS.entries()) {
  script([
    frame(PAGE, { name: 'Icon', pluginData: [store('icon', icon)] }),
    frame(PAGE, { name: 'Text icon', pluginData: [store('icon', icon)] }, 'TEXT'),
    frame(PAGE, { name: 'Comp', pluginData: [store('icon', icon)] }, 'COMPONENT'),
    { op: 'createInstance', componentId: '0:5', parent: PAGE },
    { op: 'updateNode', id: '0:6', changes: { pluginData: [store('icon', icon)] } },
    { op: 'layerKind', id: '0:3' },
    { op: 'layerKind', id: '0:4' },
    { op: 'layerKind', id: '0:5' },
    { op: 'layerKind', id: '0:6' },
    ...(at % 2 === 0 ? [{ op: 'updateNode', id: '0:3', changes: { pluginData: [] } }, { op: 'layerKind', id: '0:3' }] : [])
  ])
}
script([
  frame(PAGE, { name: 'Icon', pluginData: [{ pluginId: 'other', key: 'icon', value: '{"name":"mdi:cat"}' }] }),
  frame(PAGE, { name: 'Icon', pluginData: [{ pluginId: 'pairdraw', key: 'icon-other', value: '{"name":"mdi:cat"}' }] }),
  { op: 'layerKind', id: '0:3' },
  { op: 'layerKind', id: '0:4' }
])
// collectionVariables (tokens/names.ts:11-15): no collection, an empty one, a deleted one (:13),
// a variable id with no variable (:14, dropped by `compact`), deleted variables, several collections.
const color = (id: string, collectionId: string, extra: Record<string, unknown> = {}) => ({
  op: 'addVariable',
  variable: { id, name: id, type: 'COLOR', collectionId, valuesByMode: { m1: RED }, description: '', hiddenFromPublishing: false, ...extra }
})
const collection = (id: string, variableIds: string[], extra: Record<string, unknown> = {}) => ({
  op: 'addCollection',
  collection: { id, name: id, modes: [{ modeId: 'm1', name: 'Mode 1' }], defaultModeId: 'm1', variableIds, ...extra }
})
script([
  { op: 'collectionVariables' },
  collection('c1', []),
  { op: 'collectionVariables' },
  collection('c2', ['v1', 'ghost', 'v2', 'v1']),
  color('v1', 'c2'),
  color('v2', 'c2'),
  { op: 'collectionVariables' },
  collection('c3', ['v3', 'v4'], { deleted: true }),
  color('v3', 'c3'),
  color('v4', 'c3', { deleted: true }),
  { op: 'collectionVariables' },
  collection('c4', ['v5', 'v6']),
  color('v5', 'c4'),
  color('v6', 'c4', { deleted: true }),
  { op: 'collectionVariables' },
  collection('c2', ['v2']),
  { op: 'collectionVariables' },
  { op: 'removeVariable', id: 'v2' },
  { op: 'collectionVariables' },
  { op: 'removeCollection', id: 'c2' },
  { op: 'removeCollection', id: 'gone' },
  { op: 'collectionVariables' },
  { op: 'variablesState' }
])
script([
  { op: 'createCollection', name: 'Brand' },
  { op: 'createCollection', name: '' },
  { op: 'createVariable', name: 'a', type: 'COLOR', collectionId: '0:3' },
  { op: 'createVariable', name: 'b', type: 'FLOAT', collectionId: '0:3' },
  { op: 'createVariable', name: 'c', type: 'BOOLEAN', collectionId: '0:3' },
  { op: 'createVariable', name: 'd', type: 'STRING', collectionId: '0:5' },
  { op: 'createVariable', name: 'e', type: 'FLOAT', collectionId: 'gone' },
  { op: 'createVariable', name: 'f', type: 'NOPE', collectionId: '0:3' },
  { op: 'createVariable', name: 'g', type: 'FLOAT', collectionId: '0:3', value: 'x' },
  { op: 'collectionVariables' },
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  { op: 'collectionVariables' },
  { op: 'updateVariable', id: '0:7', mutator: 'markDeleted' },
  { op: 'collectionVariables' },
  { op: 'updateVariableCollection', id: '0:3', mutator: 'rename', name: 'Renamed' },
  { op: 'collectionVariables' },
  { op: 'removeVariable', id: '0:6' },
  { op: 'removeVariable', id: 'gone' },
  { op: 'collectionVariables' },
  { op: 'removeCollection', id: '0:5' },
  { op: 'collectionVariables' },
  { op: 'removeCollection', id: '0:3' },
  { op: 'collectionVariables' },
  { op: 'variablesState' }
])

// ---- references (export/components/references.ts): referenceValues, placementOnly, referencedLayers ----
const element = (key: string, kind: string | undefined, extra: Record<string, unknown> = {}) => ({
  type: 'element',
  key,
  ...(kind === undefined ? {} : { kind }),
  ...extra
})
const textNode = (text: string) => ({ type: 'text', text })
const PLACEMENT_STYLES: Array<Record<string, string>> = [
  {},
  { position: 'absolute', top: '1px', color: 'red' },
  { display: 'none', width: '10px', background: 'x' },
  { display: 'revert', 'min-width': '1px', 'max-height': '2px', 'z-index': '3' },
  { display: 'block', margin: '0', 'margin-top': '2px', 'margin-': '1px', padding: '4px' },
  { flex: '1', 'flex-grow': '1', 'flex-shrink': '0', 'flex-basis': '5px', 'flex-direction': 'row', 'flex-x': '1' },
  { 'align-self': 'center', 'justify-self': 'end', order: '2', 'align-items': 'center' },
  { 'grid-area': 'a', 'grid-column': '1', 'grid-row': '2', 'grid-column-start': '1', 'grid-row-end': '3', 'grid-': '1', grid: 'x', 'grid-template-columns': '1fr' },
  { transform: 'none', 'transform-origin': '0 0', rotate: '1deg', translate: '1px', scale: '2', 'transform-style': 'flat' },
  { inset: '0', left: '1px', right: '1px', bottom: '1px', height: '1px', 'MARGIN-top': '1px', 'margin-\n': 'x', 'margin-a\nb': 'y', 'margin-é': 'z' },
  { '2': 'two', b: 'b', '1': 'one', position: 'relative' }
]
const refComponent = (extra: Record<string, unknown> = {}) => ({
  name: 'Btn',
  model: 'pressed',
  valueProp: false,
  args: {
    booleans: [
      ['Pressed', { name: 'pressed', on: 'On', off: 'Off' }],
      ['Disabled', { name: 'disabled', on: 'Yes', off: 'No' }]
    ],
    states: { property: 'State', disabled: 'Locked' }
  },
  props: [{ property: 'Size', name: 'size', default: 'M' }],
  texts: [{ id: 'label#t', name: 'label', default: 'Go' }],
  booleans: [{ id: 'flag#b', name: 'flag', default: false }],
  ...extra
})
// placementOnly: the placement filter, rules that become empty, labels kept, text children.
for (const base of PLACEMENT_STYLES) {
  script([
    {
      op: 'placementOnly',
      element: element('A', 'icon mdi:cat', {
        base,
        rules: [{ label: 'hover', style: base }, { label: 'empty', style: { color: 'red' } }, { style: PLACEMENT_STYLES[1] }, {}],
        children: [textNode('hi'), element('B', undefined, { base: PLACEMENT_STYLES[2] })]
      })
    }
  ])
}
script([
  { op: 'placementOnly', element: element('A', undefined) },
  { op: 'placementOnly', element: element('A', undefined, { base: null, rules: null, children: null }) },
  { op: 'placementOnly' },
  { op: 'placementOnly', element: 5 },
  { op: 'placementOnly', element: [] },
  { op: 'placementOnly', element: { type: 'text', text: 'x' } },
  { op: 'placementOnly', element: { type: 'element' } },
  { op: 'placementOnly', element: { type: 'element', key: 5 } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', kind: 5 } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', kind: null } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', base: 'x' } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', base: { color: 1 } } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', base: [] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', rules: {} } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', rules: [5] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', rules: [{ label: 5 }] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', rules: [{ style: 5 }] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', rules: [{ style: { a: 1 } }] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', children: {} } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', children: [5] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', children: [{ type: 'weird' }] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', children: [{ type: 'text' }] } },
  { op: 'placementOnly', element: { type: 'element', key: 'a', children: [{ type: 'element' }] } }
])
// The graph the references read: a button set, and a card set whose variants use it.
interface RefIds {
  btnSet: string
  b0: string
  b1: string
  cardSet: string
  v0: string
  v1: string
  /** In V0: an unchanged button, a button with its own look, an icon, an icon edited, a plain icon, a group. */
  layers: Record<string, string>
  kinds: Record<string, string | undefined>
}
function refFixture(f: Fixture, spec: { mainValues?: Record<string, string>; assign?: Record<string, string>; second?: boolean } = {}): RefIds {
  const btnSet = f.create(PAGE, 'COMPONENT_SET', {
    name: 'Btn',
    componentPropertyDefinitions: [
      variantProperty('pressed', 'Pressed', ['On', 'Off'], 'Off'),
      variantProperty('disabled', 'Disabled', ['Yes', 'No'], 'No'),
      variantProperty('state', 'State', ['Rest', 'Locked'], 'Rest'),
      variantProperty('size', 'Size', ['S', 'M', 'L'], 'M'),
      { id: 'label#t', name: 'Label', type: 'TEXT', defaultValue: 'Go' },
      { id: 'flag#b', name: 'Flag', type: 'BOOLEAN', defaultValue: 'false' }
    ]
  })
  const b0 = f.create(btnSet, 'COMPONENT', {
    name: 'B0',
    fills: [BLUE_FILL],
    componentPropertyValues: spec.mainValues ?? { Pressed: 'On', Disabled: 'Yes', State: 'Locked', Size: 'L' }
  })
  const label = f.create(b0, 'TEXT', {
    name: 'Label',
    text: 'Go',
    componentPropertyReferences: [{ field: 'TEXT', propertyId: 'label#t' }]
  })
  void label
  const b1 = f.create(btnSet, 'COMPONENT', { name: 'B1', componentPropertyValues: { Pressed: 'Off', Size: 'M' } })
  const cardSet = f.create(PAGE, 'COMPONENT_SET', { name: 'Card' })
  const v0 = f.create(cardSet, 'COMPONENT', { name: 'V0' })
  const v1 = f.create(cardSet, 'COMPONENT', { name: 'V1' })
  const layers: Record<string, string> = {}
  const kinds: Record<string, string | undefined> = {}
  const place = (variant: string, name: string, make: () => string, kind: string | undefined, record = true) => {
    const id = make()
    if (record) {
      layers[`${variant === v0 ? 'v0' : 'v1'}:${name}`] = id
      kinds[`${name}`] = kind
    }
    return id
  }
  const instanceKind = `instance ${btnSet}`
  place(v0, 'Btn', () => f.instance(b0, v0).id, instanceKind)
  place(v0, 'Own', () => f.instance(b0, v0).id, instanceKind)
  f.ops.push({ op: 'updateNode', id: layers['v0:Own'], changes: { fills: [HIDDEN_FILL] } })
  place(v0, 'Other', () => f.instance(b1, v0).id, instanceKind)
  place(v0, 'Icon', () => f.create(v0, 'FRAME', { name: 'Icon', pluginData: [store('icon', { name: 'mdi:cat' })] }), 'icon mdi:cat')
  place(v0, 'Glyph', () => f.create(v0, 'FRAME', { name: 'Glyph', pluginData: [store('icon', { name: 'mdi:dog', glyph: 'stale' })] }), 'icon mdi:dog')
  place(v0, 'Opts', () => f.create(v0, 'FRAME', { name: 'Opts', pluginData: [store('icon', { name: 'material-symbols:home', options: { wght: 400 } })] }), 'icon material-symbols:home')
  place(v0, 'Plain', () => f.create(v0, 'FRAME', { name: 'Plain' }), undefined)
  const group = place(v0, 'Group', () => f.create(v0, 'FRAME', { name: 'Group' }), undefined)
  place(v0, 'Group/Inner', () => f.instance(b0, group).id, instanceKind)
  if (spec.second !== false) {
    place(v1, 'Btn', () => f.instance(b1, v1).id, instanceKind)
    place(v1, 'Icon', () => f.create(v1, 'FRAME', { name: 'Icon', pluginData: [store('icon', { name: 'lucide:x' })] }), 'icon lucide:x')
  }
  if (spec.assign) f.ops.push({ op: 'updateNode', id: layers['v0:Btn'], changes: { componentPropertyAssignments: spec.assign } })
  return { btnSet, b0, b1, cardSet, v0, v1, layers, kinds }
}
const MAIN_VALUES: Array<Record<string, string> | undefined> = [
  undefined,
  { Pressed: 'Off', Disabled: 'No', State: 'Rest', Size: 'M' },
  { Pressed: 'On' },
  { Disabled: 'Yes', Size: 'S' },
  { State: 'Locked', Size: 'M' },
  { Size: 'XL', Pressed: 'On', Disabled: 'Yes', State: 'Locked' },
  {}
]
const ASSIGNMENTS: Array<Record<string, string> | undefined> = [
  undefined,
  { 'label#t': 'Stop' },
  { 'label#t': 'Go' },
  { 'label#t': '' },
  { 'flag#b': 'true' },
  { 'flag#b': 'false' },
  { 'flag#b': 'maybe' },
  { 'label#t': 'Hello', 'flag#b': 'true' }
]
const COMPONENTS: Array<Record<string, unknown>> = [
  {},
  { model: null },
  { model: 'checked' },
  { model: 'disabled', valueProp: true },
  { valueProp: true },
  { valueProp: true, model: null },
  { args: { booleans: [] } },
  { args: { booleans: [], states: { property: 'State' } } },
  { args: { booleans: [], states: { property: 'State', disabled: '' } } },
  { args: { booleans: [], states: { property: 'State', disabled: 'Locked' } } },
  { args: { booleans: [['Pressed', { name: 'pressed', on: 'On', off: 'Off' }], ['Pressed', { name: 'down', on: 'Off', off: 'On' }]] } },
  { props: [], texts: [], booleans: [] },
  { props: [{ property: 'Size', name: 'size', default: 'L' }, { property: 'Missing', name: 'missing', default: '' }, { property: 'Pressed', name: 'pressed2', default: 'Off' }] },
  { texts: [{ id: 'label#t', name: 'label', default: 'Stop' }, { id: 'nope', name: 'nope', default: 'x' }] },
  { booleans: [{ id: 'flag#b', name: 'flag', default: true }, { id: 'none', name: 'none', default: false }] }
]
for (const [at, values] of MAIN_VALUES.entries()) {
  for (const [bt, assign] of ASSIGNMENTS.entries()) {
    const f = new Fixture()
    const ids = refFixture(f, { mainValues: values, assign })
    const instance = ids.layers['v0:Btn']
    script([
      ...f.ops,
      ...COMPONENTS.filter((_, ct) => (ct + at + bt) % 3 === 0).map((component) => ({ op: 'referenceValues', instance, component: refComponent(component) })),
      { op: 'referenceValues', instance: ids.layers['v0:Other'], component: refComponent() },
      { op: 'referenceValues', instance: ids.layers['v0:Plain'], component: refComponent() },
      { op: 'referenceValues', instance: ids.v0, component: refComponent({ valueProp: true }) },
      ...(bt === 0 && at === 0
        ? [
            { op: 'referenceValues', instance: 'gone', component: refComponent() },
            { op: 'referenceValues', component: refComponent() },
            { op: 'referenceValues', instance },
            { op: 'referenceValues', instance, component: null },
            { op: 'referenceValues', instance, component: [] },
            { op: 'referenceValues', instance, component: {} },
            { op: 'referenceValues', instance, component: refComponent({ name: 5 }) },
            { op: 'referenceValues', instance, component: refComponent({ model: 5 }) },
            { op: 'referenceValues', instance, component: refComponent({ model: undefined }) },
            { op: 'referenceValues', instance, component: refComponent({ valueProp: 'yes' }) },
            { op: 'referenceValues', instance, component: refComponent({ args: null }) },
            { op: 'referenceValues', instance, component: refComponent({ args: {} }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: {} } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [5] } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [['a']] } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [[1, {}]] } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [['a', 5]] } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [['a', { name: 'a' }]] } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [['a', { name: 'a', on: 'x' }]] } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [], states: 5 } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [], states: {} } }) },
            { op: 'referenceValues', instance, component: refComponent({ args: { booleans: [], states: { property: 'S', disabled: 1 } } }) },
            { op: 'referenceValues', instance, component: refComponent({ props: 5 }) },
            { op: 'referenceValues', instance, component: refComponent({ props: [5] }) },
            { op: 'referenceValues', instance, component: refComponent({ props: [{ name: 'a' }] }) },
            { op: 'referenceValues', instance, component: refComponent({ props: [{ name: 'a', property: 'b' }] }) },
            { op: 'referenceValues', instance, component: refComponent({ texts: 5 }) },
            { op: 'referenceValues', instance, component: refComponent({ texts: [5] }) },
            { op: 'referenceValues', instance, component: refComponent({ texts: [{ name: 'a', id: 'b' }] }) },
            { op: 'referenceValues', instance, component: refComponent({ booleans: 5 }) },
            { op: 'referenceValues', instance, component: refComponent({ booleans: [5] }) },
            { op: 'referenceValues', instance, component: refComponent({ booleans: [{ name: 'a', id: 'b', default: 'no' }] }) }
          ]
        : [])
    ])
  }
}
// referencedLayers: every kind of layer a set's markup can use, in both variants.
function refTree(ids: RefIds, overrides: Record<string, unknown> = {}) {
  const k = ids.kinds
  return element('', undefined, {
    base: { display: 'flex' },
    children: [
      element('Btn', k.Btn, { base: { position: 'absolute', color: 'red' }, rules: [{ label: 'hover', style: { top: '1px', color: 'blue' } }, { label: 'paint', style: { color: 'green' } }], children: [textNode('Go'), element('Btn/Label', undefined, { base: { color: 'x' } })] }),
      element('Own', k.Own, { children: [element('Own/Label', undefined)] }),
      element('Other', k.Other, { children: [element('Other/Label', undefined)] }),
      element('Icon', k.Icon, { base: { width: '1px', fill: 'red' }, children: [element('Icon/Path', undefined)] }),
      element('Glyph', k.Glyph, { children: [element('Glyph/Path', undefined)] }),
      element('Opts', k.Opts, { children: [element('Opts/Path', undefined)] }),
      element('Plain', undefined, { children: [element('Plain/Inner', undefined)] }),
      element('Group', undefined, { children: [textNode('x'), element('Group/Inner', k['Group/Inner'], { base: { margin: '1px' }, children: [element('Group/Inner/Label', undefined)] })] }),
      textNode('trailing')
    ],
    ...overrides
  })
}
const refModels = (ids: RefIds, models: Record<string, unknown> = {}) => ({ [ids.btnSet]: refComponent(), ...models })
for (let round = 0; round < 90; round++) {
  const f = new Fixture()
  const ids = refFixture(f, {
    mainValues: pick(MAIN_VALUES),
    assign: pick(ASSIGNMENTS),
    second: chance(0.8)
  })
  if (chance(0.3)) f.ops.push({ op: 'updateNode', id: ids.layers['v0:Btn'], changes: { fills: [HIDDEN_FILL] } })
  if (chance(0.3)) f.ops.push({ op: 'updateNode', id: ids.layers['v0:Icon'], changes: { width: 10, height: 12 } })
  if (chance(0.3)) f.ops.push({ op: 'updateNode', id: ids.layers['v0:Glyph'], changes: { name: 'renamed' } })
  if (chance(0.3)) f.ops.push({ op: 'deleteNode', id: ids.layers['v0:Other'] })
  const variants = pick([[ids.v0, ids.v1], [ids.v1, ids.v0], [ids.v0], [ids.v1], [], [ids.v0, 'gone'], ['gone', ids.v1], [ids.btnSet]])
  const component = pick(COMPONENTS)
  const taken = pick([[], [], ['Btn'], ['Icon', 'Group'], ['Plain/Inner'], ['', 'Own'], ['Group/Inner']])
  script([
    ...f.ops,
    { op: 'referencedLayers', root: refTree(ids), variants, references: refModels(ids, chance(0.5) ? { [ids.btnSet]: refComponent(component) } : {}), taken },
    { op: 'referencedLayers', root: refTree(ids), variants, references: {}, ...(chance(0.5) ? { taken } : {}) },
    { op: 'referencedLayers', root: refTree(ids), variants: [ids.v0, ids.v1], references: { [ids.cardSet]: refComponent({ name: 'Card' }) } },
    { op: 'getNode', id: ids.layers['v0:Btn'] }
  ])
}
{
  const f = new Fixture()
  const ids = refFixture(f)
  const root = refTree(ids)
  const call = (extra: Record<string, unknown>) => ({ op: 'referencedLayers', root, variants: [ids.v0], references: refModels(ids), ...extra })
  script([
    ...f.ops,
    call({}),
    call({ root: element('', undefined) }),
    call({ root: element('', 'x', { children: [] }) }),
    call({ root: element('Btn', ids.kinds.Btn) }),
    call({ root: element('', undefined, { children: [element('Btn', undefined), element('Btn', 'instance gone')] }) }),
    call({ root: element('', undefined, { children: [element('a\0b', ids.kinds.Btn)] }) }),
    call({ root: element('', undefined, { children: [element('Btn\0text', ids.kinds.Btn, { children: [element('x', undefined)] })] }) }),
    call({ root: element('', undefined, { children: [element('Missing/Path', ids.kinds.Btn)] }) }),
    call({ root: element('', undefined, { children: [element('Btn', ids.kinds.Btn), element('Btn', ids.kinds.Btn)] }) }),
    call({ variants: [] }),
    call({ variants: [ids.v0, ids.v0] }),
    call({ variants: [ids.v1, ids.v0] }),
    call({ taken: [] }),
    call({ taken: ['Btn', 'Own', 'Other', 'Icon', 'Glyph', 'Opts', 'Group', 'Group/Inner'] }),
    call({ taken: null }),
    call({ references: {} }),
    call({ references: { [ids.btnSet]: refComponent({ name: 'A' }), [ids.btnSet + 'x']: refComponent() } }),
    call({ root: undefined }),
    call({ root: 5 }),
    call({ root: { type: 'element' } }),
    call({ variants: undefined }),
    call({ variants: 'x' }),
    call({ variants: [5] }),
    call({ references: undefined }),
    call({ references: [] }),
    call({ references: { a: 5 } }),
    call({ references: { a: {} } }),
    call({ taken: 'x' }),
    call({ taken: [5] }),
    { op: 'referencedLayers' }
  ])
}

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


// ---- backgroundPaint: the color, gradients, tiles and pictures a background declares ----
const PNG =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='
script([{ op: 'backgroundPaint', style: { 'background-color': '#ff0000' }, width: 100, height: 50 }])
script([{ op: 'backgroundPaint', style: {}, width: 100, height: 50 }])
script([
  {
    op: 'backgroundPaint',
    style: { 'background-image': 'linear-gradient(90deg, #ff0000 0%, #0000ff 100%)' },
    width: 100,
    height: 50
  }
])
script([
  {
    op: 'backgroundPaint',
    style: {
      'background-color': 'rgba(0, 255, 0, 0.5)',
      'background-image': 'linear-gradient(90deg, #ff0000 0%, #0000ff 100%)'
    },
    width: 120.5,
    height: 33.25
  }
])
script([
  {
    op: 'backgroundPaint',
    style: {
      'background-image': `url(data:image/png;base64,${PNG})`,
      'background-repeat': 'no-repeat',
      'background-position': 'center',
      'background-size': '20px 10px'
    },
    width: 100,
    height: 50
  }
])
script([
  {
    op: 'backgroundPaint',
    style: {
      'background-color': '#123456',
      'background-image': `url(data:image/png;base64,${PNG}), linear-gradient(180deg, #fff 0%, #000 100%)`,
      'background-repeat': 'repeat, no-repeat',
      'background-size': 'auto, 10px 10px'
    },
    width: 80,
    height: 40
  }
])
script([{ op: 'backgroundPaint', style: { 'background-color': 'not-a-color' }, width: 10, height: 10 }])
script([{ op: 'backgroundPaint', style: { 'background-color': '#fff' }, width: '100', height: 10 }])
script([{ op: 'backgroundPaint', style: { 'background-color': '#fff' }, width: 100 }])
script([{ op: 'backgroundPaint', style: null, width: 10, height: 10 }])

// ---- component export helpers (BUTTON_RESET, INPUT_RESET, inputValue, isGroup, slotProps) ----
script([{ op: 'buttonReset' }, { op: 'inputReset' }])
script([
  { op: 'inputValue', kind: 'textField' },
  { op: 'inputValue', kind: 'textarea' },
  { op: 'inputValue', kind: 'numberField' },
  { op: 'inputValue', kind: 'button' },
  { op: 'inputValue', kind: '' },
  { op: 'inputValue', kind: 7 }
])
script([
  { op: 'isGroup', kind: 'radioGroup' },
  { op: 'isGroup', kind: 'toggleGroup' },
  { op: 'isGroup', kind: 'accordion' },
  { op: 'isGroup', kind: 'tabs' },
  { op: 'isGroup', kind: 'toString' },
  { op: 'isGroup', kind: null }
])
script([
  frame(PAGE, {
    name: 'Card',
    componentPropertyDefinitions: [
      { id: 'slot:1', name: 'Header Slot', type: 'SLOT', defaultValue: '' },
      { id: 'slot:2', name: '123', type: 'SLOT', defaultValue: '' },
      { id: 'slot:3', name: 'Unused Slot', type: 'SLOT', defaultValue: '' },
      { id: 'slot:4', name: 'Header Slot', type: 'SLOT', defaultValue: '' },
      { id: 'txt:1', name: 'Title', type: 'TEXT', defaultValue: 'Hi' }
    ]
  }, 'COMPONENT'),
  frame('0:3', {
    name: 'Head',
    componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot:1' }]
  }),
  frame('0:3', {
    name: 'Body',
    componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot:2' }]
  }),
  frame('0:3', {
    name: 'Thumb',
    componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot:4' }]
  }),
  {
    op: 'slotProps',
    id: '0:3',
    elements: ['0\0Head', '1\0Body', '2\0Thumb', '99\0Missing'],
    taken: ['headerSlot'],
    parts: ['2\0Thumb']
  },
  {
    op: 'slotProps',
    id: '0:3',
    elements: ['0', '1', '2'],
    taken: [],
    parts: []
  },
  { op: 'slotProps', id: '0:3', elements: 'bad' },
  { op: 'slotProps', id: '0:3', elements: [], taken: [1] },
  { op: 'applyStacking', id: '0:2', style: {}, parts: [5] }
])

process.stdout.write(`${rows.join('\n')}\n`)
