/**
 * Hand-written S1 driver scripts: each operation's ordinary paths and every error path the S1
 * code can reach. `reaches` names the `throw` sites (`file:line`) a script reaches.
 * A fresh graph holds the document root "0:1" and its first page "0:2"; new ids count on from
 * "0:3".
 */

import { isRecord } from './codec.ts'

export interface HandScript {
  name: string
  reaches?: string[]
  ops: unknown[]
}

const PAGE = '0:2'
const NAN = { $num: 'NaN' }
const INF = { $num: 'Infinity' }
const NEG_INF = { $num: '-Infinity' }
const NEG_ZERO = { $num: '-0' }
const UNDEF = { $undefined: true }

const NODE_TYPES = [
  'CANVAS',
  'FRAME',
  'RECTANGLE',
  'ROUNDED_RECTANGLE',
  'ELLIPSE',
  'TEXT',
  'LINE',
  'STAR',
  'POLYGON',
  'VECTOR',
  'BOOLEAN_OPERATION',
  'GROUP',
  'SECTION',
  'COMPONENT',
  'COMPONENT_SET',
  'INSTANCE',
  'CONNECTOR',
  'SHAPE_WITH_TEXT',
  'STICKY',
  'SLICE',
  'SCRIPT'
]

const create = (type: string, parent = PAGE, overrides: Record<string, unknown> = {}) => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const update = (id: string, changes: Record<string, unknown>) => ({
  op: 'updateNode',
  id,
  changes
})
const get = (id: string) => ({ op: 'getNode', id })
const pos = (id: string) => ({ op: 'getAbsolutePosition', id })
const bounds = (id: string) => ({ op: 'getAbsoluteBounds', id })

/** A frame "0:3" at (100, 50) with a rectangle "0:4" at (10, 20) inside it. */
const FRAME_WITH_CHILD = [
  create('FRAME', PAGE, { x: 100, y: 50, width: 200, height: 100 }),
  create('RECTANGLE', '0:3', { x: 10, y: 20, width: 30, height: 40 })
]

const overrideState = (descendants: Array<[string, Array<[string, unknown]>]>) => ({
  self: { $map: [] },
  descendants: { $map: descendants.map(([id, fields]) => [id, { $map: fields }]) }
})

