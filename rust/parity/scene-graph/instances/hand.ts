/**
 * Hand-written S4 driver scripts: every instance member and helper op, with its error paths
 * (missing arguments, unknown ids, refused components, cycles, bad scales, listeners that throw,
 * the members left unported).
 */
type Op = Record<string, unknown>

const RED = { r: 1, g: 0, b: 0, a: 1 }
const fill = (color: object, opacity = 1) => ({ type: 'SOLID', color, opacity, visible: true })
const map = (entries: Array<[string, unknown]>) => ({ $map: entries })
const state = (self: Array<[string, unknown]>, descendants: Array<[string, Array<[string, unknown]>]>) => ({
  self: map(self),
  descendants: map(descendants.map(([id, fields]) => [id, map(fields)]))
})

/**
 * Component 0:3 "Button" (rectangle 0:4 "bg", text 0:5 "label", frame 0:6 "icon box" holding
 * ellipse 0:7 "dot"), and its instance 0:8 on the page (copies 0:9 to 0:12).
 */
export const SETUP: Op[] = [
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:2',
    overrides: { name: 'Button', width: 100, height: 40, fills: [fill(RED)], cornerRadius: 4 }
  },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'bg', width: 100, height: 40 } },
  { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { name: 'label', text: 'Go', x: 10, y: 10 } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: 'icon box', x: 70, width: 20, height: 20 } },
  { op: 'createNode', type: 'ELLIPSE', parent: '0:6', overrides: { name: 'dot', width: 8, height: 8 } },
  { op: 'createInstance', componentId: '0:3', parent: '0:2', overrides: { x: 200 } }
]

/** Component 0:13 "Card" holding an instance 0:14 of Button (copies 0:15 to 0:18) and a frame
 * 0:19; instance 0:20 of Card on the page (copies 0:21 to 0:26). */
const NESTED: Op[] = [
  ...SETUP,
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Card', width: 300, height: 200 } },
  { op: 'createInstance', componentId: '0:3', parent: '0:13' },
  { op: 'createNode', type: 'FRAME', parent: '0:13', overrides: { name: 'body', y: 50 } },
  { op: 'createInstance', componentId: '0:13', parent: '0:2', overrides: { x: 500 } }
]

const s = (name: string, ops: Op[]) => ({ name, ops: [...SETUP, ...ops] })
const n = (name: string, ops: Op[]) => ({ name, ops: [...NESTED, ...ops] })

const READERS = (id: string): Op[] => [
  { op: 'getMainComponent', id },
  { op: 'instanceMainComponent', id },
  { op: 'owningInstance', id },
  { op: 'takesOwnSize', id },
  { op: 'assignmentOverrideOwner', id },
  { op: 'takeAssignmentOverrideState', id },
  { op: 'replacedComponentLayerId', id },
  { op: 'isReplacedLayer', id },
  { op: 'showsReplacedLayer', id },
  { op: 'isInShownReplacedLayer', id },
  { op: 'hasInstanceOverride', id, field: 'fills' },
  { op: 'walkInstanceSources', id }
]

