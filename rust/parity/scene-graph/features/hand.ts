/**
 * Hand-written S5 part-1 driver scripts: each op's argument errors, a missing node, unknown and
 * text fields, nodes whose `pluginData`, `name`, `strokes` or `fontSize` were restored away, and
 * the write paths of every field.
 */
import { BEHAVIOURS, ICONS, MEMORIES, probe, STORED, WORKFLOWS } from './generate.ts'

const NODE_OPS = [
  'withPluginData',
  'withAllPluginData',
  'withoutPluginData',
  'shownStatusState',
  'statusPlacement',
  'effectiveStatus',
  'hasBehaviour',
  'behaviourOwner',
  'readBehaviour',
  'withBehaviour',
  'readIcon',
  'acceptsContent',
  'withIcon',
  'readIconTint',
  'withIconTint',
  'getNodeOkHCLPayloads',
  'getFillOkHCL',
  'clearNodeStrokeOkHCL',
  'figJamTextSize',
  'figJamTypeface',
  'figJamLineStyle'
]

/** Every op without arguments, with a bad id, and with a missing node. */
const argumentErrors: unknown[] = [
  ...NODE_OPS.flatMap((op) => [{ op }, { op, id: 5 }, { op, id: 'missing', field: 'icon', values: [], paints: [] }]),
  { op: 'readPluginData' },
  { op: 'readPluginData', id: '0:1' },
  { op: 'readPluginData', id: '0:1', field: 'comments' },
  { op: 'readPluginData', id: 'missing', field: 'icon' },
  { op: 'readPluginData', id: 'missing', field: 'nope' },
  { op: 'readAllPluginData', id: '0:1', field: 7 },
  { op: 'hasPluginData', id: '0:1', field: 'webCitation' },
  { op: 'withPluginData', id: '0:1' },
  { op: 'withPluginData', field: 'nope' },
  { op: 'withPluginData', id: '0:1', field: 'nope' },
  { op: 'withPluginData', id: 'missing', field: 'nope' },
  { op: 'withPluginData', id: '0:1', field: 'textDirection', value: 3 },
  { op: 'withPluginData', id: '0:1', field: 'textDirection', value: 'LTR' },
  { op: 'withPluginData', id: '0:1', field: 'textDirection', value: 'sideways' },
  { op: 'withPluginData', id: '0:1', field: 'textDirection' },
  { op: 'withPluginData', id: '0:1', field: 'icon', value: null },
  { op: 'withAllPluginData', id: '0:1', field: 'okhcl' },
  { op: 'withAllPluginData', id: '0:1', field: 'okhcl', values: 'x' },
  { op: 'withAllPluginData', id: 'missing', field: 'nope', values: [] },
  { op: 'withAllPluginData', id: 'missing', field: 'nope', values: [1] },
  { op: 'withAllPluginData', id: '0:1', field: 'nodeType', values: ['SCRIPT', 2] },
  { op: 'withAllPluginData', id: '0:1', field: 'nodeType', values: ['SCRIPT', 'FRAME'] },
  { op: 'withoutPluginData', id: '0:1', fields: ['icon', 'nope'] },
  { op: 'withoutPluginData', id: '0:1', fields: 'icon' },
  { op: 'withoutPluginData', id: '0:1' },
  { op: 'withIconTint', id: '0:1' },
  { op: 'withIconTint', id: '0:1', paints: ['fill', 'glow'] },
  { op: 'withIconTint', id: 'missing', paints: ['fill', 'glow'] },
  { op: 'layerPath' },
  { op: 'layerPath', rootId: '0:1' },
  { op: 'layerPath', rootId: 'missing', id: 'missing' },
  { op: 'findLayerByPath', rootId: '0:1' },
  { op: 'findLayerByPath', path: '' },
  { op: 'findLayerByPath', rootId: 'missing', path: 'Page 1' },
  { op: 'iconNames', ids: ['0:1', 'missing'] },
  { op: 'iconNames', ids: 'x' },
  { op: 'iconNames', ids: null },
  { op: 'writeStatusWorkflow' },
  { op: 'writeDesignMemory' },
  { op: 'getFillOkHCL', id: '0:1' },
  { op: 'getStrokeOkHCL', id: '0:1', index: 'x' },
  { op: 'getFillOkHCL', id: '0:1', index: { $num: 'NaN' } },
  { op: 'clearNodeFillOkHCL', id: '0:1', index: { $num: 'Infinity' } }
]