const WRITTEN: HandScript[] = [
  // ------------------------------------------------------------------ reads
  { name: 'empty', ops: [] },
  {
    name: 'fresh graph reads',
    ops: [
      { op: 'getPages' },
      { op: 'getPages', includeInternal: true },
      { op: 'getAllNodes' },
      get('0:1'),
      get(PAGE),
      get('missing'),
      { op: 'countDescendants', id: '0:1' },
      { op: 'countDescendants', id: 'missing' },
      { op: 'getChildren', id: '0:1' },
      { op: 'getChildren', id: 'missing' },
      { op: 'isContainer', id: '0:1' },
      { op: 'isContainer', id: 'missing' },
      { op: 'pageOf', id: '0:1' },
      { op: 'pageOf', id: PAGE },
      { op: 'pageOf', id: 'missing' },
      { op: 'isEntityIdTaken', id: '0:1' },
      { op: 'isEntityIdTaken', id: '0:3' },
      { op: 'flattenTree' },
      { op: 'flattenTree', parentId: 'missing' },
      pos('0:1'),
      pos('missing'),
      bounds(PAGE),
      bounds('missing'),
      { op: 'isPreservingSourceMetadata' },
      { op: 'isApplyingImportedState' },
      { op: 'isApplyingComponentDerived' },
      { op: 'isApplyingDerivedLayout' },
      { op: 'isApplyingLayout' },
      { op: 'takeSourceMarks' }
    ]
  },
  {
    name: 'every node type under a page, then reads',
    ops: [
      ...NODE_TYPES.map((type) => create(type)),
      { op: 'getChildren', id: PAGE },
      { op: 'getPages' },
      { op: 'getPages', includeInternal: true },
      ...NODE_TYPES.map((_, i) => ({ op: 'isContainer', id: `0:${i + 3}` })),
      { op: 'countDescendants', id: '0:1' },
      { op: 'flattenTree' }
    ]
  },
  {
    name: 'every node type inside a frame, with overrides',
    ops: [
      create('FRAME', PAGE, { name: 'Host', width: 500, height: 400 }),
      ...NODE_TYPES.filter((type) => type !== 'CANVAS').map((type, i) =>
        create(type, '0:3', { name: `${type} ${i}`, x: i * 3, y: i * 2, width: 20, height: 10 })
      )
    ]
  },
  {
    name: 'internal pages, pageOf and closest matches',
    ops: [
      { op: 'addPage', name: 'Page 2' },
      create('CANVAS', '0:1', { name: 'Hidden', internalOnly: true }),
      create('FRAME', '0:3', {}),
      create('GROUP', '0:5', {}),
      create('RECTANGLE', '0:6', {}),
      { op: 'getPages' },
      { op: 'getPages', includeInternal: true },
      { op: 'pageOf', id: '0:7' },
      { op: 'pageOf', id: '0:4' },
      ...['page', 'frame', 'container', 'root', 'always', 'never', 'throws'].map((match) => ({
        op: 'closest',
        id: '0:7',
        match
      })),
      { op: 'closest', id: 'missing', match: 'always' },
      { op: 'isDescendant', id: '0:7', ancestor: '0:3' },
      { op: 'isDescendant', id: '0:7', ancestor: '0:7' },
      { op: 'isDescendant', id: '0:3', ancestor: '0:7' },
      { op: 'isDescendant', id: 'missing', ancestor: '0:1' },
      { op: 'flattenTree', parentId: '0:3' },
      { op: 'flattenTree', parentId: '0:3', depth: 4 },
      { op: 'flattenTree', parentId: '0:3', depth: NAN },
      { op: 'countDescendants', id: '0:3' }
    ]
  },
  // ------------------------------------------------------------------ create errors
  {
    name: 'createNode errors',
    reaches: ['graph.ts:543', 'graph.ts:537'],
    ops: [
      create('FRAME', 'missing'),
      create('SLICE'),
      create('RECTANGLE', '0:3'),
      create('FRAME', '0:3'),
      { op: 'getChildren', id: '0:3' }
    ]
  },
  {
    name: 'createNodeWithId paths',
    reaches: ['graph.ts:563', 'graph.ts:564', 'graph.ts:566', 'graph.ts:537'],
    ops: [
      { op: 'createNodeWithId', id: 'a', type: 'FRAME', parent: PAGE },
      { op: 'createNodeWithId', id: 'a', type: 'FRAME', parent: PAGE },
      { op: 'createNodeWithId', id: 'b', type: 'FRAME', parent: 'b' },
      { op: 'createNodeWithId', id: 'c', type: 'FRAME', parent: 'missing' },
      { op: 'createNodeWithId', id: 'loose', type: 'RECTANGLE', parent: null },
      { op: 'createNodeWithId', id: 's', type: 'SLICE', parent: PAGE },
      { op: 'createNodeWithId', id: 'd', type: 'RECTANGLE', parent: 's' },
      {
        op: 'createNodeWithId',
        id: 'e',
        type: 'RECTANGLE',
        parent: 'a',
        overrides: { id: 'other', name: 'Snapshot', x: 4, parentId: 'ignored', childIds: [] }
      },
      { op: 'createNodeWithId', id: '0:3', type: 'ELLIPSE', parent: 'a' },
      create('RECTANGLE', 'a'),
      { op: 'pageOf', id: 'loose' },
      { op: 'getChildren', id: 'a' },
      { op: 'getAllNodes' }
    ]
  },
  {
    name: 'createNodeWithId when the parent already lists the id',
    ops: [
      create('FRAME', PAGE, { childIds: ['x'] }),
      { op: 'createNodeWithId', id: 'x', type: 'RECTANGLE', parent: '0:3' },
      { op: 'getChildren', id: '0:3' }
    ]
  },
  {
    name: 'create overrides with markers, undefined and non-finite numbers',
    ops: [
      create('RECTANGLE', PAGE, { x: NAN, y: INF, width: NEG_INF, height: NEG_ZERO }),
      create('RECTANGLE', PAGE, { name: UNDEF, opacity: NAN, booleanOperation: 'UNION' }),
      create('FRAME', PAGE, { layoutMode: 'HORIZONTAL', itemSpacing: 8, paddingTop: 4 }),
      create('CANVAS', '0:1', { layoutMode: 'VERTICAL', itemSpacing: 0, paddingLeft: 3 }),
      create('CANVAS', '0:1', { layoutMode: 'NONE', width: 50 }),
      create('FRAME', PAGE, { gridColumnCount: 3, gridRowCount: 2 }),
      create('LINE', PAGE, { strokes: [] }),
      create('LINE', PAGE, {
        strokes: [
          {
            color: { r: 1, g: 0, b: 0, a: 1 },
            weight: 3,
            opacity: 1,
            visible: true,
            align: 'CENTER'
          }
        ]
      }),
      create('TEXT', PAGE, { text: 'Hello', fontSize: 14 }),
      create('STICKY', PAGE, { width: 10, height: 10 })
    ]
  },
  {
    name: 'connectors and instances enter the indexes',
    ops: [
      create('COMPONENT'),
      create('INSTANCE', PAGE, { componentId: '0:3' }),
      create('INSTANCE', PAGE, { componentId: 'missing' }),
      create('CONNECTOR'),
      update('0:4', { componentId: '0:5' }),
      update('0:5', { type: 'FRAME' }),
      update('0:3', { type: 'INSTANCE', componentId: '0:4' }),
      update('0:4', { componentId: null }),
      { op: 'deleteNode', id: '0:6' },
      { op: 'deleteNode', id: '0:3' }
    ]
  },
  // ------------------------------------------------------------------ updates
  {
    name: 'updateNode paths',
    ops: [
      ...FRAME_WITH_CHILD,
      update('missing', { x: 1 }),
      update('0:4', { x: 15, name: 'Box', visible: UNDEF }),
      update('0:4', { x: NAN, y: INF, width: 12, height: NEG_INF }),
      update('0:4', { opacity: NAN, rotation: NEG_ZERO }),
      update('0:4', {}),
      update('0:4', { name: 'Box' }),
      get('0:4'),
      { op: 'takeSourceMarks' },
      { op: 'takeSourceMarks' }
    ]
  },
  {
    name: 'page layout is refused',
    reaches: ['canvas-layout.ts:74'],
    ops: [
      update(PAGE, { layoutMode: 'HORIZONTAL' }),
      update(PAGE, { paddingTop: 4 }),
      update(PAGE, { layoutMode: 'NONE', itemSpacing: 0, name: 'Renamed' }),
      update(PAGE, { layoutMode: UNDEF, x: 3 }),
      { op: 'updateNodePreview', id: PAGE, changes: { counterAxisSizing: 'AUTO' } },
      { op: 'updateNodePreview', id: PAGE, changes: { layoutWrap: 'NO_WRAP', y: 2 } },
      {
        op: 'runPreviewUpdates',
        ops: [update(PAGE, { layoutDirection: 'RTL' })]
      },
      get(PAGE)
    ]
  },
  {
    name: 'absolute position cache, stale after layout-neutral changes and deletes',
    ops: [
      ...FRAME_WITH_CHILD,
      pos('0:4'),
      update('0:3', { x: 300 }),
      pos('0:4'),
      update('0:3', { fills: [] }),
      pos('0:4'),
      update('0:3', { rotation: 45 }),
      pos('0:4'),
      bounds('0:4'),
      update('0:3', { flipX: true }),
      pos('0:4'),
      { op: 'deleteNode', id: '0:4' },
      pos('0:4'),
      bounds('0:4'),
      { op: 'clearAbsPosCache' },
      pos('0:4')
    ]
  },
  {
    name: 'text, vector network, effects and strokes normalising',
    ops: [
      create('TEXT', PAGE, { text: 'abc' }),
      update('0:3', { text: 'abcd', fontSize: 20 }),
      update('0:3', { fills: [] }),
      create('VECTOR'),
      update('0:4', {
        vectorNetwork: {
          vertices: [
            { x: 0, y: 0 },
            { x: 10, y: 0 },
            { x: 10, y: 10 }
          ],
          segments: [
            { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
            { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
          ],
          regions: []
        }
      }),
      create('RECTANGLE'),
      update('0:5', {
        effects: [
          {
            type: 'DROP_SHADOW',
            color: { r: 0, g: 0, b: 0, a: 0.5 },
            offset: { x: 0, y: 2 },
            radius: 4,
            spread: 0,
            visible: true,
            blendMode: 'NORMAL'
          }
        ]
      }),
      update('0:5', { effects: [] }),
      create('LINE'),
      update('0:6', {
        strokes: [
          {
            color: { r: 0, g: 0, b: 1, a: 1 },
            weight: 2,
            opacity: 1,
            visible: true,
            align: 'CENTER'
          }
        ]
      }),
      update('0:6', { strokeWeight: 6 }),
      update('0:6', { strokes: [] }),
      create('STICKY'),
      update('0:7', { width: 400, height: 50 }),
      create('SHAPE_WITH_TEXT'),
      update('0:8', { width: 90 }),
      get('0:3'),
      get('0:6')
    ]
  },
  {
    name: 'restoreNodeProperties with undefined and absent fields',
    ops: [
      ...FRAME_WITH_CHILD,
      {
        op: 'restoreNodeProperties',
        id: '0:4',
        changes: { x: 1, name: UNDEF, booleanOperation: 'UNION' },
        absent: ['booleanOperation', 'opacity']
      },
      { op: 'restoreNodeProperties', id: '0:4', changes: {}, absent: [] },
      { op: 'restoreNodeProperties', id: 'missing', changes: { x: 1 }, absent: ['y'] },
      { op: 'restoreNodeProperties', id: PAGE, changes: { layoutMode: 'HORIZONTAL' }, absent: [] },
      get('0:4'),
      get(PAGE)
    ]
  },
  // ------------------------------------------------------------------ previews
  {
    name: 'previews and restores',
    ops: [
      ...FRAME_WITH_CHILD,
      { op: 'updateNodePositionPreview', id: '0:4', x: 5, y: 6 },
      { op: 'updateNodePositionPreview', id: '0:4', x: 5, y: 6 },
      { op: 'updateNodePositionPreview', id: '0:4', x: NAN, y: 6 },
      { op: 'updateNodePositionPreview', id: 'missing', x: 1, y: 1 },
      { op: 'updateNodePreview', id: '0:4', changes: { width: 99, name: UNDEF } },
      { op: 'updateNodePreview', id: '0:4', changes: { fills: [] } },
      {
        op: 'runPreviewUpdates',
        observer: 'record',
        ops: [
          update('0:4', { x: 70 }),
          update('0:3', { rotation: 30 }),
          { op: 'updateNodePreview', id: '0:4', changes: { x: 70 } },
          {
            op: 'runPreviewUpdates',
            ops: [update('0:4', { y: 1 })]
          }
        ]
      },
      {
        op: 'runPreviewUpdates',
        observer: 'record',
        ops: [update('0:4', { height: 5 }), { op: 'throw', message: 'preview stopped' }]
      },
      update('0:4', { x: 10, y: 20, width: 30, height: 40 }),
      { op: 'runPreviewUpdates', observer: 'nope', ops: [] },
      create('TEXT', PAGE, { text: 'Preview me' }),
      { op: 'updateNodePreview', id: '0:5', changes: { text: 'Changed', fontSize: 30 } },
      get('0:4'),
      { op: 'takeSourceMarks' }
    ]
  },
  // ------------------------------------------------------------------ tree moves
  {
    name: 'reparentNode paths',
    reaches: ['graph.ts:537'],
    ops: [
      ...FRAME_WITH_CHILD,
      create('FRAME', PAGE, { x: 400, y: 10, width: 100, height: 100 }),
      { op: 'reparentNode', id: '0:4', parent: '0:5' },
      { op: 'reparentNode', id: '0:4', parent: '0:5' },
      { op: 'reparentNode', id: '0:1', parent: PAGE },
      { op: 'reparentNode', id: PAGE, parent: '0:3' },
      { op: 'reparentNode', id: '0:3', parent: '0:3' },
      { op: 'reparentNode', id: 'missing', parent: '0:3' },
      { op: 'reparentNode', id: '0:3', parent: 'missing' },
      create('SLICE'),
      { op: 'reparentNode', id: '0:4', parent: '0:6' },
      update('0:5', { rotation: 30, flipX: true }),
      { op: 'reparentNode', id: '0:4', parent: '0:3' },
      { op: 'reparentNode', id: '0:4', parent: '0:5' },
      update('0:3', { flipY: true, rotation: -90 }),
      { op: 'reparentNode', id: '0:4', parent: '0:3' },
      { op: 'reparentNode', id: '0:3', parent: '0:5' },
      { op: 'reparentNode', id: '0:5', parent: '0:3' },
      get('0:4'),
      { op: 'takeSourceMarks' }
    ]
  },
  {
    name: 'reparent of a parentless node',
    ops: [
      { op: 'createNodeWithId', id: 'loose', type: 'RECTANGLE', parent: null, overrides: { x: 3 } },
      { op: 'reparentNode', id: 'loose', parent: PAGE },
      { op: 'insertChildAt', id: 'loose', parent: PAGE, index: 0 },
      get('loose')
    ]
  },
  {
    name: 'instances refuse moves into their component and their contents',
    ops: [
      create('COMPONENT', PAGE, { width: 100, height: 100 }),
      create('RECTANGLE', '0:3'),
      create('INSTANCE', PAGE, { componentId: '0:3' }),
      create('FRAME', PAGE),
      create('INSTANCE', '0:6', { componentId: '0:3' }),
      { op: 'reparentNode', id: '0:5', parent: '0:3' },
      { op: 'reparentNode', id: '0:6', parent: '0:4' },
      { op: 'reparentNode', id: '0:6', parent: '0:3' },
      create('RECTANGLE'),
      { op: 'reparentNode', id: '0:8', parent: '0:5' },
      create('FRAME', '0:5', {
        componentPropertyReferences: [{ propertyId: 'slot1', field: 'SLOT_CONTENT' }]
      }),
      { op: 'reparentNode', id: '0:8', parent: '0:9' },
      { op: 'getChildren', id: '0:9' }
    ]
  },
  {
    name: 'insertChildAt paths',
    reaches: ['graph.ts:537'],
    ops: [
      ...FRAME_WITH_CHILD,
      create('RECTANGLE', '0:3'),
      create('RECTANGLE', '0:3'),
      { op: 'insertChildAt', id: '0:6', parent: '0:3', index: 0 },
      { op: 'insertChildAt', id: '0:6', parent: '0:3', index: 99 },
      { op: 'insertChildAt', id: '0:6', parent: '0:3', index: -1 },
      { op: 'insertChildAt', id: '0:6', parent: '0:3', index: NEG_ZERO },
      { op: 'insertChildAt', id: '0:6', parent: '0:3', index: NAN },
      { op: 'insertChildAt', id: '0:6', parent: '0:3', index: 1.5 },
      { op: 'insertChildAt', id: '0:6', parent: '0:3', index: INF },
      { op: 'insertChildAt', id: '0:4', parent: PAGE, index: 0 },
      { op: 'insertChildAt', id: '0:3', parent: '0:5', index: 0 },
      { op: 'insertChildAt', id: '0:3', parent: '0:3', index: 0 },
      { op: 'insertChildAt', id: 'missing', parent: '0:3', index: 0 },
      { op: 'insertChildAt', id: '0:5', parent: 'missing', index: 0 },
      { op: 'insertChildAt', id: '0:2', parent: '0:3', index: 0 },
      create('SLICE'),
      { op: 'insertChildAt', id: '0:5', parent: '0:7', index: 0 },
      { op: 'getChildren', id: '0:3' },
      { op: 'getChildren', id: PAGE },
      pos('0:4')
    ]
  },
  {
    name: 'deleteNode paths, overrides naming deleted layers',
    ops: [
      ...FRAME_WITH_CHILD,
      create('GROUP', '0:3'),
      create('ELLIPSE', '0:5'),
      { op: 'deleteNode', id: '0:1' },
      { op: 'deleteNode', id: 'missing' },
      { op: 'deleteNode', id: '0:3' },
      { op: 'countDescendants', id: PAGE },
      create('COMPONENT'),
      create('INSTANCE', PAGE, {
        componentId: '0:7',
        instanceOverrides: overrideState([
          ['0:9', [['visible', false]]],
          ['0:10', [['name', 'kept']]]
        ])
      }),
      create('RECTANGLE', '0:8'),
      create('FRAME', '0:8'),
      { op: 'deleteNode', id: '0:9' },
      get('0:8'),
      { op: 'deleteNode', id: '0:8' },
      { op: 'deleteNode', id: PAGE },
      { op: 'getPages' },
      { op: 'getAllNodes' }
    ]
  },
  {
    name: 'deleting an ancestor deep in a tree',
    ops: [
      create('FRAME'),
      create('GROUP', '0:3'),
      create('FRAME', '0:4'),
      create('RECTANGLE', '0:5'),
      create('ELLIPSE', '0:5'),
      create('TEXT', '0:4', { text: 't' }),
      { op: 'deleteNode', id: '0:4' },
      { op: 'getChildren', id: '0:3' },
      { op: 'getAllNodes' }
    ]
  },
  // ------------------------------------------------------------------ clone
  {
    name: 'cloneTree paths',
    ops: [
      ...FRAME_WITH_CHILD,
      { op: 'cloneTree', id: 'missing', parent: PAGE },
      { op: 'cloneTree', id: '0:3', parent: PAGE },
      { op: 'cloneTree', id: '0:3', parent: PAGE, overrides: { name: 'Copy', x: 900 } },
      { op: 'cloneTree', id: '0:4', parent: 'missing' },
      // A parent that is the source or inside it is refused (ADR-030); 'missing' still returns null.
      { op: 'cloneTree', id: '0:3', parent: '0:3' },
      { op: 'cloneTree', id: '0:3', parent: '0:4' },
      { op: 'cloneTree', id: '0:4', parent: '0:4', overrides: { x: 'no' } },
      { op: 'cloneTree', id: 'missing', parent: 'missing' },
      update('0:4', {
        status: 'READY_FOR_DEV',
        pluginData: [
          { pluginId: 'pairdraw', key: 'variationStandIn', value: '{"set":"a","name":"b"}' },
          { pluginId: 'other', key: 'k', value: 'v' }
        ]
      }),
      { op: 'cloneTree', id: '0:4', parent: '0:3' },
      create('COMPONENT'),
      create('RECTANGLE', '0:10'),
      create('INSTANCE', PAGE, {
        componentId: '0:10',
        instanceOverrides: overrideState([['0:13', [['visible', false]]]])
      }),
      create('RECTANGLE', '0:12'),
      { op: 'cloneTree', id: '0:12', parent: PAGE },
      get('0:14'),
      { op: 'getAllNodes' },
      { op: 'takeSourceMarks' }
    ]
  },
  {
    name: 'cloneTree of a node with source ids',
    ops: [
      create('RECTANGLE', PAGE, {
        source: { format: 'fig', id: '12:34', orderKey: 'a0', editedFields: ['x'], fig: {} }
      }),
      { op: 'cloneTree', id: '0:3', parent: PAGE },
      get('0:4'),
      { op: 'cloneTree', id: PAGE, parent: '0:1' }
    ]
  },
  // ------------------------------------------------------------------ source marks
  {
    name: 'source marks',
    ops: [
      ...FRAME_WITH_CHILD,
      { op: 'takeSourceMarks' },
      update('0:4', { x: 1, y: 2 }),
      { op: 'takeSourceMarks' },
      { op: 'addSourceMarks', id: '0:4', fields: ['width', 'x', 'width'] },
      { op: 'addSourceMarks', id: 'missing', fields: ['x'] },
      { op: 'removeSourceMarks', id: '0:4', fields: ['x'] },
      { op: 'removeSourceMarks', id: '0:4', fields: ['nothing'] },
      { op: 'removeSourceMarks', id: 'missing', fields: ['x'] },
      { op: 'preserveSourceMetadataDuring', ops: [update('0:4', { height: 3 })] },
      { op: 'takeSourceMarks' },
      get('0:4')
    ]
  },
  // ------------------------------------------------------------------ scopes
  {
    name: 'layout scope publishes once, nested and derived',
    ops: [
      ...FRAME_WITH_CHILD,
      {
        op: 'withLayoutMutations',
        ops: [
          update('0:4', { x: 11 }),
          update('0:4', { x: 10 }),
          update('0:4', { width: 31 }),
          { op: 'isApplyingLayout' },
          {
            op: 'withLayoutMutations',
            ops: [update('0:3', { height: 120 }), update('0:4', { width: 32 })]
          },
          update('0:4', { name: 'Laid out' })
        ]
      },
      { op: 'takeSourceMarks' },
      {
        op: 'applyDerivedLayoutDuring',
        ops: [
          { op: 'isApplyingDerivedLayout' },
          { op: 'withLayoutMutations', ops: [update('0:4', { y: 25 }), update('0:3', { y: 60 })] }
        ]
      },
      { op: 'takeSourceMarks' },
      {
        op: 'withLayoutMutations',
        ops: [update('0:4', { x: 50 }), { op: 'throw', message: 'layout failed' }]
      },
      { op: 'isApplyingLayout' },
      {
        op: 'withLayoutMutations',
        ops: [
          create('RECTANGLE', '0:3'),
          { op: 'deleteNode', id: '0:5' },
          update('0:4', { x: 51 })
        ]
      },
      get('0:4')
    ]
  },
  {
    name: 'component derived, imported state and source metadata scopes nest',
    ops: [
      ...FRAME_WITH_CHILD,
      {
        op: 'applyComponentDerivedDuring',
        ops: [
          { op: 'isApplyingComponentDerived' },
          { op: 'isPreservingSourceMetadata' },
          update('0:4', { x: 3 }),
          {
            op: 'applyImportedStateDuring',
            ops: [
              { op: 'isApplyingImportedState' },
              update('0:4', { fills: [] }),
              create('RECTANGLE', '0:3')
            ]
          }
        ]
      },
      { op: 'isApplyingComponentDerived' },
      { op: 'isPreservingSourceMetadata' },
      { op: 'takeSourceMarks' },
      {
        op: 'preserveSourceMetadataDuring',
        ops: [{ op: 'preserveSourceMetadataDuring', ops: [{ op: 'isPreservingSourceMetadata' }] }]
      },
      { op: 'applyDerivedLayoutDuring', ops: [{ op: 'throw', message: 'derived failed' }] },
      { op: 'isApplyingDerivedLayout' },
      { op: 'applyComponentDerivedDuring', ops: [{ op: 'throw', message: 'component failed' }] },
      { op: 'isApplyingComponentDerived' }
    ]
  },
  {
    name: 'imported id generators',
    reaches: ['graph.ts:479'],
    ops: [
      { op: 'applyImportedStateDuring', generator: 'imported', ops: [create('FRAME')] },
      {
        op: 'applyImportedStateDuring',
        generator: 'imported',
        ops: [
          create('RECTANGLE', 'i:1'),
          { op: 'applyImportedStateDuring', ops: [create('RECTANGLE', 'i:1')] },
          { op: 'entityIdMinter', count: 2 },
          { op: 'cloneTree', id: 'i:1', parent: PAGE }
        ]
      },
      create('FRAME'),
      { op: 'applyImportedStateDuring', generator: 'taken', ops: [create('FRAME')] },
      { op: 'applyImportedStateDuring', generator: 'taken', ops: [{ op: 'addPage', name: 'P' }] },
      { op: 'applyImportedStateDuring', generator: 'bogus', ops: [create('FRAME')] },
      create('FRAME'),
      { op: 'createNodeWithId', id: '0:5', type: 'FRAME', parent: PAGE },
      { op: 'createNodeWithId', id: '0:6', type: 'FRAME', parent: PAGE },
      create('FRAME'),
      { op: 'getAllNodes' }
    ]
  },
  {
    name: 'entity id minter',
    ops: [
      { op: 'entityIdMinter', count: 0 },
      { op: 'entityIdMinter', count: 3 },
      { op: 'createNodeWithId', id: '0:7', type: 'FRAME', parent: PAGE },
      { op: 'entityIdMinter', count: 2 },
      create('FRAME'),
      { op: 'entityIdMinter', count: 101 },
      { op: 'entityIdMinter', count: 1.5 },
      { op: 'entityIdMinter', count: 'x' }
    ]
  },
  // ------------------------------------------------------------------ events
  {
    name: 'buffered events',
    reaches: ['buffered-events.ts:46'],
    ops: [
      {
        op: 'withBufferedEvents',
        ops: [
          create('FRAME'),
          update('0:3', { x: 4 }),
          { op: 'withBufferedEvents', ops: [create('RECTANGLE', '0:3')] },
          { op: 'deleteNode', id: '0:4' }
        ]
      },
      {
        op: 'withBufferedEvents',
        ops: [create('RECTANGLE', '0:3'), { op: 'throw', message: 'rolled back' }]
      },
      {
        op: 'withBufferedEvents',
        ops: [
          create('ELLIPSE', '0:3'),
          { op: 'withBufferedEvents', ops: [{ op: 'throw', message: 'inner' }] }
        ]
      },
      { op: 'withLayoutMutations', ops: [{ op: 'withBufferedEvents', ops: [update('0:3', { x: 9 })] }] },
      { op: 'getChildren', id: '0:3' }
    ]
  },
  {
    name: 'a listener that throws inside buffered events',
    reaches: ['buffered-events.ts:60'],
    ops: [
      { op: 'onNodeEvents', name: 'bad', events: ['created', 'updated'], throws: 'created' },
      {
        op: 'withBufferedEvents',
        ops: [create('FRAME'), create('RECTANGLE', '0:3'), update('0:3', { x: 1 })]
      },
      { op: 'getChildren', id: '0:3' },
      create('FRAME'),
      { op: 'unsubscribe', name: 'bad' },
      create('FRAME')
    ]
  },
  {
    name: 'listeners added and removed, observers that throw',
    ops: [
      { op: 'onNodeEvents', name: 'moves', events: ['reparented', 'reordered', 'deleted'] },
      { op: 'observeNodeChanges', name: 'rec2', hooks: ['before'] },
      { op: 'observeNodeChanges', name: 'rec3' },
      ...FRAME_WITH_CHILD,
      { op: 'reparentNode', id: '0:4', parent: PAGE },
      { op: 'insertChildAt', id: '0:4', parent: '0:3', index: 0 },
      { op: 'willChangeNode', id: '0:3' },
      { op: 'willChangeNode', id: 'missing' },
      { op: 'willChangeVariables' },
      { op: 'unsubscribe', name: 'rec2' },
      { op: 'unsubscribe', name: 'rec2' },
      { op: 'unsubscribe', name: 'main' },
      { op: 'onNodeEvents', name: 'moves' },
      { op: 'observeNodeChanges', name: 'boom', hooks: ['before'], throws: 'before' },
      update('0:4', { x: 2 }),
      { op: 'deleteNode', id: '0:4' },
      { op: 'unsubscribe', name: 'boom' },
      { op: 'deleteNode', id: '0:3' },
      { op: 'onNodeEvents', name: 'loud', throws: 'updated' },
      create('FRAME'),
      update('0:5', { x: 1 }),
      get('0:5')
    ]
  },
  {
    name: 'runOutsideEdits pauses the recorders open now',
    ops: [
      create('FRAME'),
      {
        op: 'runOutsideEdits',
        ops: [
          update('0:3', { x: 1 }),
          { op: 'observeNodeChanges', name: 'late' },
          create('RECTANGLE', '0:3'),
          { op: 'runOutsideEdits', ops: [update('0:4', { x: 2 })] }
        ]
      },
      update('0:3', { x: 3 }),
      { op: 'runOutsideEdits', ops: [{ op: 'throw', message: 'outside failed' }] },
      update('0:3', { x: 4 })
    ]
  },
  // ------------------------------------------------------------------ malformed scripts
  {
    name: 'invalid operations',
    ops: [
      null,
      7,
      'createNode',
      [],
      {},
      { op: 'nope' },
      { op: 42 },
      { op: 'createNode', type: 'WIDGET', parent: PAGE },
      { op: 'createNode', type: 3, parent: PAGE },
      { op: 'createNode', type: 'FRAME' },
      { op: 'createNode', type: 'FRAME', parent: PAGE, overrides: [] },
      { op: 'createNode', type: 'FRAME', parent: PAGE, overrides: 'x' },
      { op: 'updateNode', id: 3, changes: {} },
      { op: 'updateNode', id: '0:2', changes: null },
      { op: 'insertChildAt', id: '0:2', parent: '0:1', index: '1' },
      { op: 'updateNodePositionPreview', id: '0:2', x: 1 },
      { op: 'restoreNodeProperties', id: '0:2', changes: {}, absent: [1] },
      { op: 'restoreNodeProperties', id: '0:2', changes: {}, absent: 'x' },
      { op: 'getPages', includeInternal: 'yes' },
      { op: 'flattenTree', parentId: 5 },
      { op: 'closest', id: '0:2', match: 'nope' },
      { op: 'closest', id: '0:2' },
      { op: 'createNodeWithId', id: 'q', type: 'FRAME', parent: 5 },
      { op: 'withLayoutMutations', ops: 'x' },
      { op: 'withLayoutMutations', ops: [{ op: 'nope' }, create('FRAME')] },
      { op: 'onNodeEvents', name: 'main' },
      { op: 'onNodeEvents', name: 'x', events: 'created' },
      { op: 'unsubscribe', name: 'nobody' },
      { op: 'loadSnapshot', rootId: 'r', nodes: 'x' },
      { op: 'loadSnapshot', rootId: 'r', nodes: [{ name: 'no id' }] },
      { op: 'loadSnapshot', rootId: 'r', nodes: [] },
      { op: 'waitOutsideEdit' },
      { op: 'throw', message: 'top level' },
      { op: 'throw' }
    ]
  },
  {
    name: 'members of later slices are refused',
    ops: [
      'addVariable',
      'removeVariable',
      'updateVariable',
      'updateVariableCollection',
      'addCollection',
      'createVariable',
      'createCollection',
      'createMode',
      'removeCollection',
      'getActiveModeId',
      'getNodeVariableModeId',
      'setActiveMode',
      'addMode',
      'removeMode',
      'renameMode',
      'setDefaultMode',
      'resolveVariable',
      'resolveColorVariable',
      'resolveNumberVariable',
      'resolveColorVariableForNode',
      'resolveNumberVariableForNode',
      'resolveVariableForNode',
      'resolveStringVariableForNode',
      'getVariablesForCollection',
      'getVariablesByType',
      'getLiveVariables',
      'getLiveCollections',
      'bindVariable',
      'unbindVariable',
      'hitTest',
      'hitTestDeep',
      'hitTestSelectable',
      'hitTestOpenContainer',
      'isOpenContainer',
      'isPointInNode',
      'hitTestDropTarget',
      'createInstance',
      'populateInstanceChildren',
      'swapInstanceComponent',
      'syncInstances',
      'syncInstancesTogether',
      'syncInstance',
      'detachInstance',
      'getMainComponent',
      'getInstances'
    ].map((op) => ({ op }))
  }
]

/**
 * Written scripts whose values `types.ts` refuses, so they now stop at the checker
 * (`InvalidField`). Each also runs as a well-typed copy that reaches the graph paths it was written
 * for.
 */
const ILL_TYPED = new Set([
  'create overrides with markers, undefined and non-finite numbers',
  'page layout is refused',
  'text, vector network, effects and strokes normalising',
  'cloneTree of a node with source ids'
])

/** The hand script whose final state holds every marker; `build-inputs.ts` loads it back. */
export const MARKED_VALUES = 'node values written with markers'

const EMPTY_FIG_SOURCE = {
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

/**
 * Marker-shaped values that `codec.ts` `decode` reads as plain objects, one per refused branch, and
 * a few it revives with JS's own normalising (bigint digits, duplicate `Set` and `Map` keys).
 */
const UNREVIVED: unknown[] = [
  { $num: 'straße  padded  ' },
  { $num: '5' },
  { $num: 'toString' },
  { $num: 7 },
  { $undefined: false },
  { $undefined: 'true' },
  { $bigint: '0x10' },
  { $bigint: '1.5' },
  { $bigint: '' },
  { $bigint: 12 },
  { $bigint: '-0' },
  { $bigint: '007' },
  { $utf16: [97, -1] },
  { $utf16: [97, 1.5] },
  { $utf16: 'a' },
  { $bytes: [1, 256] },
  { $bytes: [{ $num: '-0' }] },
  { $buffer: [1, -1] },
  { $buffer: null },
  { $map: [[1, 2], [3]] },
  { $map: [[1, 2], { $undefined: true }] },
  { $map: { a: 1 } },
  { $map: [[1, 'a'], [1, 'b']] },
  { $date: 5 },
  { $set: { a: 1 } },
  { $set: [1, 1, { $num: 'NaN' }, { $num: 'NaN' }] },
  { $object: [1] },
  { $object: null },
  { $object: 'x' },
  { $num: 'NaN', extra: 1 }
]

const frTracks = (count: unknown) =>
  Array.from({ length: typeof count === 'number' ? count : 0 }, () => ({ sizing: 'FR', value: 1 }))

/** The well-typed value each refused one stood for. */
function wellTyped(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(wellTyped)
  if (!isRecord(value)) return value
  const out: Record<string, unknown> = {}
  for (const [key, item] of Object.entries(value)) {
    if (key === 'gridColumnCount') out.gridTemplateColumns = frTracks(item)
    else if (key === 'gridRowCount') out.gridTemplateRows = frTracks(item)
    else if (key === 'counterAxisSizing' && item === 'AUTO') out[key] = 'HUG'
    else if (key === 'fig' && isRecord(item) && Object.keys(item).length === 0) out[key] = EMPTY_FIG_SOURCE
    else if (key === 'strokes' && Array.isArray(item))
      out[key] = item.map((stroke) => (isRecord(stroke) ? { type: 'SOLID', ...stroke } : stroke))
    else out[key] = wellTyped(item)
  }
  return out
}

/**
 * Reparenting out of and into rotated frames: the layer keeps its place on the page, so its
 * rotation and position come from the world matrices of both parents.
 */
const ROTATED_REPARENTS: HandScript[] = [
  ...[45, 30, 90, -45].map((rotation) => ({
    name: `reparentNode out of a frame rotated ${rotation}`,
    ops: [
      create('FRAME', PAGE, { x: 10, y: 5, width: 100, height: 60, layoutMode: 'HORIZONTAL', itemSpacing: 4 }),
      create('FRAME', '0:3', { x: 33, y: 17, width: 15, height: 30 }),
      update('0:3', { rotation }),
      create('VECTOR', '0:3', { x: 7, y: 14, width: 34, height: 20 }),
      { op: 'reparentNode', id: '0:5', parent: PAGE },
      get('0:5'),
      pos('0:5')
    ]
  })),
  {
    name: 'reparentNode out of a plain rotated frame',
    ops: [
      create('FRAME', PAGE, { x: 10, y: 5, width: 100, height: 60, rotation: 45 }),
      create('RECTANGLE', '0:3', { x: 7, y: 14, width: 34, height: 20, rotation: 15 }),
      { op: 'reparentNode', id: '0:4', parent: PAGE },
      get('0:4')
    ]
  },
  {
    name: 'reparentNode into a rotated frame',
    ops: [
      create('FRAME', PAGE, { x: 10, y: 5, width: 100, height: 60, rotation: 30 }),
      create('RECTANGLE', PAGE, { x: 70, y: 40, width: 20, height: 10 }),
      { op: 'reparentNode', id: '0:4', parent: '0:3' },
      get('0:4'),
      pos('0:4')
    ]
  },
  {
    name: 'reparentNode between nested rotated frames',
    ops: [
      create('FRAME', PAGE, { x: 10, y: 5, width: 200, height: 160, rotation: 30 }),
      create('FRAME', '0:3', { x: 20, y: 15, width: 80, height: 60, rotation: -45 }),
      create('FRAME', PAGE, { x: 300, y: 50, width: 90, height: 90, rotation: 90 }),
      create('ELLIPSE', '0:4', { x: 5, y: 7, width: 13, height: 11, rotation: 20 }),
      { op: 'reparentNode', id: '0:6', parent: '0:5' },
      get('0:6'),
      { op: 'reparentNode', id: '0:6', parent: '0:3' },
      get('0:6'),
      { op: 'reparentNode', id: '0:6', parent: PAGE },
      get('0:6'),
      bounds('0:6')
    ]
  }
]

export const HAND_SCRIPTS: HandScript[] = [
  ...WRITTEN,
  ...WRITTEN.filter((script) => ILL_TYPED.has(script.name)).map((script) => ({
    name: `${script.name}, well typed`,
    ops: script.ops.map(wellTyped)
  })),
  {
    name: MARKED_VALUES,
    ops: [
      create('RECTANGLE', PAGE, {
        name: { $utf16: [0x61, 0xd83d] },
        source: {
          format: 'fig',
          id: null,
          orderKey: null,
          editedFields: [],
          fig: {
            ...EMPTY_FIG_SOURCE,
            rawNodeFields: {
              escaped: { $object: { $num: 'NaN' } },
              big: { $bigint: '12345678901234567890' },
              when: { $date: '2026-01-02T03:04:05.000Z' },
              buffer: { $buffer: [1, 2] },
              text: { $utf16: [0xdc00, 0x62] }
            }
          }
        }
      }),
      get('0:3')
    ]
  },
  {
    name: 'marker forms the codec does not revive stay plain objects',
    ops: [
      create('RECTANGLE', PAGE, {
        source: {
          format: 'fig',
          id: null,
          orderKey: null,
          editedFields: [],
          fig: { ...EMPTY_FIG_SOURCE, rawNodeFields: Object.fromEntries(UNREVIVED.entries()) }
        }
      }),
      get('0:3'),
      ...UNREVIVED.map((value) => update('0:3', { x: value })),
      update('0:3', { name: { $utf16: [0x61, 0x10000] } }),
      update('0:3', { name: { $object: { $num: 'NaN' } } })
    ]
  },
  {
    name: 'restoreNodeProperties refuses an absent name that is not a node field',
    ops: [
      create('RECTANGLE'),
      { op: 'restoreNodeProperties', id: '0:3', changes: { x: 1 }, absent: ['opacity', 'notAField'] },
      { op: 'restoreNodeProperties', id: '0:3', changes: {}, absent: ['__proto__', 'a b'] },
      { op: 'restoreNodeProperties', id: '0:3', changes: { x: 2 }, absent: ['opacity'] },
      get('0:3')
    ]
  },
  ...ROTATED_REPARENTS
]

/** Scripts that are not a JSON list of operations. */
export const MALFORMED_SCRIPTS: string[] = ['', 'not json', '{}', '"x"', '[1,', 'null']