export const HAND_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  { name: 'setup only', ops: SETUP },
  s('basic readers', [
    { op: 'getInstances', componentId: '0:3' },
    { op: 'getInstances', componentId: '0:4' },
    { op: 'getInstances', componentId: 'nope' },
    ...READERS('0:8'),
    ...READERS('0:9'),
    ...READERS('0:12'),
    ...READERS('0:3'),
    { op: 'getMainComponent', id: 'nope' },
    { op: 'isInShownReplacedLayer', id: 'nope' },
    { op: 'copyInstanceComponentProps', id: '0:3' },
    { op: 'copyInstanceComponentProps', id: '0:9' },
    { op: 'copiedComponentLayerId', instanceId: '0:8', id: '0:9' },
    { op: 'copiedComponentLayerId', instanceId: '0:8', id: '0:8' },
    { op: 'copiedComponentLayerId', instanceId: '0:3', id: '0:4' }
  ]),
  s('reader argument errors', [
    { op: 'getMainComponent' },
    { op: 'getInstances', componentId: 7 },
    { op: 'instanceMainComponent', id: 'nope' },
    { op: 'owningInstance', id: 'nope' },
    { op: 'takesOwnSize', id: 'nope' },
    { op: 'replacedComponentLayerId', id: 'nope' },
    { op: 'isReplacedLayer', id: 'nope' },
    { op: 'showsReplacedLayer', id: 'nope' },
    { op: 'walkInstanceSources', id: 'nope' },
    { op: 'walkInstanceSources', id: '0:8', strict: 'yes' },
    { op: 'walkInstanceSources', id: '0:8', stop: 3 },
    { op: 'copyInstanceComponentProps', id: 'nope' },
    { op: 'copiedComponentLayerId', instanceId: 'nope', id: '0:9' },
    { op: 'copiedComponentLayerId', instanceId: '0:8', id: 'nope' },
    { op: 'hasInstanceOverride', id: '0:9' },
    { op: 'cycleSafeParent', parent: '0:3', ids: 'x' },
    { op: 'replacedLayerMatch', id: '0:9', ids: [1] }
  ]),
  s('create errors', [
    { op: 'createInstance', componentId: 'nope', parent: '0:2' },
    { op: 'createInstance', componentId: '0:4', parent: '0:2' },
    { op: 'createInstance', componentId: '0:3', parent: 'nope' },
    { op: 'createInstance', componentId: '0:3', parent: '0:3' },
    { op: 'createInstance', componentId: '0:3', parent: '0:6' },
    { op: 'createInstance', componentId: '0:3', parent: '0:8' },
    { op: 'createInstance', componentId: '0:3' },
    { op: 'createInstance', parent: '0:2' },
    { op: 'createInstance', componentId: '0:3', parent: '0:2', overrides: 4 },
    { op: 'createInstance', componentId: '0:3', parent: '0:2', overrides: { width: 'wide' } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2', overrides: { bogus: 1 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2', overrides: { componentId: '0:4', name: 'Own', fills: [] } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2', overrides: null },
    { op: 'getInstances', componentId: '0:3' },
    { op: 'getInstances', componentId: '0:4' }
  ]),
  s('slice parent', [
    { op: 'createNode', type: 'SLICE', parent: '0:2' },
    { op: 'createInstance', componentId: '0:3', parent: '0:13' }
  ]),
  s('component set naming', [
    { op: 'createNode', type: 'COMPONENT_SET', parent: '0:2', overrides: { name: 'Toggle' } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:13', overrides: { name: 'State=On' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:14', overrides: { name: 'knob' } },
    { op: 'createInstance', componentId: '0:14', parent: '0:2' },
    { op: 'createInstance', componentId: '0:14', parent: '0:13' },
    { op: 'cycleSafeParent', parent: '0:14', ids: ['0:14'] },
    { op: 'cycleSafeParent', parent: '0:15', ids: ['0:14'] },
    { op: 'cycleSafeParent', parent: '0:13', ids: ['0:3', '0:14'] },
    { op: 'cycleSafeParent', parent: 'nope', ids: [] },
    { op: 'updateNode', id: '0:13', changes: { name: 'Switch' } },
    { op: 'createInstance', componentId: '0:14', parent: '0:2', overrides: { name: 'Mine' } }
  ]),
  s('cycles', [
    { op: 'createsComponentCycle', id: '0:3', parent: '0:3' },
    { op: 'createsComponentCycle', id: '0:3', parent: '0:6' },
    { op: 'createsComponentCycle', id: '0:8', parent: '0:6' },
    { op: 'createsComponentCycle', id: '0:4', parent: '0:2' },
    { op: 'createsComponentCycle', id: '0:3', parent: '0:9' },
    { op: 'createsComponentCycle', id: 'nope', parent: '0:3' },
    { op: 'canCreateInstance', componentId: '0:3', parent: '0:2' },
    { op: 'canCreateInstance', componentId: '0:3', parent: '0:7' },
    { op: 'canCreateInstance', componentId: '0:4', parent: '0:2' },
    { op: 'canCreateInstance', componentId: 'nope', parent: '0:2' },
    { op: 'canCreateInstance', componentId: '0:3' },
    { op: 'cycleSafeParent', parent: '0:7', ids: ['0:3'] },
    { op: 'cycleSafeParent', parent: '0:7', ids: ['0:8'] },
    { op: 'cycleSafeParent', parent: '0:9', ids: ['0:4'] },
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Outer' } },
    { op: 'createInstance', componentId: '0:13', parent: '0:3' },
    { op: 'createInstance', componentId: '0:3', parent: '0:13' },
    { op: 'createsComponentCycle', id: '0:13', parent: '0:6' },
    { op: 'canCreateInstance', componentId: '0:13', parent: '0:7' }
  ]),
  n('nested readers', [
    { op: 'getInstances', componentId: '0:3' },
    { op: 'getInstances', componentId: '0:13' },
    ...READERS('0:20'),
    ...READERS('0:21'),
    ...READERS('0:22'),
    ...READERS('0:14'),
    ...READERS('0:15'),
    { op: 'walkInstanceSources', id: '0:20', stop: '0:14' },
    { op: 'walkInstanceSources', id: '0:20', strict: true },
    { op: 'copiedComponentLayerId', instanceId: '0:20', id: '0:21' },
    { op: 'createsComponentCycle', id: '0:13', parent: '0:15' },
    { op: 'cycleSafeParent', parent: '0:15', ids: ['0:13'] }
  ]),
  n('detach nested', [
    {
      op: 'updateNode',
      id: '0:20',
      changes: {
        instanceOverrides: state(
          [['name', true]],
          [
            ['0:21', [['componentId', '0:3'], ['fills', true], ['sourceComponentId', '0:14']]],
            ['0:22', [['text', true]]],
            ['0:26', [['visible', true]]]
          ]
        )
      }
    },
    {
      op: 'updateNode',
      id: '0:21',
      changes: { instanceOverrides: state([['opacity', 1]], [['0:22', [['characters', 'x']]], ['0:99', [['x', 1]]]]) }
    },
    { op: 'detachInstance', id: '0:20' },
    ...READERS('0:20'),
    ...READERS('0:21'),
    { op: 'getInstances', componentId: '0:13' },
    { op: 'detachInstance', id: '0:20' },
    { op: 'detachInstance', id: '0:4' },
    { op: 'detachInstance', id: 'nope' },
    { op: 'detachInstance' }
  ]),
  s('detach simple', [
    { op: 'detachInstance', id: '0:8' },
    { op: 'getInstances', componentId: '0:3' },
    { op: 'getNode', id: '0:9' },
    { op: 'createInstance', componentId: '0:3', parent: '0:8' }
  ]),
  s('populate', [
    { op: 'createNodeWithId', id: 'k:1', type: 'INSTANCE', parent: '0:2', overrides: { componentId: '0:3' } },
    { op: 'populateInstanceChildren', id: 'k:1', componentId: '0:3' },
    { op: 'createNodeWithId', id: 'k:2', type: 'INSTANCE', parent: '0:2', overrides: { componentId: '0:3' } },
    { op: 'populateInstanceChildren', id: 'k:2', componentId: '0:3', mode: 'fig-import' },
    { op: 'populateInstanceChildren', id: 'k:2', componentId: '0:3', mode: 'shallow' },
    { op: 'populateInstanceChildren', id: '0:4', componentId: '0:3' },
    { op: 'populateInstanceChildren', id: 'k:1', componentId: 'nope' },
    { op: 'populateInstanceChildren', id: 'nope', componentId: '0:3' },
    { op: 'populateInstanceChildren', id: '0:8', componentId: '0:8' },
    { op: 'populateInstanceChildren', id: '0:8', componentId: '0:6' },
    { op: 'populateInstanceChildren', id: 'k:1' },
    { op: 'getInstances', componentId: '0:3' },
    ...READERS('k:1')
  ]),
  s('scaled components', [
    { op: 'updateNode', id: '0:3', changes: { componentScale: 2 } },
    { op: 'updateNode', id: '0:4', changes: { componentScale: 2, strokes: [{ ...fill(RED), weight: 2, align: 'CENTER', dashPattern: [2, 1] }] } },
    { op: 'updateNode', id: '0:5', changes: { fontSize: 20, letterSpacing: { unit: 'PIXELS', value: 1 }, lineHeight: { unit: 'PIXELS', value: 24 } } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { componentScale: 0.5 } },
    { op: 'createNodeWithId', id: 'k:1', type: 'INSTANCE', parent: '0:2', overrides: { componentId: '0:3', componentScale: 3 } },
    { op: 'populateInstanceChildren', id: 'k:1', componentId: '0:3' },
    { op: 'updateNode', id: '0:6', changes: { componentScale: 0 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'updateNode', id: '0:6', changes: { componentScale: { $num: 'NaN' } } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'updateNode', id: '0:6', changes: { componentScale: -1 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'updateNode', id: '0:6', changes: { componentScale: { $num: 'Infinity' } } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' }
  ]),
  n('assignment overrides', [
    { op: 'recordAssignmentOverride', id: '0:21', propertyId: 'label#1:2', value: 'Hi' },
    { op: 'recordAssignmentOverride', id: '0:21', propertyId: 'label#1:2', value: 'Again' },
    { op: 'recordAssignmentOverride', id: '0:21', propertyId: 'icon#3:4', value: '0:3' },
    { op: 'recordAssignmentOverride', id: '0:8', propertyId: 'x', value: 'y' },
    { op: 'recordAssignmentOverride', id: 'nope', propertyId: 'x', value: 'y' },
    { op: 'recordAssignmentOverride', id: '0:21', propertyId: 'x' },
    { op: 'takeAssignmentOverrideState', id: '0:21' },
    { op: 'takeAssignmentOverrideState', id: '0:8' },
    { op: 'hasInstanceOverride', id: '0:21', field: 'componentPropertyAssignments/label#1:2' },
    { op: 'hasInstanceOverride', id: '0:20', field: 'name' },
    { op: 'restoreAssignmentOverrideState', ownerId: '0:20', overrides: state([['x', 1]], [['0:21', [['y', { a: [1, 2] }]]]]) },
    { op: 'restoreAssignmentOverrideState', ownerId: '0:20', overrides: state([], []) },
    { op: 'restoreAssignmentOverrideState', ownerId: 'nope', overrides: state([], []) },
    { op: 'restoreAssignmentOverrideState', ownerId: '0:20' },
    { op: 'restoreAssignmentOverrideState', ownerId: '0:20', overrides: { self: 1 } },
    { op: 'restoreAssignmentOverrideState', ownerId: '0:20', overrides: { $undefined: true } },
    { op: 'restoreAssignmentOverrideState', overrides: state([], []) },
    { op: 'takeAssignmentOverrideState', id: '0:21' }
  ]),
  s('override readers', [
    {
      op: 'updateNode',
      id: '0:8',
      changes: {
        instanceOverrides: state(
          [['fills', true], ['componentId', '0:3']],
          [['0:9', [['sourceComponentId', '0:5'], ['visible', false]]], ['0:10', [['sourceComponentId', 7]]]]
        )
      }
    },
    { op: 'hasInstanceOverride', id: '0:8', field: 'fills' },
    { op: 'hasInstanceOverride', id: '0:9', field: 'visible' },
    { op: 'hasInstanceOverride', id: '0:12', field: 'visible' },
    { op: 'hasInstanceOverride', id: '0:4', field: 'visible' },
    { op: 'hasInstanceOverride', id: 'nope', field: 'visible' },
    { op: 'copiedComponentLayerId', instanceId: '0:8', id: '0:9' },
    { op: 'copiedComponentLayerId', instanceId: '0:8', id: '0:10' },
    { op: 'walkInstanceSources', id: '0:8' },
    { op: 'updateNode', id: '0:10', changes: { componentId: '0:4' } },
    { op: 'walkInstanceSources', id: '0:8' },
    { op: 'walkInstanceSources', id: '0:8', strict: true },
    { op: 'updateNode', id: '0:10', changes: { componentId: '' } },
    { op: 'walkInstanceSources', id: '0:8', strict: true },
    { op: 'replacedLayerMatch', id: '0:9', ids: ['0:4', '0:5'] },
    { op: 'replacedLayerMatch', id: '0:4', ids: ['0:9', '0:10'] },
    { op: 'replacedLayerMatch', id: 'nope', ids: ['nope'] },
    { op: 'replacedLayerMatch', id: '0:9', ids: [] }
  ]),
  s('replace layers', [
    { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { name: 'new bg', x: 7, y: 9 } },
    { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'wrapper', componentId: '0:6' } },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:14', overrides: { componentId: '0:7' } },
    { op: 'replaceInstanceLayer', id: '0:4', replacement: '0:13' },
    { op: 'replaceInstanceLayer', id: '0:9', replacement: '0:9' },
    { op: 'replaceInstanceLayer', id: '0:9', replacement: 'nope' },
    { op: 'replaceInstanceLayer', id: 'nope', replacement: '0:13' },
    { op: 'replaceInstanceLayer', id: '0:12', replacement: '0:8' },
    { op: 'replaceInstanceLayer', id: '0:9', replacement: '0:3' },
    { op: 'replaceInstanceLayer', id: '0:9', replacement: '0:13' },
    ...READERS('0:13'),
    { op: 'replacedLayerMatch', id: '0:13', ids: ['0:4', '0:5'] },
    { op: 'replaceInstanceLayer', id: '0:13', replacement: '0:14' },
    ...READERS('0:14'),
    ...READERS('0:15'),
    { op: 'replaceInstanceLayer', id: '0:12', replacement: '0:13' },
    { op: 'replaceInstanceLayer', id: '0:12', replacement: '0:13', extra: 1 },
    { op: 'replaceInstanceLayer', id: '0:11' },
    { op: 'getChildren', id: '0:8' }
  ]),
  n('replace in nested', [
    { op: 'createNode', type: 'TEXT', parent: '0:2', overrides: { name: 'swap', text: 'z' } },
    { op: 'replaceInstanceLayer', id: '0:22', replacement: '0:27' },
    { op: 'replaceInstanceLayer', id: '0:15', replacement: '0:27' },
    ...READERS('0:27'),
    { op: 'isInShownReplacedLayer', id: '0:27' },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:27' },
    { op: 'replaceInstanceLayer', id: '0:26', replacement: '0:3' },
    { op: 'replaceInstanceLayer', id: '0:26', replacement: '0:20' }
  ]),
  s('listeners and scopes', [
    { op: 'onNodeEvents', name: 'boom', events: ['created'], throws: 'created' },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'unsubscribe', name: 'boom' },
    { op: 'observeNodeChanges', name: 'obs', hooks: ['before'], throws: 'before' },
    { op: 'detachInstance', id: '0:8' },
    { op: 'unsubscribe', name: 'obs' },
    {
      op: 'withLayoutMutations',
      ops: [
        { op: 'createInstance', componentId: '0:3', parent: '0:2' },
        { op: 'detachInstance', id: '0:8' }
      ]
    },
    { op: 'applyComponentDerivedDuring', ops: [{ op: 'createInstance', componentId: '0:3', parent: '0:2' }] },
    { op: 'withBufferedEvents', ops: [{ op: 'createInstance', componentId: '0:3', parent: '0:2' }, { op: 'throw', message: 'stop' }] },
    { op: 'preserveSourceMetadataDuring', ops: [{ op: 'replaceInstanceLayer', id: '0:9', replacement: '0:4' }] },
    { op: 'applyImportedStateDuring', generator: 'imported', ops: [{ op: 'createInstance', componentId: '0:3', parent: '0:2' }] }
  ]),
  s('unported members', [
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'syncInstancesTogether', componentIds: ['0:3'] },
    { op: 'syncInstance', id: '0:8' },
    { op: 'swapInstanceComponent', id: '0:8', componentId: '0:3' },
    { op: 'syncInstances' },
    { op: 'withLayoutMutations', ops: [{ op: 'syncInstance', id: '0:8' }] },
    { op: 'addVariable', variable: {} },
    { op: 'hitTest', x: 0, y: 0 }
  ]),
  s('copies of instances', [
    { op: 'cloneTree', id: '0:8', parent: '0:2' },
    { op: 'cloneTree', id: '0:3', parent: '0:2' },
    { op: 'getInstances', componentId: '0:3' },
    { op: 'deleteNode', id: '0:8' },
    { op: 'getInstances', componentId: '0:3' },
    { op: 'updateNode', id: '0:3', changes: { type: 'FRAME' } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'getMainComponent', id: '0:13' }
  ]),
  s('rich component', [
    {
      op: 'updateNode',
      id: '0:4',
      changes: {
        effects: [{ type: 'DROP_SHADOW', color: RED, offset: { x: { $num: 'NaN' }, y: 2 }, radius: 4, spread: 0, visible: true, blendMode: 'NORMAL' }],
        boundVariables: { opacity: 'v:1' },
        variableModes: { 'c:1': 'm:1' },
        gridPosition: { column: 1, row: 2, columnSpan: 1, rowSpan: 1 },
        status: 'READY',
        layoutGrids: [],
        dashPattern: [1, 2],
        pluginData: [{ pluginId: 'p', key: 'k', value: 'v' }]
      }
    },
    { op: 'updateNode', id: '0:3', changes: { targetAspectRatio: { x: 2, y: 1 }, layoutMode: 'HORIZONTAL', itemSpacing: 4 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'copyInstanceComponentProps', id: '0:3' },
    { op: 'copyInstanceComponentProps', id: '0:4' },
    { op: 'populateInstanceChildren', id: '0:8', componentId: '0:3', mode: 'fig-import' }
  ])
]

/**
 * A component set 0:3 "Toggle" with variants 0:4 (State=On: slot frame 0:5 holding rectangle 0:6,
 * text 0:7 driven by a TEXT property, exposed nested instance k:8 of 0:9) and 0:8 (State=Off);
 * component 0:9 "Icon" with a key and library key; then instance 0:10 of 0:4 on the page, whose
 * copies are 0:11 (the slot frame), 0:12, 0:13 and 0:14.
 */
const SLOT_DEFINITION = {
  id: 'slot:content',
  name: 'Content',
  type: 'SLOT',
  defaultValue: '',
  preferredValues: ['0:9', 'icon-key'],
  slotSettings: {
    allowPreferredValuesOnly: true,
    displayEmptyByDefault: false,
    stretchChildOnInsert: false,
    minChildren: 1,
    maxChildren: 2
  }
}
const COMPONENTS: Op[] = [
  {
    op: 'createNode',
    type: 'COMPONENT_SET',
    parent: '0:2',
    overrides: {
      name: 'Toggle',
      componentPropertyDefinitions: [
        { id: 'state', name: 'State', type: 'VARIANT', defaultValue: 'Off', variantOptions: ['On', 'Off'] },
        { id: 'label#1:0', name: 'Label', type: 'TEXT', defaultValue: 'Go', description: 'shown' },
        SLOT_DEFINITION
      ]
    }
  },
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:3',
    overrides: { name: 'State=On', componentPropertyValues: { State: 'On' }, width: 80, height: 40 }
  },
  {
    op: 'createNode',
    type: 'FRAME',
    parent: '0:4',
    overrides: {
      name: 'Content',
      componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot:content' }]
    }
  },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:5', overrides: { name: 'filler' } },
  {
    op: 'createNode',
    type: 'TEXT',
    parent: '0:4',
    overrides: { name: 'label', text: 'Go', componentPropertyReferences: [{ field: 'TEXT', propertyId: 'label#1:0' }] }
  },
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:3',
    overrides: { name: 'State=Off', componentPropertyValues: { State: 'Off' }, y: 60 }
  },
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:2',
    overrides: {
      name: 'Icon',
      componentKey: 'icon-key',
      sourceLibraryKey: 'lib-key',
      componentPropertyDefinitions: [{ id: 'color', name: 'Color', type: 'BOOLEAN', defaultValue: 'true' }]
    }
  },
  { op: 'createNodeWithId', id: 'k:8', type: 'INSTANCE', parent: '0:4', overrides: { componentId: '0:9', isExposedInstance: true } },
  { op: 'createInstance', componentId: '0:4', parent: '0:2' }
]