const layers: unknown[] = [
  { op: 'createNode', type: 'SECTION', parent: '0:2', overrides: { name: 'Section', status: 'draft' } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: 'Frame', status: 'completed' } },
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Frame', status: 'ready-for-dev' } },
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Frame' } },
  { op: 'createNode', type: 'COMPONENT_SET', parent: '0:2', overrides: { name: 'A/B#%' } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:7', overrides: { name: 'Variant' } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Lone' } },
  { op: 'createNode', type: 'INSTANCE', parent: '0:4', overrides: { componentId: '0:8' } },
  { op: 'createNode', type: 'INSTANCE', parent: '0:2', overrides: { componentId: '0:9' } },
  { op: 'createNode', type: 'TEXT', parent: '0:4', overrides: { fontFamily: 'Figma Hand', fontSize: 20 } },
  { op: 'createNode', type: 'FRAME', parent: '0:4', overrides: { status: 'in-review', name: 'Inner' } }
]
const ids = Array.from({ length: 14 }, (_, i) => `0:${i + 1}`)

const writes: unknown[] = [
  ...layers,
  ...probe(ids),
  ...WORKFLOWS.flatMap((workflow) => [{ op: 'writeStatusWorkflow', workflow }, ...probe(ids.slice(0, 6))]),
  ...MEMORIES.flatMap((memory) => [{ op: 'writeDesignMemory', memory }, { op: 'readDesignMemory' }]),
  { op: 'writeDesignMemory', memory: null },
  { op: 'readDesignMemory' },
  ...BEHAVIOURS.flatMap((behaviour) => [
    { op: 'withBehaviour', id: '0:7', behaviour },
    { op: 'withBehaviour', id: '0:9', behaviour }
  ]),
  { op: 'withBehaviour', id: '0:7', behaviour: null },
  { op: 'updateNode', id: '0:7', changes: { pluginData: [{ pluginId: 'open-pencil', key: 'behaviour', value: STORED.behaviour?.[1] ?? '' }] } },
  { op: 'hasBehaviour', id: '0:10' },
  { op: 'hasBehaviour', id: '0:11' },
  ...ICONS.map((icon) => ({ op: 'withIcon', id: '0:5', icon })),
  ...Object.entries(STORED).flatMap(([field, values]) =>
    values.flatMap((value) => [
      { op: 'updateNode', id: '0:5', changes: { pluginData: [{ pluginId: 'pairdraw', key: field, value }, { pluginId: 'other', key: field, value }] } },
      { op: 'readPluginData', id: '0:5', field },
      { op: 'readAllPluginData', id: '0:5', field },
      { op: 'hasPluginData', id: '0:5', field },
      { op: 'withPluginData', id: '0:5', field, value: 'x' },
      { op: 'withoutPluginData', id: '0:5', fields: [field === 'comments' ? 'icon' : field] }
    ])
  ),
  { op: 'iconNames', ids: ['0:5', '0:5', '0:4'] },
  {
    op: 'updateNode',
    id: '0:5',
    changes: {
      pluginData: (STORED.okhcl ?? []).map((value, i) => ({ pluginId: i % 3 === 2 ? 'open-pencil' : 'pairdraw', key: 'okhcl', value }))
    }
  },
  { op: 'getNodeOkHCLPayloads', id: '0:5' },
  ...[0, 1, 2, -1].flatMap((index) => [
    { op: 'getFillOkHCL', id: '0:5', index },
    { op: 'getStrokeOkHCL', id: '0:5', index },
    { op: 'clearNodeFillOkHCL', id: '0:5', index },
    { op: 'clearNodeStrokeOkHCL', id: '0:5', index }
  ])
]

/** Nodes whose fields were restored away: the TS functions throw or read `undefined`. */
const restored: unknown[] = [
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Frame' } },
  { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { name: 'Frame' } },
  { op: 'restoreNodeProperties', id: '0:3', changes: {}, absent: ['pluginData', 'name', 'strokes', 'fontSize', 'fontFamily', 'status'] },
  { op: 'restoreNodeProperties', id: '0:1', changes: {}, absent: ['pluginData'] },
  ...probe(['0:1', '0:2', '0:3', '0:4']),
  { op: 'layerPath', rootId: '0:1', id: '0:4' },
  { op: 'findLayerByPath', rootId: '0:2', path: 'Frame' },
  { op: 'withPluginData', id: '0:3', field: 'icon', value: { name: 'mdi:cat' } },
  { op: 'withoutPluginData', id: '0:3', fields: [] },
  { op: 'withIcon', id: '0:3', icon: null },
  { op: 'writeStatusWorkflow', workflow: WORKFLOWS[0] },
  { op: 'writeDesignMemory', memory: null }
]

export const HAND_SCRIPTS: unknown[][] = [argumentErrors, [...layers, ...argumentErrors], writes, restored]