const c = (name: string, ops: Op[]) => ({ name, ops: [...COMPONENTS, ...ops] })

const COMPONENT_READERS = (id: string): Op[] => [
  { op: 'componentPropertyOwners', id },
  { op: 'componentPropertyDefinitions', id },
  { op: 'exposedInstances', id },
  { op: 'instanceExposureIssue', id },
  { op: 'variantSetsAround', id },
  { op: 'variantInstanceFor', id, setId: '0:3' },
  { op: 'slotPropertyId', id },
  { op: 'ownsSlotContent', id },
  { op: 'ownsSlotContent', id, propertyId: 'slot:content' },
  { op: 'ownsSlotContent', id, propertyId: '' },
  { op: 'instanceSlotFrames', id },
  { op: 'slotOwner', id },
  { op: 'canCreateSlot', id },
  { op: 'findComponentPropertyTargets', id, propertyId: 'label#1:0' },
  { op: 'findComponentPropertyTarget', id, propertyId: 'slot:content' },
  { op: 'findComponentPropertyTarget', id, propertyId: 'none' }
]

export const COMPONENT_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  c('component readers', [
    { op: 'getChildren', id: '0:10' },
    ...['0:3', '0:4', '0:5', '0:6', '0:7', 'k:8', '0:9', '0:10', '0:11', '0:12', '0:13', '0:14'].flatMap(
      (id) => [{ op: 'propertyOwner', id }, ...COMPONENT_READERS(id)]
    ),
    { op: 'exposableInstances', componentId: '0:4' },
    { op: 'exposableInstances', componentId: '0:3' },
    { op: 'exposableInstances', componentId: 'nope' },
    { op: 'variantSetsAround', id: 'nope' },
    { op: 'variantInstanceFor', id: 'nope', setId: '0:3' }
  ]),
  c('resolve property values', [
    { op: 'resolveComponentPropertyValue', value: '0:9' },
    { op: 'resolveComponentPropertyValue', value: '0:3' },
    { op: 'resolveComponentPropertyValue', value: 'icon-key' },
    { op: 'resolveComponentPropertyValue', value: 'lib-key' },
    { op: 'resolveComponentPropertyValue', value: '0:5' },
    { op: 'resolveComponentPropertyValue', value: 'nope' },
    { op: 'resolveComponentPropertyValue', value: '' },
    { op: 'updateNode', id: '0:9', changes: { source: { id: 'src-1', editedFields: [], fig: {}, format: 'fig', orderKey: null } } },
    { op: 'resolveComponentPropertyValue', value: 'src-1' },
    { op: 'createNode', type: 'COMPONENT_SET', parent: '0:2' },
    { op: 'resolveComponentPropertyValue', value: '0:15' },
    { op: 'resolveComponentPropertyValue' }
  ]),
  c('slot limits', [
    { op: 'slotLimitViolations', ownerId: '0:3', propertyId: 'slot:content', content: [] },
    { op: 'slotLimitViolations', ownerId: '0:3', propertyId: 'slot:content', content: ['k:8'] },
    { op: 'slotLimitViolations', ownerId: '0:3', propertyId: 'slot:content', content: ['k:8', '0:6', '0:11'] },
    { op: 'nonPreferredLayers', ownerId: '0:3', propertyId: 'slot:content', content: ['k:8', '0:6', '0:11'] },
    { op: 'nonPreferredLayers', ownerId: '0:3', propertyId: 'state', content: ['0:6'] },
    { op: 'slotLimitViolations', ownerId: '0:3', propertyId: 'state', content: ['0:6'] },
    { op: 'slotLimitViolations', ownerId: '0:3', propertyId: 'nope', content: [] },
    { op: 'slotLimitViolations', ownerId: 'nope', propertyId: 'state', content: [] },
    { op: 'slotLimitViolations', ownerId: '0:3', propertyId: 'state', content: ['nope'] },
    { op: 'slotLimitViolations', ownerId: '0:3', propertyId: 'state' },
    { op: 'isPreferredComponent', componentId: '0:9', preferredValues: ['0:9'] },
    { op: 'isPreferredComponent', componentId: '0:9', preferredValues: ['lib-key'] },
    { op: 'isPreferredComponent', componentId: '0:9', preferredValues: ['icon-key'] },
    { op: 'isPreferredComponent', componentId: '0:9', preferredValues: [''] },
    { op: 'isPreferredComponent', componentId: '0:9' },
    { op: 'isPreferredComponent', componentId: 'nope', preferredValues: ['nope'] },
    { op: 'isPreferredComponent', preferredValues: ['0:9'] },
    { op: 'isPreferredComponent', componentId: '0:9', preferredValues: 'x' }
  ]),
  c('owned slot content', [
    { op: 'updateNode', id: '0:10', changes: { componentPropertyAssignments: { 'slot:content': '' } } },
    ...COMPONENT_READERS('0:11'),
    { op: 'getChildren', id: '0:11' },
    { op: 'updateNode', id: '0:10', changes: { componentPropertyAssignments: {} } },
    { op: 'ownsSlotContent', id: '0:11' }
  ]),
  c('exposure', [
    { op: 'updateNode', id: 'k:8', changes: { isExposedInstance: false } },
    { op: 'instanceExposureIssue', id: '0:10' },
    { op: 'instanceExposureIssue', id: 'k:8' },
    { op: 'updateNode', id: '0:9', changes: { componentPropertyDefinitions: [] } },
    { op: 'instanceExposureIssue', id: 'k:8' },
    { op: 'createInstance', componentId: '0:9', parent: '0:2' },
    { op: 'instanceExposureIssue', id: '0:15' },
    { op: 'createNode', type: 'FRAME', parent: '0:4' },
    { op: 'createInstance', componentId: '0:9', parent: '0:16' },
    { op: 'instanceExposureIssue', id: '0:17' },
    { op: 'exposableInstances', componentId: '0:4' }
  ]),
  c('variant order', [
    // 0:15 to 0:19: variants of 0:3 placed on ties, named so only collation orders them.
    { op: 'createNode', type: 'COMPONENT', parent: '0:3', overrides: { name: 'b', x: 0, y: -5 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:3', overrides: { name: 'B', x: 0, y: -5 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:3', overrides: { name: 'ä', x: 0, y: -5 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:3', overrides: { name: 'a10', x: 0, y: -5 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:3', overrides: { name: 'a9', x: -1, y: { $num: 'NaN' } } },
    { op: 'defaultVariant', id: '0:3' },
    { op: 'restingVariant', id: '0:3' },
    { op: 'compareCanvasPosition', a: '0:15', b: '0:16' },
    { op: 'compareCanvasPosition', a: '0:16', b: '0:15' },
    { op: 'compareCanvasPosition', a: '0:17', b: '0:18' },
    { op: 'compareCanvasPosition', a: '0:18', b: '0:15' },
    { op: 'compareCanvasPosition', a: '0:19', b: '0:15' },
    { op: 'compareCanvasPosition', a: '0:4', b: '0:8' },
    { op: 'compareCanvasPosition', a: '0:4', b: '0:4' },
    { op: 'compareCanvasPosition', a: '0:4', b: 'nope' },
    { op: 'variantDefaultValue', id: '0:3', name: 'State', defaultValue: 'Off', variantOptions: ['On', 'Off'] },
    { op: 'variantDefaultValue', id: '0:3', name: 'State', defaultValue: '' },
    { op: 'variantDefaultValue', id: '0:3', name: 'Missing', defaultValue: 'x', variantOptions: [] },
    { op: 'variantDefaultValue', id: '0:3', name: 'State' },
    { op: 'deleteNode', id: '0:18' },
    { op: 'deleteNode', id: '0:19' },
    { op: 'updateNode', id: '0:15', changes: { y: 100 } },
    { op: 'updateNode', id: '0:16', changes: { y: 100 } },
    { op: 'updateNode', id: '0:17', changes: { y: 100 } },
    { op: 'defaultVariant', id: '0:3' },
    { op: 'restingVariant', id: '0:3' },
    { op: 'updateNode', id: '0:8', changes: { componentPropertyValues: {} } },
    { op: 'restingVariant', id: '0:3' },
    { op: 'defaultVariant', id: '0:4' },
    { op: 'restingVariant', id: '0:9' },
    { op: 'defaultVariant', id: 'nope' }
  ]),
  c('library page', [
    { op: 'libraryDefinitionsPage' },
    { op: 'libraryDefinitionsPage' },
    { op: 'getNode', id: '0:15' },
    { op: 'updateNode', id: '0:15', changes: { internalOnly: false } },
    { op: 'libraryDefinitionsPage' }
  ])
]

/** Variables bound in a component, then instanced and detached: the S3 operations through S4. */
export const VARIABLE_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  s('variables in instances', [
    { op: 'createCollection', name: 'Theme' },
    { op: 'createVariable', name: 'brand', type: 'COLOR', collectionId: '0:13', value: { r: 0, g: 0, b: 1, a: 1 } },
    { op: 'createVariable', name: 'radius', type: 'FLOAT', collectionId: '0:13', value: 8 },
    { op: 'bindVariable', nodeId: '0:3', field: 'fills/0/color', variableId: '0:15' },
    { op: 'bindVariable', nodeId: '0:3', field: 'cornerRadius', variableId: '0:16' },
    { op: 'bindVariable', nodeId: '0:4', field: 'fills/0/color', variableId: 'nope' },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'copyInstanceComponentProps', id: '0:3' },
    { op: 'detachInstance', id: '0:8' },
    { op: 'getNode', id: '0:9' },
    { op: 'getNode', id: '0:17' }
  ]),
  s('unknown variable mutators quote lone surrogates', [
    { op: 'createCollection', name: 'Theme' },
    { op: 'createVariable', name: 'brand', type: 'COLOR', collectionId: '0:13', value: { r: 0, g: 0, b: 1, a: 1 } },
    { op: 'updateVariable', id: '0:14', mutator: '\uD83D' },
    { op: 'updateVariable', id: '0:14', mutator: 'a\uDC00b \uFDD0' },
    { op: 'updateVariableCollection', id: '0:13', mutator: '\uDFFFx\uD800' },
    { op: 'updateVariableCollection', id: '0:13', mutator: '\uD83D\uDE00\uFDD0' }
  ]),
  s('forEachInstanceOverride visits self then descendants', [
    {
      op: 'forEachInstanceOverride',
      overrides: state(
        [
          ['a', 1],
          ['constructor', { x: 1 }]
        ],
        [
          ['0:9', [['b', { $num: '-0' }]]],
          ['0:10', [['c', { $num: 'NaN' }], ['d', 'x\uD800']]]
        ]
      )
    },
    { op: 'forEachInstanceOverride', overrides: state([], []) },
    { op: 'forEachInstanceOverride' },
    { op: 'forEachInstanceOverride', overrides: [] }
  ])
]

/** A script on the empty document, without `SETUP`. */
const bare = (name: string, ops: Op[]) => ({ name, ops })

const paint = (r: number) => [{ type: 'SOLID', color: { r, g: 0.4, b: 0.2, a: 1 }, opacity: 1, visible: true }]

/** Syncing and swapping: what copies follow, what overrides keep, and what comes back. */
export const SYNC_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  bare('sync follows the component', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Btn', width: 80, height: 30 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'bg', width: 80, height: 30, fills: paint(0.9), horizontalConstraint: 'STRETCH' } },
    { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { name: 'label', text: 'Go', x: 10, y: 5, width: 40, height: 20, horizontalConstraint: 'CENTER' } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'getChildren', id: '0:6' },
    { op: 'updateNode', id: '0:4', changes: { fills: paint(0.1) } },
    { op: 'updateNode', id: '0:5', changes: { text: 'Stop' } },
    { op: 'updateNode', id: '0:3', changes: { width: 120 } },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'updateNode', id: '0:6', changes: { instanceOverrides: { descendants: { $map: [['0:8', { $map: [['text', true]] }]] }, self: { $map: [] } } } },
    { op: 'updateNode', id: '0:8', changes: { text: 'Mine' } },
    { op: 'updateNode', id: '0:5', changes: { text: 'Again', fontSize: 20 } },
    { op: 'syncInstance', id: '0:6' },
    { op: 'updateNode', id: '0:6', changes: { componentScale: 2 } },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'reparentNode', id: '0:5', parent: '0:2' },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'getChildren', id: '0:6' },
    { op: 'reparentNode', id: '0:5', parent: '0:3' },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'getChildren', id: '0:6' },
    { op: 'syncInstancesTogether', componentIds: ['0:3', 'nope', '0:4'] },
    { op: 'syncInstance', id: '0:4' },
    { op: 'syncInstances', componentId: '0:6' }
  ]),
  bare('swap keeps overrides', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'A', width: 50, height: 50 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'r', width: 20, height: 20 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'B', width: 60, height: 40, fills: paint(0.5) } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:5', overrides: { name: 'r', width: 30, height: 10 } },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:5', overrides: { name: 'e', width: 5, height: 5 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'getChildren', id: '0:8' },
    { op: 'updateNode', id: '0:8', changes: { instanceOverrides: { descendants: { $map: [['0:9', { $map: [['opacity', true], ['componentId', '0:4']] }]] }, self: { $map: [['fills', true]] } } } },
    { op: 'updateNode', id: '0:9', changes: { opacity: 0.3 } },
    { op: 'swapInstanceComponent', id: '0:8', componentId: '0:5' },
    { op: 'getChildren', id: '0:8' },
    { op: 'swapInstanceComponent', id: '0:8', componentId: '0:3', options: { restoreOverrides: false } },
    { op: 'swapInstanceComponent', id: '0:8', componentId: '0:5', options: { keepName: true } },
    { op: 'swapInstanceComponent', id: '0:8', componentId: '0:8' },
    { op: 'swapInstanceComponent', id: '0:3', componentId: '0:5' },
    { op: 'swapInstanceComponent', id: '0:8', componentId: '0:5', options: 'yes' },
    { op: 'swapInstanceComponent', id: '0:8', componentId: '0:5', options: { keepName: 1 } }
  ]),
  bare('restore replaced layer', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'C', width: 50, height: 50 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'r', width: 20, height: 20 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:2', overrides: { name: 'mine' } },
    { op: 'getChildren', id: '0:5' },
    { op: 'replaceInstanceLayer', id: '0:6', replacement: '0:7' },
    { op: 'getChildren', id: '0:5' },
    { op: 'restoreReplacedLayer', id: '0:4' },
    { op: 'restoreReplacedLayer', id: '0:7' },
    { op: 'getChildren', id: '0:5' },
    { op: 'restoreReplacedLayer', id: 'nope' }
  ]),
  bare('sync resolves bound numbers', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'C', width: 50, height: 50 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'r', width: 20, height: 20, effects: [{ type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 2 }, radius: 2, spread: 0, visible: true }] } },
    { op: 'createCollection', name: 'Theme' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:5', value: 33 },
    { op: 'createVariable', name: 'ink', type: 'COLOR', collectionId: '0:5', value: { r: 1, g: 0, b: 0, a: 1 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'bindVariable', nodeId: '0:4', field: 'width', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:4', field: 'effects/0/radius', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:4', field: 'effects/0/color', variableId: '0:8' },
    { op: 'bindVariable', nodeId: '0:4', field: 'opacity', variableId: '0:7' },
    { op: 'syncInstances', componentId: '0:3' }
  ])
]

/** The component property, slot and override writers, and the instance guard. */
export const WRITER_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  bare('component property writers', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Card', width: 100, height: 60 } },
    { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { name: 'title', text: 'Hi', width: 50, height: 20 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'badge', width: 10, height: 10 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Icon', width: 16, height: 16 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Star', width: 16, height: 16 } },
    { op: 'createInstance', componentId: '0:6', parent: '0:3' },
    {
      op: 'updateNode',
      id: '0:3',
      changes: {
        componentPropertyDefinitions: [
          { id: 'pT', name: 'Title', type: 'TEXT', defaultValue: 'Hi' },
          { id: 'pB', name: 'Badge', type: 'BOOLEAN', defaultValue: 'true' },
          { id: 'pS', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:6' },
          { id: 'pV', name: 'Size', type: 'VARIANT', defaultValue: 'S', variantOptions: ['S', 'L'] }
        ]
      }
    },
    { op: 'updateNode', id: '0:4', changes: { componentPropertyReferences: [{ propertyId: 'pT', field: 'TEXT' }] } },
    { op: 'updateNode', id: '0:5', changes: { componentPropertyReferences: [{ propertyId: 'pB', field: 'VISIBLE' }] } },
    { op: 'updateNode', id: '0:8', changes: { componentPropertyReferences: [{ propertyId: 'pS', field: 'INSTANCE_SWAP' }] } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'getChildren', id: '0:9' },
    { op: 'applyComponentPropertyValue', id: '0:9', propertyId: 'pT', value: 'Hello' },
    { op: 'applyComponentPropertyValue', id: '0:9', propertyId: 'pT', value: 'Hello' },
    { op: 'applyComponentPropertyValue', id: '0:9', propertyId: 'pB', value: 'false' },
    { op: 'applyComponentPropertyValue', id: '0:9', propertyId: 'pS', value: '0:7' },
    { op: 'applyComponentPropertyValue', id: '0:9', propertyId: 'pS', value: 'nope' },
    { op: 'applyComponentPropertyValue', id: '0:9', propertyId: 'pV', value: 'L' },
    { op: 'applyComponentPropertyValue', id: '0:9', propertyId: 'missing', value: 'x' },
    { op: 'applyComponentPropertyValue', id: '0:3', propertyId: 'pT', value: 'x' },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'removeComponentProperty', id: '0:9', propertyId: 'pT' },
    { op: 'removeComponentProperty', id: '0:3', propertyId: 'pT' },
    { op: 'removeComponentProperty', id: '0:3', propertyId: 'pB' },
    { op: 'removeComponentProperty', id: 'nope', propertyId: 'pB' }
  ]),
  bare('slot authoring and content', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Panel', width: 100, height: 80 } },
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: '  Body  ', width: 80, height: 60 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:4', overrides: { name: 'filler', width: 10, height: 10 } },
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: '', width: 10, height: 10 } },
    { op: 'createSlotProperty', id: '0:4', propertyId: 'slot:a' },
    { op: 'createSlotProperty', id: '0:4', propertyId: 'slot:b' },
    { op: 'createSlotProperty', id: '0:6', propertyId: 'slot:c' },
    { op: 'createSlotProperty', id: '0:5', propertyId: 'slot:d' },
    { op: 'updateNode', id: '0:3', changes: { componentPropertyDefinitions: [{ id: 'slot:a', name: 'Body', type: 'SLOT', defaultValue: '', preferredValues: [], slotSettings: { allowPreferredValuesOnly: false, displayEmptyByDefault: false, stretchChildOnInsert: false } }, { id: 'slot:x', name: 'Body', type: 'SLOT', defaultValue: '' }] } },
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: 'Body', width: 10, height: 10 } },
    { op: 'createSlotProperty', id: '0:7', propertyId: 'slot:e' },
    { op: 'updateSlotProperty', ownerId: '0:3', propertyId: 'slot:a', patch: { name: 'Main', description: 'd', preferredValues: ['0:3'], slotSettings: { minChildren: 1, maxChildren: 3, stretchChildOnInsert: true } } },
    { op: 'updateSlotProperty', ownerId: '0:3', propertyId: 'slot:x', patch: { slotSettings: { displayEmptyByDefault: true } } },
    { op: 'updateSlotProperty', ownerId: '0:3', propertyId: 'nope', patch: {} },
    { op: 'updateSlotProperty', ownerId: '0:3', propertyId: 'slot:a', patch: 'x' },
    { op: 'updateSlotProperty', ownerId: '0:3', propertyId: 'slot:a', patch: { slotSettings: { minChildren: 'x' } } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'getChildren', id: '0:8' },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'getChildren', id: '0:8' },
    { op: 'slotScope', id: '0:9' },
    { op: 'slotScope', id: '0:8' },
    { op: 'slotScope', id: '0:2' },
    { op: 'enclosingSlotScope', id: '0:9' },
    { op: 'childPlacementRefusal', parentId: '0:8', method: 'appendChild' },
    { op: 'childPlacementRefusal', parentId: '0:9', method: 'appendChild' },
    { op: 'nodeMovementRefusal', id: '0:9', method: 'appendChild' },
    { op: 'groupPlacementRefusal', parentId: '0:2', memberIds: ['0:9', 'nope'], method: 'group' },
    { op: 'assertChildPlacement', parentId: '0:8', method: 'appendChild' },
    { op: 'assertChildPlacement', parentId: '0:9', method: 'appendChild' },
    { op: 'getNode', id: '0:8' },
    { op: 'resetSlotContent', id: '0:9' },
    { op: 'getChildren', id: '0:9' },
    { op: 'clearSlotContent', id: '0:9' },
    { op: 'getChildren', id: '0:9' },
    { op: 'claimSlotContent', id: '0:2' },
    { op: 'assertNodeMovable', id: '0:9', method: 'move' },
    { op: 'assertGroupPlacement', parentId: '0:2', memberIds: ['0:9'], method: 'group' }
  ]),
  bare('slot claim snapshots and duplicate slot owners', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Dot', width: 8, height: 8 } },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:3', overrides: { name: 'e', width: 8, height: 8 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Panel', width: 100, height: 80 } },
    { op: 'createNode', type: 'FRAME', parent: '0:5', overrides: { name: 'Body', width: 80, height: 60 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:6', overrides: { name: 'filler', width: 10, height: 10 } },
    { op: 'createInstance', componentId: '0:3', parent: '0:6' },
    { op: 'createSlotProperty', id: '0:6', propertyId: 'slot:a' },
    { op: 'createInstance', componentId: '0:5', parent: '0:2' },
    { op: 'getChildren', id: '0:11' },
    { op: 'updateNode', id: '0:14', changes: { opacity: 0.5 } },
    { op: 'recordInstanceOverride', id: '0:14', fields: ['opacity'] },
    { op: 'snapshotSlotClaim', id: '0:11' },
    { op: 'snapshotSlotClaim', id: '0:12' },
    { op: 'snapshotSlotClaim', id: '0:2' },
    { op: 'snapshotSlotClaim', id: 'nope' },
    { op: 'restoreSlotClaim', id: '0:11', ops: [{ op: 'claimSlotContent', id: '0:11' }, { op: 'getNode', id: '0:10' }, { op: 'getNode', id: '0:13' }] },
    { op: 'getNode', id: '0:10' },
    { op: 'getNode', id: '0:12' },
    { op: 'restoreSlotClaim', id: '0:11', ops: [{ op: 'clearSlotContent', id: '0:11' }] },
    { op: 'getChildren', id: '0:11' },
    { op: 'restoreSlotClaim', id: '0:2', ops: [{ op: 'getChildren', id: '0:2' }] },
    { op: 'restoreSlotClaim', id: '0:11', ops: 'x' },
    { op: 'restoreSlotClaim', id: '0:11', ops: [{ op: 'claimSlotContent', id: '0:11' }, { op: 'nope' }] },
    { op: 'restoreSlotClaim', id: '0:11', ops: [{ op: 'updateNode', id: '0:11', changes: { source: null } }] },
    { op: 'getNode', id: '0:10' },
    { op: 'snapshotSlotClaim', id: '0:11' },
    { op: 'restoreSlotClaim', id: '0:11' },
    { op: 'createInstance', componentId: '0:5', parent: '0:2' },
    { op: 'createInstance', componentId: '0:5', parent: '0:2' },
    { op: 'updateNode', id: '0:16', changes: { componentPropertyAssignments: { 'slot:a': '0:11', '7': '0:11', other: '0:2', z: '', gone: 'nope' } } },
    { op: 'updateNode', id: '0:20', changes: { componentPropertyAssignments: { b: '0:6', a: '0:6', c: '0:11' } } },
    { op: 'dropDuplicateSlotContentAssignments' },
    { op: 'getNode', id: '0:16' },
    { op: 'getNode', id: '0:20' },
    { op: 'dropDuplicateSlotContentAssignments' }
  ]),
  bare('record instance overrides', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'C', width: 50, height: 50 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'r', width: 20, height: 20, strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, align: 'CENTER', weight: 1 }] } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'getChildren', id: '0:5' },
    { op: 'recordInstanceOverride', id: '0:6', fields: ['opacity', 'nope', 'componentPropertyAssignments/p', 'opacity'] },
    { op: 'recordInstanceOverride', id: '0:6', fields: ['opacity'] },
    { op: 'recordInstanceOverride', id: '0:5', fields: ['fills', 'variableModes'] },
    { op: 'updateNode', id: '0:6', changes: { variableModes: { a: 'm1' } } },
    { op: 'recordInstanceOverride', id: '0:6', fields: ['variableModes'] },
    { op: 'recordInstanceOverride', id: '0:3', fields: ['opacity'] },
    { op: 'recordInstanceOverride', id: 'nope', fields: ['opacity'] },
    { op: 'instanceOverrideFields', id: '0:6', changes: { opacity: 0.5, strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, align: 'INSIDE', weight: 3 }] } },
    { op: 'instanceOverrideFields', id: '0:6', changes: { strokes: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, align: 'CENTER', weight: 1 }] } },
    { op: 'instanceOverrideFields', id: '0:6', changes: { name: 'x' } },
    { op: 'canReplaceInstanceLayer', id: '0:6' },
    { op: 'canReplaceInstanceLayer', id: '0:5' },
    { op: 'canReplaceInstanceLayer', id: '0:4' },
    { op: 'canReplaceInstanceLayer', id: 'nope' }
  ])
]
