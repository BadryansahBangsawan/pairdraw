/**
 * Writes `e7/inputs.jsonl` for the E7 driver (`../e7.ts`): one
 * `{"fn":"runEditorE7Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts, one or more per operation group, reaching every branch of the variable
 *    and design memory actions and every argument error the driver and the editor throw;
 * 2. generated scripts (mulberry32, seed `SEED`): a document of collections, variables, bound
 *    layers and node modes, then random editor variable operations, undo and redo, each script
 *    ending with the variables, the editor state and the events.
 *
 * No script reaches an auto-layout parent (slice E2), binds a font family (slice E6) or an icon
 * name, or removes a collection or variable that `editorAddCollection` / `editorAddVariable` added
 * (the TS undo steps of those hold the live object and share it with the graph; the Rust steps
 * hold a copy). The output is a pure function of this file: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/core-engine/e7/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const SEED = 20261214
const GENERATED = 220
const GENERATED_LENGTH = 26

type Op = Record<string, unknown>

const P = '0:2'
const rgb = (r: number, g: number, b: number, a = 1): Op => ({ r, g, b, a })
const END: Op[] = [
  { op: 'variablesState' },
  { op: 'editorState' },
  { op: 'editorEventLog' },
  { op: 'editorEvents' },
  { op: 'editorVariableCounts' },
  { op: 'editorDesignMemory' }
]

const collection = (id: string, name: string, modes: Array<[string, string]>, extra: Op = {}): Op => ({
  op: 'addCollection',
  collection: {
    id,
    name,
    modes: modes.map(([modeId, modeName]) => ({ modeId, name: modeName })),
    defaultModeId: modes[0][0],
    variableIds: [],
    ...extra
  }
})
const variable = (
  id: string,
  coll: string,
  type: string,
  valuesByMode: Op,
  extra: Op = {}
): Op => ({
  op: 'addVariable',
  variable: {
    id,
    name: id,
    type,
    collectionId: coll,
    valuesByMode,
    description: '',
    hiddenFromPublishing: false,
    ...extra
  }
})
const node = (type: string, parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type, parent, overrides })
const rect = (parent: string, x: number, y: number, extra: Op = {}): Op =>
  node('RECTANGLE', parent, { x, y, width: 20, height: 10, ...extra })
const bind = (nodeId: string, field: string, variableId: string): Op => ({
  op: 'bindVariable',
  nodeId,
  field,
  variableId
})
const solid = (r: number, g: number, b: number): Op => ({
  type: 'SOLID',
  color: rgb(r, g, b),
  opacity: 1,
  visible: true
})
const stroke = (r: number, g: number, b: number): Op => ({
  type: 'SOLID',
  color: rgb(r, g, b),
  opacity: 1,
  visible: true,
  weight: 1,
  align: 'CENTER'
})
const iconData = (name: string): Op => ({ pluginId: 'pairdraw', key: 'icon', value: JSON.stringify({ name }) })
const tintData = (paints: string[]): Op => ({ pluginId: 'pairdraw', key: 'iconTint', value: JSON.stringify(paints) })
const shadow = (radius: number): Op => ({
  type: 'DROP_SHADOW',
  color: rgb(0, 0, 0, 0.5),
  offset: { x: 1, y: 2 },
  radius,
  spread: 0,
  visible: true,
  blendMode: 'NORMAL'
})

/** Collection `c1` (modes `m1` Light, `m2` Dark) with a variable of each type, and `c2` (`n1`). */
const BASE: Op[] = [
  { op: 'editorCreate' },
  collection('c1', 'Theme', [
    ['m1', 'Light'],
    ['m2', 'Dark']
  ]),
  collection('c2', 'Size', [['n1', 'Default']]),
  variable('v1', 'c1', 'FLOAT', { m1: 10, m2: 20 }),
  variable('v2', 'c1', 'COLOR', { m1: rgb(1, 0, 0), m2: rgb(0, 0, 1) }),
  variable('v3', 'c1', 'STRING', { m1: 'Hello', m2: 'Bye' }),
  variable('v4', 'c1', 'BOOLEAN', { m1: true, m2: false }),
  variable('v5', 'c1', 'FLOAT', { m1: { aliasId: 'v1' }, m2: 5 }),
  variable('w1', 'c2', 'FLOAT', { n1: 8 })
]

/** Layers `0:3` to `0:7`, bound to the variables above (ids follow `createNode` order). */
const BOUND: Op[] = [
  rect(P, 0, 0, { fills: [solid(0, 1, 0)], effects: [shadow(4)] }),
  node('TEXT', P, { x: 0, y: 40, width: 80, height: 20, text: 'Plain' }),
  rect(P, 40, 0),
  rect(P, 80, 0, { opacity: 0.5 }),
  rect(P, 120, 0),
  bind('0:3', 'width', 'v1'),
  bind('0:3', 'fills/0/color', 'v2'),
  bind('0:3', 'effects/0/radius', 'v1'),
  bind('0:4', 'text', 'v3'),
  bind('0:4', 'visible', 'v4'),
  bind('0:5', 'height', 'v5'),
  bind('0:6', 'opacity', 'w1'),
  bind('0:7', 'x', 'v1')
]

const readOnlyOps: Op[] = [{ op: 'setReadOnly', readOnly: true }]

const MEMORY = {
  version: 1,
  colors: { fromSystem: false, values: ['#FF0000', '#00FF00'], enforce: 'warn' },
  fonts: { fromSystem: true, values: ['Inter'], enforce: 'refuse' },
  fontSizes: { fromSystem: false, values: [12, 14, 16], enforce: 'off' },
  spacing: { fromSystem: false, values: [4, 8], enforce: 'warn' },
  radius: { fromSystem: false, values: [0, 4], enforce: 'warn' },
  decisions: [{ id: 'd1', text: 'Use red', author: 'person' }],
  examples: [{ nodeId: '0:3' }]
}

const HAND: Op[][] = [
  // no editor: arguments are read first, then the editor is looked up
  [
    { op: 'editorRenameCollection', id: 'c1', name: 'x' },
    { op: 'editorRenameCollection', id: 'c1' },
    { op: 'editorAddCollection', collection: { id: 'x' } },
    { op: 'editorAddCollection', collection: collection('c9', 'N', [['k1', 'K']]).collection },
    { op: 'editorRemoveCollection', id: 'c1' },
    { op: 'editorAddVariable', variable: 3 },
    { op: 'editorRemoveVariable', id: 'v1' },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: ['a'] },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: 'a' },
    { op: 'editorDuplicateVariable', id: 'v1', name: 'n' },
    { op: 'editorRenameVariable', id: 'v1', name: 'n' },
    { op: 'editorAddMode', collectionId: 'c1' },
    { op: 'editorAddMode', collectionId: 'c1', name: 4 },
    { op: 'editorRemoveMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorRenameMode', collectionId: 'c1', modeId: 'm1', name: 'x' },
    { op: 'editorSetDefaultMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorDuplicateMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 1 },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: null },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: {} },
    { op: 'editorUpdateVariableToken', id: 'v1' },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorSetModeAttribute', collectionId: 'c1' },
    { op: 'editorRefreshVariables' },
    { op: 'editorRefreshVariables', variables: ['a'], subtrees: ['b'] },
    { op: 'editorVariableCounts' },
    { op: 'editorSetDesignMemory', memory: null },
    { op: 'editorSetDesignMemory' },
    { op: 'editorDesignMemory' },
    ...END
  ],
  // argument errors with an editor
  [
    { op: 'editorCreate' },
    { op: 'editorRenameCollection', name: 'x' },
    { op: 'editorRenameCollection', id: 3, name: 'x' },
    { op: 'editorRemoveCollection' },
    { op: 'editorAddCollection', collection: 'c' },
    { op: 'editorAddCollection', collection: { id: 'c9', name: 'N', modes: [], defaultModeId: 'k', variableIds: 'x' } },
    { op: 'editorAddVariable', variable: { id: 'v9' } },
    { op: 'editorAddVariable', variable: { id: 'v9', name: 'n', type: 'BLOB', collectionId: 'c1', valuesByMode: {}, description: '', hiddenFromPublishing: false } },
    { op: 'editorRemoveVariable', id: [] },
    { op: 'editorSetVariableOrder', order: [] },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: [1] },
    { op: 'editorDuplicateVariable', id: 'v1' },
    { op: 'editorDuplicateVariable', name: 'x' },
    { op: 'editorRenameVariable', id: 'v1' },
    { op: 'editorAddMode' },
    { op: 'editorAddMode', collectionId: 'c1', name: null },
    { op: 'editorRemoveMode', collectionId: 'c1' },
    { op: 'editorRenameMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorSetDefaultMode', modeId: 'm1' },
    { op: 'editorDuplicateMode', collectionId: 'c1' },
    { op: 'editorSetActiveMode', collectionId: 'c1' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: [] },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: { aliasId: 3 } },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 1, coalesceKey: 4 },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: [] },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: null },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { unit: 4 } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { description: false } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { scopes: 'ALL' } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { expressions: [] } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { codeSyntax: 'x' } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { hiddenFromPublishing: 'no' } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { hiddenFromPublishing: { $undefined: true } } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { name: 'x' } },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm1', condition: 3 },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: [] },
    { op: 'editorRefreshVariables', variables: 'x' },
    { op: 'editorRefreshVariables', subtrees: [4] },
    { op: 'editorRefreshVariables', variables: [], subtrees: [] },
    { op: 'editorSetDesignMemory', memory: 'x' },
    { op: 'editorSetDesignMemory', memory: [] },
    { op: 'editorSetDesignMemory', memory: 3 },
    { op: 'editorSetDesignMemory', memory: null, label: 5 },
    { op: 'editorSetDesignMemory' },
    ...END
  ],
  // collections: add, rename, remove with bound layers, node modes and the active mode
  [
    ...BASE,
    ...BOUND,
    { op: 'editorRenameCollection', id: 'c1', name: 'Brand' },
    { op: 'editorRenameCollection', id: 'missing', name: 'Nothing' },
    { op: 'editorAddCollection', collection: collection('c3', 'Spacing', [['s1', 'S'], ['s2', 'L']]).collection },
    { op: 'editorAddCollection', collection: collection('c4', 'Extra', [['e1', 'E']], { modeAttribute: 'data-extra' }).collection },
    { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'updateNode', id: '0:5', changes: { variableModes: { c1: 'm1' } } },
    { op: 'editorRemoveCollection', id: 'c1' },
    { op: 'editorRemoveCollection', id: 'missing' },
    { op: 'variablesState' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    ...END
  ],
  // collection removal under an instance: bindings and overrides come back
  [
    ...BASE,
    node('COMPONENT', P, { width: 100, height: 100 }),
    rect('0:3', 0, 0),
    bind('0:4', 'width', 'v1'),
    { op: 'createInstance', componentId: '0:3', parent: P },
    { op: 'editorGetChildren', id: '0:5' },
    { op: 'editorRemoveCollection', id: 'c1' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'redoAction' },
    { op: 'undoAction' },
    ...END
  ],
  // variables: add, remove (bound layers and binding scales), order, duplicate, rename
  [
    ...BASE,
    ...BOUND,
    { op: 'editorAddVariable', variable: variable('v9', 'c1', 'FLOAT', { m1: 1, m2: 2 }).variable },
    { op: 'editorAddVariable', variable: variable('v10', 'ghost', 'FLOAT', { m1: 1 }).variable },
    { op: 'editorRemoveVariable', id: 'v1' },
    { op: 'editorRemoveVariable', id: 'missing' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'variablesState' },
    { op: 'redoAction' },
    { op: 'undoAction' },
    { op: 'editorRemoveVariable', id: 'w1' },
    { op: 'editorRemoveVariable', id: 'v9' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    ...END
  ],
  [
    ...BASE,
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: ['v3', 'v1'] },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: ['v3', 'v1'] },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: ['v1', 'v2', 'v3', 'v4', 'v5'] },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: ['v5', 'zz', 'v5', 'w1', 'v4'] },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: [] },
    { op: 'editorSetVariableOrder', collectionId: 'missing', order: ['v1'] },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    ...END
  ],
  [
    ...BASE,
    { op: 'editorUpdateVariableToken', id: 'v2', patch: { description: 'brand', scopes: ['ALL_FILLS'], codeSyntax: { WEB: '--brand' } } },
    { op: 'editorDuplicateVariable', id: 'v2', name: 'v2 copy' },
    { op: 'editorDuplicateVariable', id: 'v1', name: 'v1 copy' },
    { op: 'editorDuplicateVariable', id: 'v1', name: 'v1 again' },
    { op: 'editorDuplicateVariable', id: 'missing', name: 'x' },
    { op: 'editorDuplicateVariable', id: 'ghostvar', name: 'x' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    { op: 'editorRenameVariable', id: 'v1', name: 'Renamed' },
    { op: 'editorRenameVariable', id: 'missing', name: 'x' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END
  ],
  [
    ...BASE,
    variable('orphan', 'ghost', 'FLOAT', { m1: 1 }),
    { op: 'editorDuplicateVariable', id: 'orphan', name: 'copy' },
    { op: 'editorRenameVariable', id: 'orphan', name: 'Orphan' },
    ...END
  ],
  // modes
  [
    ...BASE,
    ...BOUND,
    { op: 'editorAddMode', collectionId: 'c1' },
    { op: 'editorAddMode', collectionId: 'c1', name: 'Custom' },
    { op: 'editorAddMode', collectionId: 'c1', name: '' },
    { op: 'editorAddMode', collectionId: 'missing' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'editorRenameMode', collectionId: 'c1', modeId: 'm2', name: 'Night' },
    { op: 'editorRenameMode', collectionId: 'c1', modeId: 'zz', name: 'x' },
    { op: 'editorRenameMode', collectionId: 'missing', modeId: 'm2', name: 'x' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'editorDuplicateMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorDuplicateMode', collectionId: 'c1', modeId: 'zz' },
    { op: 'editorDuplicateMode', collectionId: 'missing', modeId: 'm2' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END
  ],
  [
    ...BASE,
    ...BOUND,
    { op: 'updateNode', id: '0:3', changes: { variableModes: { c1: 'm2' } } },
    { op: 'updateNode', id: '0:4', changes: { variableModes: { c1: 'm2', c2: 'n1' } } },
    { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorRemoveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorRemoveMode', collectionId: 'c1', modeId: 'zz' },
    { op: 'editorRemoveMode', collectionId: 'c2', modeId: 'n1' },
    { op: 'editorRemoveMode', collectionId: 'missing', modeId: 'm1' },
    { op: 'variablesState' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'redoAction' },
    { op: 'undoAction' },
    { op: 'editorSetDefaultMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'variablesState' },
    { op: 'editorRemoveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'editorSetDefaultMode', collectionId: 'c1', modeId: 'missing' },
    { op: 'editorSetDefaultMode', collectionId: 'missing', modeId: 'm1' },
    { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorSetActiveMode', collectionId: 'missing', modeId: 'm1' },
    ...END
  ],
  [
    ...BASE,
    ...BOUND,
    { op: 'editorSetDefaultMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorSetDefaultMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    { op: 'editorRemoveMode', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    ...END
  ],
  // values: bound layers follow, expressions follow the value, edits coalesce
  [
    ...BASE,
    ...BOUND,
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { expressions: { m1: { css: '0.625rem', resolved: 10 }, m2: { css: 'clamp(1px, 2px, 3px)' } }, unit: 'rem' } },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 30 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm2', value: { aliasId: 'v5' } },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: { aliasId: 'w1' } },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm3', value: 7 },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: '2', value: 2 },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: '1', value: 1 },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    { op: 'editorUpdateVariableValue', id: 'missing', modeId: 'm1', value: 1 },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 100, coalesceKey: 'drag' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 101, coalesceKey: 'drag' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 102, coalesceKey: 'drag' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 103, coalesceKey: 'other' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    ...END
  ],
  // bound layers: numbers, scales, text, visibility, colour, effects, opacity clamp, instances
  [
    ...BASE,
    ...BOUND,
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 55 },
    { op: 'editorUpdateVariableValue', id: 'v2', modeId: 'm1', value: rgb(0.2, 0.4, 0.6, 0.8) },
    { op: 'editorUpdateVariableValue', id: 'v3', modeId: 'm1', value: 'Changed' },
    { op: 'editorUpdateVariableValue', id: 'v4', modeId: 'm1', value: false },
    { op: 'editorUpdateVariableValue', id: 'w1', modeId: 'n1', value: 9 },
    { op: 'editorUpdateVariableValue', id: 'v5', modeId: 'm1', value: 3 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorUpdateVariableValue', id: 'w1', modeId: 'n1', value: -5 },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorUpdateVariableValue', id: 'v3', modeId: 'm1', value: 12.5 },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorUpdateVariableValue', id: 'v3', modeId: 'm1', value: true },
    { op: 'editorUpdateVariableValue', id: 'v4', modeId: 'm1', value: 'off' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 'text' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: { expression: 'FORMULA', type: 'FLOAT', value: { kind: 'literal', value: 3 } } },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    ...END
  ],
  // text layers: character bindings follow the variables
  [
    ...BASE,
    node('TEXT', P, {
      x: 0,
      y: 0,
      width: 100,
      height: 20,
      text: 'Hello',
      fontSize: 14,
      styleRuns: [
        { start: 0, length: 2, style: { fontSize: 14, boundVariables: { fontSize: 'v1' }, variableBindingScales: { fontSize: 2 } } },
        { start: 2, length: 3, style: { fontWeight: 400, boundVariables: { fontWeight: 'v1', lineHeight: 'v5', letterSpacing: 'w1' } } }
      ]
    }),
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 18 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorUpdateVariableValue', id: 'v5', modeId: 'm1', value: 24 },
    { op: 'editorUpdateVariableValue', id: 'w1', modeId: 'n1', value: 2 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 18 },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    ...END
  ],
  // shadow and layout grid bindings, effects colour
  [
    ...BASE,
    variable('v6', 'c1', 'COLOR', { m1: rgb(1, 1, 0, 0.4), m2: rgb(0, 1, 1) }),
    variable('v7', 'c1', 'FLOAT', { m1: 6, m2: 12 }),
    rect(P, 0, 0, {
      effects: [shadow(2), shadow(3)],
      layoutGrids: [{ pattern: 'COLUMNS', sectionSize: 10, visible: true, color: rgb(1, 0, 0, 0.1), alignment: 'STRETCH', gutterSize: 4, count: 3, offset: 0 }]
    }),
    bind('0:3', 'effects/0/color', 'v6'),
    bind('0:3', 'effects/1/radius', 'v7'),
    bind('0:3', 'effects/1/offsetX', 'v7'),
    bind('0:3', 'layoutGrids/0/count', 'v7'),
    bind('0:3', 'layoutGrids/0/gutterSize', 'v1'),
    { op: 'editorUpdateVariableValue', id: 'v6', modeId: 'm1', value: rgb(0.5, 0.5, 0.5, 0.9) },
    { op: 'editorUpdateVariableValue', id: 'v7', modeId: 'm1', value: 9.4 },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: -3 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    ...END
  ],
  // an instance that overrides a bound width keeps it; the one that does not follows
  [
    ...BASE,
    node('COMPONENT', P, { width: 100, height: 100 }),
    rect('0:3', 0, 0),
    bind('0:4', 'width', 'v1'),
    bind('0:4', 'height', 'v1'),
    { op: 'createInstance', componentId: '0:3', parent: P },
    { op: 'createInstance', componentId: '0:3', parent: P },
    { op: 'updateNode', id: '0:7', changes: { width: 33 } },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 60 },
    { op: 'editorGetChildren', id: '0:5' },
    { op: 'editorGetChildren', id: '0:6' },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorGetChildren', id: '0:5' },
    { op: 'undoAction' },
    ...END
  ],
  // token fields
  [
    ...BASE,
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { unit: 'rem' } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { scopes: ['ALL_SCOPES'], codeSyntax: { WEB: '--x', ANDROID: 'x' }, description: 'size', hiddenFromPublishing: true } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { unit: { $undefined: true }, description: { $undefined: true } } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { expressions: { m1: { css: 'calc(1px + 2px)' } } } },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: {} },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { scopes: { $undefined: true }, codeSyntax: { $undefined: true }, expressions: { $undefined: true } } },
    { op: 'editorUpdateVariableToken', id: 'missing', patch: { unit: 'px' } },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    ...END
  ],
  // the variable is removed before its token undo runs
  [
    ...BASE,
    { op: 'editorUpdateVariableToken', id: 'v4', patch: { description: 'flag' } },
    { op: 'editorRemoveVariable', id: 'v4' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    ...END
  ],
  // expressions follow a number and drop their resolved value otherwise
  [
    ...BASE,
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { expressions: { m1: { css: '1rem', resolved: 16 } } } },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 20 },
    { op: 'variablesState' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: { aliasId: 'w1' } },
    { op: 'variablesState' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm2', value: 33 },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    ...END
  ],
  // mode conditions and attributes
  [
    ...BASE,
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm2', condition: '  [data-theme="dark"] ' },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm2', condition: '[data-theme="dark"]' },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm1', condition: '' },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm1', condition: '   ' },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm1' },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'zz', condition: 'x' },
    { op: 'editorSetModeCondition', collectionId: 'missing', modeId: 'm1', condition: 'x' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: 'data-theme' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: ' data-theme ' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: '1bad' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: 'has space' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: 'a'.repeat(101) },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: 'a'.repeat(100) },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: '_ok-1' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: 'é' },
    { op: 'editorSetModeAttribute', collectionId: 'c1' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: '' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: '_ok-1' },
    { op: 'editorSetModeAttribute', collectionId: 'missing', name: 'x' },
    { op: 'variablesState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    { op: 'redoAction' },
    { op: 'variablesState' },
    ...END
  ],
  // refreshVariables: a scope of variables (with aliases) or of subtrees
  [
    ...BASE,
    ...BOUND,
    { op: 'updateVariable', id: 'v1', mutator: 'setValue', modeId: 'm1', value: 99 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorRefreshVariables', variables: ['v1'] },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'updateVariable', id: 'w1', mutator: 'setValue', modeId: 'n1', value: 1 },
    { op: 'editorRefreshVariables', subtrees: ['0:6'] },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorRefreshVariables', subtrees: [P] },
    { op: 'editorRefreshVariables', subtrees: ['missing'] },
    { op: 'editorRefreshVariables', variables: ['missing'] },
    { op: 'editorRefreshVariables', variables: [] },
    { op: 'editorRefreshVariables' },
    { op: 'editorState' },
    ...END
  ],
  // design memory
  [
    { op: 'editorCreate' },
    { op: 'editorDesignMemory' },
    { op: 'editorSetDesignMemory', memory: MEMORY },
    { op: 'editorDesignMemory' },
    { op: 'editorSetDesignMemory', memory: { ...MEMORY, colors: { fromSystem: true, values: ['#0000FF'], enforce: 'refuse' } }, label: 'Tune colors' },
    { op: 'editorDesignMemory' },
    { op: 'editorState' },
    { op: 'editorSetDesignMemory', memory: { version: 2 } },
    { op: 'editorDesignMemory' },
    { op: 'editorSetDesignMemory', memory: {} },
    { op: 'editorSetDesignMemory', memory: null },
    { op: 'editorDesignMemory' },
    { op: 'editorSetDesignMemory', memory: null, label: '' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorDesignMemory' },
    { op: 'undoAction' },
    { op: 'editorDesignMemory' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorDesignMemory' },
    { op: 'undoAction' },
    { op: 'editorDesignMemory' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'editorDesignMemory' },
    { op: 'editorState' },
    { op: 'getNode', id: '0:1' },
    ...END
  ],
  // design memory keeps the other plugin data on the document node
  [
    { op: 'editorCreate' },
    { op: 'updateNode', id: '0:1', changes: { pluginData: [{ pluginId: 'other', key: 'k', value: 'v' }, { pluginId: 'pairdraw', key: 'comments', value: '[]' }] } },
    { op: 'editorSetDesignMemory', memory: MEMORY },
    { op: 'getNode', id: '0:1' },
    { op: 'updateNode', id: '0:1', changes: { pluginData: [{ pluginId: 'other', key: 'k', value: 'v2' }] } },
    { op: 'undoAction' },
    { op: 'getNode', id: '0:1' },
    { op: 'redoAction' },
    { op: 'getNode', id: '0:1' },
    { op: 'editorDesignMemory' },
    ...END
  ],
  // read-only: edits are refused, reads and refreshes still work
  [
    ...BASE,
    ...BOUND,
    { op: 'editorRenameCollection', id: 'c1', name: 'Before' },
    ...readOnlyOps,
    { op: 'editorAddCollection', collection: collection('c9', 'N', [['k1', 'K']]).collection },
    { op: 'editorRenameCollection', id: 'c1', name: 'After' },
    { op: 'editorRemoveCollection', id: 'c1' },
    { op: 'editorAddVariable', variable: variable('v9', 'c1', 'FLOAT', { m1: 1 }).variable },
    { op: 'editorRemoveVariable', id: 'v1' },
    { op: 'editorSetVariableOrder', collectionId: 'c1', order: ['v3'] },
    { op: 'editorDuplicateVariable', id: 'v1', name: 'x' },
    { op: 'editorRenameVariable', id: 'v1', name: 'x' },
    { op: 'editorAddMode', collectionId: 'c1' },
    { op: 'editorRemoveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorRenameMode', collectionId: 'c1', modeId: 'm2', name: 'x' },
    { op: 'editorSetDefaultMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorDuplicateMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 2 },
    { op: 'editorUpdateVariableToken', id: 'v1', patch: { unit: 'px' } },
    { op: 'editorSetModeCondition', collectionId: 'c1', modeId: 'm1', condition: 'x' },
    { op: 'editorSetModeAttribute', collectionId: 'c1', name: 'data-x' },
    { op: 'editorSetDesignMemory', memory: MEMORY },
    { op: 'editorRefreshVariables', variables: ['v1'] },
    { op: 'editorVariableCounts' },
    { op: 'editorDesignMemory' },
    { op: 'undoAction' },
    { op: 'setReadOnly', readOnly: false },
    { op: 'undoAction' },
    { op: 'editorSetDesignMemory', memory: MEMORY },
    ...END
  ],
  // icon colour: tinted paths follow, others keep their own colour; one undo step
  [
    { op: 'editorCreate' },
    { op: 'editorSetIconColor', frameId: 'missing', r: 1, g: 0, b: 0, a: 1 },
    { op: 'editorSetIconColor', r: 1, g: 0, b: 0, a: 1 },
    { op: 'editorSetIconColor', frameId: P, g: 0, b: 0, a: 1 },
    { op: 'editorSetIconColor', frameId: P, r: 1, g: 'x', b: 0, a: 1 },
    { op: 'editorSetIconColor', frameId: P, r: 1, g: 0, b: 0 },
    node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
    node('VECTOR', '0:3', { width: 24, height: 24, fills: [solid(0, 0, 0)], pluginData: [tintData(['fill'])] }),
    node('VECTOR', '0:3', { width: 24, height: 24, fills: [], strokes: [stroke(0, 0, 0)], pluginData: [tintData(['stroke'])] }),
    node('VECTOR', '0:3', { width: 24, height: 24, fills: [solid(0, 0, 0), solid(1, 1, 1)], strokes: [stroke(0, 0, 0)], pluginData: [tintData(['fill', 'stroke'])] }),
    node('VECTOR', '0:3', { width: 24, height: 24, fills: [solid(0.3, 0.3, 0.3)] }),
    node('VECTOR', '0:3', { width: 24, height: 24, fills: [], pluginData: [tintData(['fill', 'stroke'])] }),
    { op: 'editorSetIconColor', frameId: '0:3', r: 0.2, g: 0.4, b: 0.6, a: 0.5 },
    { op: 'editorGetChildren', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorSetIconColor', frameId: '0:3', r: 1, g: 1, b: 1, a: 1 },
    { op: 'editorSetIconColor', frameId: '0:3', r: 1, g: 1, b: 1, a: 1 },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorSetIconColor', frameId: P, r: 0, g: 0, b: 0, a: 1 },
    { op: 'setReadOnly', readOnly: true },
    { op: 'editorSetIconColor', frameId: '0:3', r: 0, g: 0, b: 0, a: 1 },
    ...END
  ],
  // a failing step: the update throws inside an editor action
  [
    ...BASE,
    { op: 'updateVariable', id: 'v1', mutator: 'throws' },
    { op: 'editorRenameVariable', id: 'v1', name: 'x' },
    { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 3 },
    { op: 'editorState' },
    ...END
  ],
  // deleted variables and collections are not counted
  [
    ...BASE,
    variable('dead', 'c1', 'FLOAT', { m1: 1 }, { deleted: true }),
    collection('dc', 'Dead', [['d1', 'D']], { deleted: true }),
    { op: 'editorVariableCounts' },
    { op: 'editorRenameVariable', id: 'dead', name: 'Zombie' },
    { op: 'editorRemoveVariable', id: 'dead' },
    { op: 'editorRemoveCollection', id: 'dc' },
    { op: 'editorVariableCounts' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'variablesState' },
    ...END
  ],
  // a variable bound on a deleted scale record keeps its scale through remove and undo
  [
    ...BASE,
    rect(P, 0, 0),
    bind('0:3', 'width', 'v1'),
    { op: 'updateNode', id: '0:3', changes: { variableBindingScales: { width: 2, height: { $undefined: true } } } },
    { op: 'editorRemoveVariable', id: 'v1' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorRemoveCollection', id: 'c1' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    ...END
  ]
]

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


// --- lint -------------------------------------------------------------------------------------

const SRC = (id: string): Op => ({
  drawio: null,
  editedFields: [],
  fig: {
    componentPropAssignments: [],
    derivedSymbolData: [],
    derivedSymbolDataLayoutVersion: null,
    layout: null,
    rawNodeFields: {},
    rawSize: null,
    rawTransform: null,
    symbolOverrides: [],
    uniformScaleFactor: null
  },
  format: null,
  id,
  orderKey: null
})

/** A graph built without an editor: layers get ids `0:3`, `0:4`, ... under the page `0:2`. */
class Doc {
  ops: Op[] = []
  private next = 3
  add(type: string, parent: string, overrides: Op = {}): string {
    this.ops.push(node(type, parent, overrides))
    return `0:${this.next++}`
  }
}

const lint = (args: Op = {}): Op => ({ op: 'lint', ...args })
const shadowFx = (visible = true, radius = 3): Op => ({ ...shadow(radius), visible })
const styleLayer = (d: Doc, type: string, id: string): string =>
  d.add('RECTANGLE', P, { name: `Style ${id}`, sharedStyleType: type, source: SRC(id) })
const gradient: Op = {
  type: 'GRADIENT_LINEAR',
  visible: true,
  opacity: 1,
  color: rgb(0, 0, 0),
  gradientStops: [],
  gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
}

const ALL_RULES = [
  'no-default-names',
  'prefer-auto-layout',
  'consistent-spacing',
  'consistent-radius',
  'touch-target-size',
  'text-style-required',
  'min-text-size',
  'no-hidden-layers',
  'no-deeply-nested',
  'no-empty-frames',
  'pixel-perfect',
  'no-groups',
  'effect-style-required',
  'no-mixed-styles',
  'no-detached-instances'
]
const allOn = (severity = 'warning'): Op => ({
  rules: Object.fromEntries(ALL_RULES.map((id) => [id, severity]))
})
const configOf = (id: string, severity: string, options?: Op): Op => ({
  rules: { [id]: options ? { severity, options } : severity }
})

function lintHand(): Op[][] {
  const scripts: Op[][] = []
  // arguments and constructor errors
  scripts.push([
    lint({ preset: 3 }),
    lint({ preset: 'nope' }),
    lint({ preset: 'toString' }),
    lint({ rules: 'x' }),
    lint({ rules: [3] }),
    lint({ rules: ['nope'] }),
    lint({ rules: ['no-groups', 'nope'] }),
    lint({ config: 'x' }),
    lint({ config: [] }),
    lint({ config: { extends: 3 } }),
    lint({ config: { extends: [3] } }),
    lint({ config: { extends: 'nope' } }),
    lint({ config: { extends: ['recommended', 'nope'] } }),
    lint({ config: { rules: 'x' } }),
    lint({ config: { rules: [] } }),
    lint({ config: { rules: { 'no-groups': 3 } } }),
    lint({ config: { rules: { 'no-groups': [] } } }),
    lint({ config: { rules: { 'no-groups': {} } } }),
    lint({ config: { rules: { 'no-groups': { severity: 3 } } } }),
    lint({ config: { rules: { 'no-groups': { severity: 'info', options: 3 } } } }),
    lint({ config: { rules: { 'no-groups': { severity: 'info', options: [] } } } }),
    lint({ config: { rules: { 'no-groups': { severity: 'info', options: { a: 'x' } } } } }),
    lint({ config: { rules: { nope: 'info' } } }),
    lint({ config: { rules: { nope: 'off' } } }),
    lint({ rootIds: 'x' }),
    lint({ rootIds: [1] }),
    lint({ preset: null, rules: null, config: null, rootIds: null }),
    lint({ preset: '', config: { extends: '' } }),
    lint({ preset: 'recommended' }),
    lint({ preset: 'strict' }),
    lint({ preset: 'accessibility' }),
    lint({ config: { extends: [] } }),
    lint({ config: { extends: ['strict', 'accessibility'] } }),
    lint({ rules: [] }),
    lint({ rules: ['design-memory-colors', 'design-memory-radius'] }),
    lint({ config: { rules: { 'design-memory-fonts': 'error' } } }),
    lint({ rules: ['no-groups', 'no-groups'], config: configOf('no-groups', 'info') })
  ])
  // an empty document, pages and roots
  {
    const d = new Doc()
    d.ops.push({ op: 'addPage', name: 'Two' })
    scripts.push([
      ...d.ops,
      lint({ preset: 'recommended' }),
      lint({ ...allOn(), rootIds: ['missing'] }),
      lint({ ...allOn(), rootIds: [P, '0:1'] }),
      lint({ ...allOn(), rootIds: ['0:3'] })
    ])
  }
  // naming
  {
    const d = new Doc()
    const names = [
      'Frame 1',
      'frame',
      'FRAME   12',
      'Rectangle',
      'Ellipse 3',
      'Line',
      'Text',
      'Group 1',
      'Vector',
      'Polygon 2',
      'Star',
      'Section',
      'Component 4',
      'Instance',
      'Slice 9',
      'Frame 12',
      'Frame x',
      'Frames',
      'Frame 1a',
      'My Frame',
      'Rectangle ',
      'Rectangle ​1',
      ''
    ]
    for (const name of names)
      d.add('FRAME', P, { name, width: 30, height: 30, x: 0, y: 0, fills: [solid(1, 1, 1)] })
    d.add('RECTANGLE', P, { name: 'Rectangle 1', width: 10, height: 10 })
    d.add('RECTANGLE', P, { name: 'Rectangle 2', width: 23.9, height: 24 })
    d.add('ELLIPSE', P, { name: 'Ellipse 1', width: 20, height: 5 })
    d.add('LINE', P, { name: 'Line 1', width: 0, height: 0 })
    d.add('VECTOR', P, { name: 'Vector 1', width: 5, height: 5 })
    scripts.push([...d.ops, lint({ rules: ['no-default-names'], config: allOn() })])
  }
  // auto layout and spacing
  {
    const d = new Doc()
    const a = d.add('FRAME', P, { name: 'Row', width: 100, height: 40, fills: [solid(1, 1, 1)] })
    d.add('RECTANGLE', a, { name: 'a', width: 25, height: 25 })
    d.add('RECTANGLE', a, { name: 'b', width: 25, height: 25 })
    const b = d.add('FRAME', P, {
      name: 'Auto',
      width: 100,
      height: 40,
      fills: [solid(1, 1, 1)],
      layoutMode: 'HORIZONTAL',
      itemSpacing: 5,
      paddingTop: 7,
      paddingRight: 13,
      paddingBottom: 3,
      paddingLeft: 4
    })
    d.add('RECTANGLE', b, { name: 'c', width: 25, height: 25 })
    d.add('RECTANGLE', b, { name: 'd', width: 25, height: 25 })
    const c = d.add('COMPONENT', P, {
      name: 'Comp',
      width: 100,
      height: 40,
      layoutMode: 'VERTICAL',
      itemSpacing: 21,
      paddingTop: 0.5,
      paddingLeft: 99,
      paddingRight: 130,
      paddingBottom: -3
    })
    d.add('RECTANGLE', c, { name: 'e', width: 25, height: 25 })
    const e = d.add('COMPONENT', P, { name: 'Loose', width: 100, height: 40 })
    d.add('RECTANGLE', e, { name: 'f', width: 25, height: 25 })
    d.add('RECTANGLE', e, { name: 'g', width: 25, height: 25 })
    d.add('RECTANGLE', e, { name: 'h', width: 25, height: 25 })
    const rules = ['prefer-auto-layout', 'consistent-spacing']
    const both = (layout: Op | string, spacing: Op | string): Op => ({
      rules: { 'prefer-auto-layout': layout, 'consistent-spacing': spacing }
    })
    scripts.push([
      ...d.ops,
      lint({ rules, config: allOn() }),
      lint({
        rules,
        config: both({ severity: 'info', options: { minChildren: 3 } }, { severity: 'info', options: { base: 5 } })
      }),
      lint({
        rules,
        config: both({ severity: 'info', options: { minChildren: 0 } }, { severity: 'info', options: { base: 0 } })
      }),
      lint({ rules, config: configOf('consistent-spacing', 'info', { base: -2 }) }),
      lint({ rules, config: configOf('consistent-spacing', 'info', { base: 0.3 }) }),
      lint({ rules, config: both({ severity: 'off' }, 'off') }),
      lint({ preset: 'strict', rules })
    ])
  }
  // radius
  {
    const d = new Doc()
    for (const [radius, width, height] of [
      [5, 100, 100],
      [9999, 10, 10],
      [3, 6, 40],
      [0, 20, 20],
      [-1, 20, 20],
      [100, 50, 80],
      [7, 50, 14],
      [4, 20, 20],
      [31, 100, 100],
      [1, 100, 100]
    ] as const)
      d.add('RECTANGLE', P, { name: `r${radius}`, width, height, cornerRadius: radius })
    d.add('FRAME', P, { name: 'rf', width: 100, height: 100, cornerRadius: 10 })
    d.add('ELLIPSE', P, { name: 're', width: 100, height: 100, cornerRadius: 10 })
    scripts.push([...d.ops, lint({ rules: ['consistent-radius'], config: allOn() })])
  }
  // touch targets
  {
    const d = new Doc()
    const names = [
      'Button',
      'btn',
      'Primary CTA',
      'IconButton',
      'Submit-Link',
      'Tabs',
      'Actions',
      'Buttons',
      'Menu items',
      'Checkbox',
      'Tag',
      'Nothing',
      'Close',
      'selects',
      'Switch2'
    ]
    for (const name of names) {
      const f = d.add('FRAME', P, { name, width: 30, height: 20, fills: [solid(1, 1, 1)] })
      d.add('RECTANGLE', f, { name: `${name} icon`, width: 10, height: 10 })
      d.add('RECTANGLE', f, { name: 'x', width: 10, height: 10 })
    }
    const outer = d.add('FRAME', P, { name: 'Button', width: 30, height: 20, fills: [solid(1, 1, 1)] })
    const inner = d.add('FRAME', outer, { name: 'Close', width: 10, height: 10, fills: [solid(1, 1, 1)] })
    d.add('RECTANGLE', inner, { name: 'Tab', width: 5, height: 5 })
    const group = d.add('FRAME', P, { name: 'Tabs', width: 200, height: 20, fills: [solid(1, 1, 1)] })
    d.add('FRAME', group, { name: 'Tab', width: 20, height: 20, fills: [solid(1, 1, 1)] })
    d.add('FRAME', group, { name: 'Tab', width: 50, height: 50, fills: [solid(1, 1, 1)] })
    d.add('ELLIPSE', P, { name: 'toggle', width: 24, height: 24 })
    d.add('ELLIPSE', P, { name: 'toggle', width: 44, height: 44 })
    d.add('TEXT', P, { name: 'Button', width: 5, height: 5, text: 'x' })
    const rule = 'touch-target-size'
    scripts.push([
      ...d.ops,
      lint({ rules: [rule], config: configOf(rule, 'warning') }),
      lint({ rules: [rule], config: configOf(rule, 'error', { minSize: 24 }) }),
      lint({ rules: [rule], config: configOf(rule, 'error', { minSize: 0 }) }),
      lint({ preset: 'accessibility', rules: [rule] }),
      lint({ preset: 'recommended', rules: [rule] })
    ])
  }
  // text
  {
    const d = new Doc()
    const text = (name: string, content: string, fontSize: number, extra: Op = {}) =>
      d.add('TEXT', P, { name, text: content, fontSize, width: 20, height: 10, fills: [], ...extra })
    text('t1', 'Hi', 8)
    text('t2', 'Hello', 12)
    text('t3', 'Hello', 11.5)
    text('t4', 'Mixed', 10, { styleRuns: [{ start: 0, length: 2, style: { fontSize: 20 } }] })
    text('t5', 'A', 10, { styleRuns: [{ start: 0, length: 1, style: { fontSize: 20 } }] })
    text('t6', '😀😀', 14)
    text('t7', 'Hello', 14, { textStyleId: 'ts1' })
    styleLayer(d, 'TEXT', 'ts1')
    text('t8', 'Hello', 14, { textStyleId: 'ef1' })
    styleLayer(d, 'EFFECT', 'ef1')
    text('t9', 'Hello', 14, { textStyleId: 'missing' })
    scripts.push([
      ...d.ops,
      lint({ rules: ['text-style-required', 'min-text-size', 'no-mixed-styles'], config: allOn() }),
      lint({ rules: ['min-text-size'], config: configOf('min-text-size', 'error', { minSize: 16 }) }),
      lint({ rules: ['min-text-size'], config: configOf('min-text-size', 'error', { minSize: 0 }) }),
      lint({ preset: 'accessibility' })
    ])
    // typography variables make `text-style-required` actionable
    const typed = new Doc()
    typed.ops.push(
      collection('c1', 'Type', [['m1', 'Base']]),
      variable('v1', 'c1', 'FLOAT', { m1: 14 }, { scopes: ['FONT_SIZE'] })
    )
    const bound = typed.add('TEXT', P, { name: 'tv', text: 'Hello', fontSize: 14, width: 20, height: 10, fills: [] })
    typed.add('TEXT', P, { name: 'tw', text: 'Hello', fontSize: 14, width: 20, height: 10, fills: [] })
    typed.ops.push(bind(bound, 'fontSize', 'v1'))
    scripts.push([...typed.ops, lint({ rules: ['text-style-required'], config: allOn() })])
    const colors = new Doc()
    colors.ops.push(collection('c1', 'C', [['m1', 'Base']]), variable('v1', 'c1', 'COLOR', { m1: rgb(1, 0, 0) }))
    colors.add('TEXT', P, { name: 'tw', text: 'Hello', fontSize: 14, width: 20, height: 10, fills: [] })
    scripts.push([...colors.ops, lint({ rules: ['text-style-required'], config: allOn() })])
    const strings = new Doc()
    strings.ops.push(
      collection('c1', 'C', [['m1', 'Base']]),
      variable('v1', 'c1', 'STRING', { m1: 'Inter' }, { deleted: true }),
      variable('v2', 'c1', 'STRING', { m1: 'Inter' })
    )
    strings.add('TEXT', P, { name: 'tw', text: 'Hello', fontSize: 14, width: 20, height: 10, fills: [] })
    scripts.push([...strings.ops, lint({ rules: ['text-style-required'], config: allOn() })])
  }
  // structure
  {
    const d = new Doc()
    const hidden = d.add('FRAME', P, { name: 'h1', width: 10, height: 10, visible: false, fills: [solid(1, 1, 1)] })
    d.add('RECTANGLE', hidden, { name: 'child', width: 5, height: 5, visible: false })
    d.add('RECTANGLE', P, { name: 'h2', width: 5, height: 5, visible: false, locked: true })
    const comp = d.add('COMPONENT', P, { name: 'Comp', width: 50, height: 50 })
    d.add('RECTANGLE', comp, { name: 'h3', width: 5, height: 5, visible: false })
    d.add('GROUP', comp, { name: 'g0', width: 5, height: 5 })
    d.add('GROUP', P, { name: 'g1', width: 5, height: 5 })
    d.add('GROUP', P, { name: 'g2', width: 5, height: 5, locked: true })
    const inst = d.add('INSTANCE', P, { name: 'Inst', width: 50, height: 50, componentId: comp })
    d.add('RECTANGLE', inst, { name: 'in', width: 5, height: 5, visible: false })
    d.add('FRAME', P, { name: 'E1', width: 50, height: 50 })
    d.add('FRAME', P, { name: 'Spacer', width: 50, height: 50 })
    d.add('FRAME', P, { name: 'E2', width: 1, height: 50 })
    d.add('FRAME', P, { name: 'E3', width: 50, height: 0.5 })
    d.add('FRAME', P, { name: 'E4', width: 50, height: 50, fills: [solid(1, 1, 1)] })
    d.add('FRAME', P, { name: 'E5', width: 50, height: 50, fills: [{ ...solid(1, 1, 1), visible: false }] })
    d.add('FRAME', P, { name: 'E6', width: 50, height: 50, fills: [gradient] })
    scripts.push([
      ...d.ops,
      lint({ rules: ['no-hidden-layers', 'no-groups', 'no-empty-frames'], config: allOn() }),
      lint({ preset: 'recommended' }),
      lint({ rootIds: [comp, inst], ...allOn() })
    ])
  }
  // depth
  {
    const d = new Doc()
    let parent = P
    for (let i = 0; i < 9; i++)
      parent = d.add('FRAME', parent, { name: `d${i}`, width: 100, height: 100, fills: [solid(1, 1, 1)] })
    const depth = (maxDepth: number): Op => configOf('no-deeply-nested', 'info', { maxDepth })
    scripts.push([
      ...d.ops,
      lint({ rules: ['no-deeply-nested'], config: allOn() }),
      lint({ rules: ['no-deeply-nested'], config: depth(2) }),
      lint({ rules: ['no-deeply-nested'], config: depth(0) }),
      lint({ rules: ['no-deeply-nested'], config: depth(3), rootIds: ['0:6'] }),
      lint({ rules: ['no-deeply-nested'], config: depth(3), rootIds: ['0:4', '0:8'] })
    ])
  }
  // pixel perfect
  {
    const d = new Doc()
    d.add('RECTANGLE', P, { name: 'p1', x: 0.5, y: 10.004, width: 20.25, height: 20 })
    d.add('RECTANGLE', P, { name: 'p2', x: -0.5, y: 10.5, width: 20, height: 19.99 })
    const row = d.add('FRAME', P, {
      name: 'row',
      width: 100.5,
      height: 40,
      layoutMode: 'HORIZONTAL',
      primaryAxisSizing: 'AUTO',
      counterAxisSizing: 'FIXED',
      fills: [solid(1, 1, 1)]
    })
    d.add('RECTANGLE', row, { name: 'c1', x: 0.5, y: 0.5, width: 10.5, height: 10.5, layoutGrow: 1 })
    d.add('RECTANGLE', row, { name: 'c2', x: 0.5, y: 0.5, width: 10.5, height: 10.5, layoutAlignSelf: 'STRETCH' })
    d.add('RECTANGLE', row, { name: 'c3', x: 0.5, y: 0.5, width: 10.5, height: 10.5, layoutPositioning: 'ABSOLUTE' })
    const col = d.add('FRAME', P, {
      name: 'col',
      width: 100.5,
      height: 40.5,
      layoutMode: 'VERTICAL',
      primaryAxisSizing: 'AUTO',
      counterAxisSizing: 'AUTO',
      fills: [solid(1, 1, 1)]
    })
    d.add('RECTANGLE', col, { name: 'c4', x: 0.5, width: 10.5, height: 10.5, layoutGrow: 1, layoutAlignSelf: 'STRETCH' })
    for (const [name, resize] of [['t1', 'WIDTH_AND_HEIGHT'], ['t2', 'HEIGHT'], ['t3', 'NONE']] as const)
      d.add('TEXT', P, { name, text: 'x', x: 0.5, width: 10.5, height: 10.5, textAutoResize: resize })
    d.add('VECTOR', P, { name: 'v1', x: 0.5, width: 10.5, height: 10.5 })
    d.add('LINE', P, { name: 'l1', x: 0.5, width: 10.5, height: 0 })
    d.add('STAR', P, { name: 's1', x: 0.5, width: 10.5, height: 10.5 })
    const g = d.add('GROUP', P, { name: 'grp', x: 0.5, width: 10.5, height: 10.5 })
    d.add('RECTANGLE', g, { name: 'gc', x: 0.5, width: 10.5, height: 10.5 })
    d.add('RECTANGLE', P, { name: 'p3', x: 0.004, y: 0.0099, width: 0.01, height: 1e21 })
    d.add('RECTANGLE', P, { name: 'p4', x: -0.3, y: 1.4999, width: 2.5, height: 3.5 })
    scripts.push([
      ...d.ops,
      lint({ rules: ['pixel-perfect'], config: allOn() }),
      lint({ preset: 'strict', rules: ['pixel-perfect'] })
    ])
  }
  // effects and detached instances
  {
    const d = new Doc()
    d.add('RECTANGLE', P, { name: 'e1', width: 30, height: 30, effects: [shadowFx(), shadowFx(false, 9), shadowFx(true, 0.5)] })
    d.add('RECTANGLE', P, { name: 'e2', width: 30, height: 30, effects: [shadowFx(false)] })
    d.add('RECTANGLE', P, { name: 'e3', width: 30, height: 30, effects: [shadowFx()], effectStyleId: 'fx1' })
    styleLayer(d, 'EFFECT', 'fx1')
    d.add('RECTANGLE', P, { name: 'e4', width: 30, height: 30, effects: [shadowFx()], effectStyleId: 'ts1' })
    styleLayer(d, 'TEXT', 'ts1')
    d.add('RECTANGLE', P, { name: 'e5', width: 30, height: 30, effects: [shadowFx()], effectStyleId: 'unknown' })
    d.add('RECTANGLE', P, {
      name: 'e6',
      width: 30,
      height: 30,
      effects: [
        {
          type: 'NOISE',
          visible: true,
          blendMode: 'NORMAL',
          noiseType: 'MONOTONE',
          noiseSize: 1,
          density: 1,
          color: rgb(0, 0, 0, 1),
          secondaryColor: rgb(0, 0, 0, 1),
          opacity: 1
        }
      ]
    })
    for (const name of [
      'Button primary',
      'input',
      'Text-field',
      'text field',
      'CARD',
      'iconset',
      'nav',
      'Footer',
      'list',
      'Chip',
      'tag x',
      'Dropdown',
      'Popover',
      'Tooltip',
      'Menu',
      'Other',
      ' button',
      'Label',
      'Row 1',
      'Item'
    ]) {
      const f = d.add('FRAME', P, { name, width: 50, height: 50, fills: [solid(1, 1, 1)], layoutMode: 'HORIZONTAL' })
      d.add('RECTANGLE', f, { name: 'inner', width: 5, height: 5 })
    }
    const none = d.add('FRAME', P, { name: 'button none', width: 50, height: 50, fills: [solid(1, 1, 1)], layoutMode: 'NONE' })
    d.add('RECTANGLE', none, { name: 'inner', width: 5, height: 5 })
    d.add('FRAME', P, { name: 'button childless', width: 50, height: 50, fills: [solid(1, 1, 1)], layoutMode: 'HORIZONTAL' })
    const real = d.add('FRAME', P, { name: 'button inst', width: 50, height: 50, fills: [solid(1, 1, 1)], layoutMode: 'HORIZONTAL', componentId: '0:3' })
    d.add('RECTANGLE', real, { name: 'inner', width: 5, height: 5 })
    scripts.push([
      ...d.ops,
      lint({ rules: ['effect-style-required', 'no-detached-instances'], config: allOn() }),
      lint({ preset: 'strict', rules: ['effect-style-required', 'no-detached-instances'] })
    ])
  }
  // a document whose variables are all deleted has no token candidates
  {
    const d = new Doc()
    d.ops.push(
      collection('c1', 'Dead', [['m1', 'Base']]),
      variable('v1', 'c1', 'COLOR', { m1: rgb(1, 0, 0) }, { deleted: true })
    )
    d.add('RECTANGLE', P, { name: 'r1', width: 10, height: 10, fills: [solid(1, 0, 0)], cornerRadius: 4 })
    d.add('FRAME', P, { name: 'f1', width: 10, height: 10, fills: [solid(1, 0, 0)], cornerRadius: 4 })
    scripts.push([
      ...d.ops,
      lint({ preset: 'recommended' }),
      lint({ rules: ['no-hardcoded-colors', 'no-unbound-token-values'], config: allOn() })
    ])
  }
  // string and boolean variables are no token candidates, so the token rules find nothing
  {
    const d = new Doc()
    d.ops.push(
      collection('c1', 'Misc', [['m1', 'Base']]),
      variable('v1', 'c1', 'STRING', { m1: 'Inter' }),
      variable('v2', 'c1', 'BOOLEAN', { m1: true })
    )
    d.add('RECTANGLE', P, { name: 'r1', width: 10, height: 10, fills: [solid(1, 0, 0)], cornerRadius: 4 })
    d.add('TEXT', P, { name: 'tw', text: 'Hello', fontSize: 14, width: 20, height: 10, fills: [] })
    scripts.push([
      ...d.ops,
      lint({ preset: 'recommended' }),
      lint({ rules: ['no-hardcoded-colors', 'no-unbound-token-values', 'text-style-required'], config: allOn() })
    ])
  }
  // colour contrast on text it can rule out without measuring
  {
    const d = new Doc()
    const t = (name: string, fills: Op[]) =>
      d.add('TEXT', P, { name, text: 'Hello', fontSize: 14, width: 50, height: 20, fills })
    t('nofill', [])
    t('hidden', [{ ...solid(0, 0, 0), visible: false }])
    t('zero', [{ ...solid(0, 0, 0), opacity: 0 }])
    t('clear', [{ ...solid(0, 0, 0), color: rgb(0, 0, 0, 0) }])
    t('grad', [gradient])
    scripts.push([
      ...d.ops,
      lint({ rules: ['color-contrast'], config: configOf('color-contrast', 'error') }),
      lint({ preset: 'accessibility' })
    ])
  }
  // roots: nested, duplicated, missing, partial, pages
  {
    const d = new Doc()
    d.ops.push({ op: 'addPage', name: 'Two' })
    const outer = d.add('FRAME', P, { name: 'Group of rows', width: 100, height: 100, fills: [solid(1, 1, 1)] })
    const inner = d.add('FRAME', outer, { name: 'Frame 3', width: 50.5, height: 50, fills: [solid(1, 1, 1)] })
    d.add('RECTANGLE', inner, { name: 'Rectangle 1', width: 50.5, height: 50, visible: false })
    const second = d.add('FRAME', '0:3', { name: 'Frame 9', width: 50, height: 50, fills: [solid(1, 1, 1)] })
    scripts.push([
      ...d.ops,
      lint({ ...allOn() }),
      lint({ ...allOn(), rootIds: [inner] }),
      lint({ ...allOn(), rootIds: [outer, inner, inner] }),
      lint({ ...allOn(), rootIds: [inner, 'missing', second] }),
      lint({ ...allOn(), rootIds: [second, outer] }),
      lint({ ...allOn(), rootIds: ['0:3'] }),
      lint({ ...allOn(), rootIds: ['0:1'] })
    ])
  }
  // lint after a design memory was set and removed
  scripts.push([
    { op: 'editorCreate' },
    { op: 'editorSetDesignMemory', memory: MEMORY },
    { op: 'editorSetDesignMemory', memory: null },
    rect(P, 0.5, 0, { name: 'Rectangle 1', width: 100, height: 100 }),
    lint({ preset: 'recommended' }),
    ...END
  ])
  return scripts
}

const NAMES = [
  'Frame 1',
  'Rectangle 2',
  'Button',
  'Tabs',
  'Primary CTA',
  'Card',
  'Spacer',
  'Text',
  'Label',
  'icon',
  'Close',
  'Row 3',
  'content',
  'Header',
  'Frame 12 b'
]

function generatedLint(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const scripts: Op[][] = []
  const size = () => (random() < 0.5 ? Math.round(random() * 100) : Math.round(random() * 2000) / 20)
  for (let n = 0; n < GENERATED; n++) {
    const d = new Doc()
    if (random() < 0.2) d.ops.push({ op: 'addPage', name: 'Two' })
    const ids: string[] = []
    const containers: string[] = [P]
    const count = 4 + Math.floor(random() * 14)
    for (let i = 0; i < count; i++) {
      const type = pick(['FRAME', 'FRAME', 'RECTANGLE', 'ELLIPSE', 'TEXT', 'GROUP', 'COMPONENT', 'VECTOR', 'LINE', 'INSTANCE'])
      const overrides: Op = {
        name: random() < 0.7 ? pick(NAMES) : `n${i}`,
        x: size(),
        y: size(),
        width: size(),
        height: size(),
        ...(random() < 0.2 ? { visible: false } : {}),
        ...(random() < 0.1 ? { locked: true } : {}),
        ...(random() < 0.3 ? { cornerRadius: pick([0, 2, 3, 5, 9999, 12, 30, 50]) } : {}),
        ...(random() < 0.4 ? { fills: [solid(random(), random(), random())] } : {})
      }
      if (type === 'TEXT') {
        overrides.text = pick(['', 'a', 'ab', 'Hello', 'Hello world'])
        overrides.fontSize = pick([8, 10, 11.5, 12, 14, 24])
        overrides.fills = random() < 0.7 ? [] : [gradient]
        if (random() < 0.3) overrides.styleRuns = [{ start: 0, length: 1, style: { fontSize: 20 } }]
        overrides.textAutoResize = pick(['NONE', 'HEIGHT', 'WIDTH_AND_HEIGHT'])
      }
      if (type === 'FRAME' || type === 'COMPONENT') {
        overrides.layoutMode = pick(['NONE', 'NONE', 'HORIZONTAL', 'VERTICAL'])
        overrides.itemSpacing = pick([0, 4, 5, 8, 10, 13, 24, 25])
        overrides.paddingTop = pick([0, 3, 4, 12, 17])
        overrides.paddingLeft = pick([0, 3, 4, 12, 17])
        overrides.primaryAxisSizing = pick(['FIXED', 'AUTO'])
        overrides.counterAxisSizing = pick(['FIXED', 'AUTO'])
      }
      if (random() < 0.2) {
        overrides.layoutGrow = pick([0, 1])
        overrides.layoutAlignSelf = pick(['AUTO', 'STRETCH'])
        overrides.layoutPositioning = pick(['AUTO', 'ABSOLUTE'])
      }
      if (random() < 0.2) overrides.effects = [shadowFx(random() < 0.7, Math.round(random() * 8))]
      const parent = random() < 0.8 ? pick(containers) : P
      const id = d.add(type, parent, overrides)
      ids.push(id)
      if (type === 'FRAME' || type === 'COMPONENT' || type === 'GROUP' || type === 'INSTANCE') containers.push(id)
    }
    const runs = 3 + Math.floor(random() * 4)
    const ops: Op[] = [...d.ops]
    for (let i = 0; i < runs; i++) {
      const args: Op = {}
      const r = random()
      if (r < 0.3) args.preset = pick(['recommended', 'strict', 'accessibility'])
      else if (r < 0.7) {
        args.rules = ALL_RULES.filter(() => random() < 0.4)
        const rules: Op = {}
        for (const id of args.rules as string[]) {
          const severity = pick(['error', 'warning', 'info', 'off'])
          rules[id] =
            random() < 0.4
              ? {
                  severity,
                  options: pick([
                    { minSize: pick([0, 12, 16, 24, 44]) },
                    { base: pick([0, 3, 4, 8]) },
                    { maxDepth: pick([0, 1, 2, 6]) },
                    { minChildren: pick([0, 1, 3]) }
                  ])
                }
              : severity
        }
        if (random() < 0.7) args.config = { rules }
      } else args.config = { extends: pick(['recommended', 'strict', ['accessibility', 'strict']]), rules: {} }
      if (random() < 0.3) args.rootIds = Array.from({ length: 1 + Math.floor(random() * 3) }, () => (random() < 0.05 ? 'missing' : pick([...ids, P])))
      ops.push(lint(args))
    }
    scripts.push(ops)
  }
  return scripts
}

const TOKEN_UNITS = ['px', 'rem', 'em', 'percent']
const SCOPES = [['ALL_SCOPES'], ['ALL_FILLS', 'STROKE_COLOR'], ['WIDTH_HEIGHT']]

function generated(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const scripts: Op[][] = []
  for (let n = 0; n < GENERATED; n++) {
    const ops: Op[] = [...BASE]
    // Base layers, some bound, some in a non-default mode.
    const nodeCount = 3 + Math.floor(random() * 3)
    const nodes: string[] = []
    let next = 2 + 0
    // BASE creates no layer or entity ids; the first layer is `0:3`.
    const make = (op: Op) => {
      ops.push(op)
      next += 1
      return `0:${next}`
    }
    for (let i = 0; i < nodeCount; i++) {
      const text = random() < 0.3
      const withFills = random() < 0.6
      const withEffects = random() < 0.4
      const id = make(
        text
          ? node('TEXT', P, { x: i * 30, y: 40, width: 60, height: 14, text: `T${i}` })
          : rect(P, i * 30, 0, {
              ...(withFills ? { fills: [solid(random(), random(), random())] } : {}),
              ...(withEffects ? { effects: [shadow(1 + Math.floor(random() * 6))] } : {}),
              ...(random() < 0.3 ? { opacity: 0.3 + random() * 0.7 } : {})
            })
      )
      nodes.push(id)
      const fields: Array<[string, string]> = text
        ? [
            ['text', 'v3'],
            ['visible', 'v4'],
            ['fontSize', 'v1']
          ]
        : [
            ['width', pick(['v1', 'v5', 'w1'])],
            ['height', pick(['v1', 'v5', 'w1'])],
            ['x', 'v1'],
            ['opacity', 'w1'],
            ['visible', 'v4'],
            ['cornerRadius', 'v5']
          ]
      for (const [field, variableId] of fields) if (random() < 0.4) ops.push(bind(id, field, variableId))
      if (!text && (withFills ? random() < 0.5 : random() < 0.03)) ops.push(bind(id, 'fills/0/color', 'v2'))
      if (!text && (withEffects ? random() < 0.5 : random() < 0.03)) ops.push(bind(id, 'effects/0/radius', 'v1'))
      if (random() < 0.3) ops.push({ op: 'updateNode', id, changes: { variableModes: { c1: pick(['m1', 'm2']) } } })
    }
    let iconFrame: string | undefined
    if (random() < 0.5) {
      iconFrame = make(node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }))
      for (let k = 0; k < 3; k++) {
        const kind = pick([['fill'], ['stroke'], ['fill', 'stroke'], []])
        make(
          node('VECTOR', iconFrame, {
            width: 24,
            height: 24,
            fills: random() < 0.8 ? [solid(random(), random(), random())] : [],
            strokes: random() < 0.5 ? [stroke(random(), random(), random())] : [],
            ...(kind.length > 0 ? { pluginData: [tintData(kind)] } : {})
          })
        )
      }
    }
    // The added collection `ca` and variable `va` are never removed (see the file comment).
    const added: { collections: string[]; variables: string[]; modes: Record<string, string[]> } = {
      collections: [],
      variables: [],
      modes: {}
    }
    const collections: string[] = ['c1', 'c2']
    const modes: Record<string, string[]> = { c1: ['m1', 'm2'], c2: ['n1'] }
    const variables: Array<{ id: string; type: string; collection: string }> = [
      { id: 'v1', type: 'FLOAT', collection: 'c1' },
      { id: 'v2', type: 'COLOR', collection: 'c1' },
      { id: 'v3', type: 'STRING', collection: 'c1' },
      { id: 'v4', type: 'BOOLEAN', collection: 'c1' },
      { id: 'v5', type: 'FLOAT', collection: 'c1' },
      { id: 'w1', type: 'FLOAT', collection: 'c2' }
    ]
    const anyVar = () => (random() < 0.06 ? 'missing' : pick(variables).id)
    const anyColl = () => (random() < 0.06 ? 'missing' : pick(collections))
    const modeOf = (collectionId: string) =>
      random() < 0.08 ? 'zz' : pick(modes[collectionId] ?? ['m1'])
    const valueFor = (type: string): unknown => {
      const r = random()
      if (r < 0.08) return { aliasId: pick(variables).id }
      if (type === 'FLOAT') return r < 0.1 ? 'text' : Math.round(random() * 200 - 20)
      if (type === 'COLOR') return rgb(random(), random(), random(), Math.round(random() * 10) / 10)
      if (type === 'STRING') return pick(['A', 'B', 'Hello world', '', '12', 4.5, true])
      return pick([true, false, 'off', 1, 0])
    }
    let counter = 0
    const count = GENERATED_LENGTH
    for (let i = 0; i < count; i++) {
      const r = random()
      if (r < 0.2) {
        const v = random() < 0.06 ? { id: 'missing', type: 'FLOAT', collection: 'c1' } : pick(variables)
        ops.push({
          op: 'editorUpdateVariableValue',
          id: v.id,
          modeId: modeOf(v.collection),
          value: valueFor(v.type),
          ...(random() < 0.3 ? { coalesceKey: pick(['k1', 'k2']) } : {})
        })
      } else if (r < 0.26) ops.push({ op: 'editorRenameVariable', id: anyVar(), name: `n${counter++}` })
      else if (r < 0.31) ops.push({ op: 'editorRenameCollection', id: anyColl(), name: `C${counter++}` })
      else if (r < 0.37) {
        const c = anyColl()
        ops.push({ op: 'editorSetActiveMode', collectionId: c, modeId: modeOf(c) })
      } else if (r < 0.41) {
        const c = anyColl()
        ops.push({ op: 'editorAddMode', collectionId: c, ...(random() < 0.5 ? { name: `M${counter++}` } : {}) })
      } else if (r < 0.44) {
        const c = anyColl()
        ops.push({ op: 'editorDuplicateMode', collectionId: c, modeId: modeOf(c) })
      } else if (r < 0.47) {
        const c = anyColl()
        ops.push({ op: 'editorRemoveMode', collectionId: c, modeId: modeOf(c) })
      } else if (r < 0.5) {
        const c = anyColl()
        ops.push({ op: 'editorSetDefaultMode', collectionId: c, modeId: modeOf(c) })
      } else if (r < 0.52) {
        const c = anyColl()
        ops.push({ op: 'editorRenameMode', collectionId: c, modeId: modeOf(c), name: `Mode${counter++}` })
      } else if (r < 0.56) {
        const ids = variables.filter((v) => v.collection === 'c1').map((v) => v.id)
        const order = ids.filter(() => random() < 0.8).sort(() => random() - 0.5)
        if (random() < 0.1) order.push('zz')
        ops.push({ op: 'editorSetVariableOrder', collectionId: random() < 0.1 ? 'c2' : 'c1', order })
      } else if (r < 0.59) ops.push({ op: 'editorDuplicateVariable', id: anyVar(), name: `copy${counter++}` })
      else if (r < 0.61) ops.push({ op: 'editorRemoveVariable', id: anyVar() })
      else if (r < 0.62 && random() < 0.5) ops.push({ op: 'editorRemoveCollection', id: pick(['c1', 'c2']) })
      else if (r < 0.67) {
        const patch: Op = {}
        if (random() < 0.4) patch.unit = random() < 0.2 ? { $undefined: true } : pick(TOKEN_UNITS)
        if (random() < 0.3) patch.description = random() < 0.2 ? { $undefined: true } : `d${counter++}`
        if (random() < 0.3) patch.scopes = random() < 0.2 ? { $undefined: true } : pick(SCOPES)
        if (random() < 0.2) patch.codeSyntax = random() < 0.2 ? { $undefined: true } : { WEB: `--t${counter++}` }
        if (random() < 0.2) patch.hiddenFromPublishing = random() < 0.5
        if (random() < 0.2)
          patch.expressions =
            random() < 0.2 ? { $undefined: true } : { m1: { css: `${counter++}rem`, ...(random() < 0.5 ? { resolved: 16 } : {}) } }
        ops.push({ op: 'editorUpdateVariableToken', id: anyVar(), patch })
      } else if (r < 0.7) {
        const c = anyColl()
        ops.push({
          op: 'editorSetModeCondition',
          collectionId: c,
          modeId: modeOf(c),
          ...(random() < 0.8 ? { condition: pick(['[data-x]', ' .dark ', '', '@media (min-width: 1px)']) } : {})
        })
      } else if (r < 0.72)
        ops.push({
          op: 'editorSetModeAttribute',
          collectionId: anyColl(),
          ...(random() < 0.8 ? { name: pick(['data-theme', ' x ', '', '9x', 'a b', 'ok_1']) } : {})
        })
      else if (r < 0.75)
        ops.push({
          op: 'editorRefreshVariables',
          ...(random() < 0.5 ? { variables: [anyVar(), anyVar()] } : { subtrees: [pick([P, ...nodes])] })
        })
      else if (r < 0.77 && added.collections.length === 0) {
        added.collections.push('ca')
        collections.push('ca')
        modes.ca = ['ka1', 'ka2']
        ops.push({
          op: 'editorAddCollection',
          collection: collection('ca', 'Added', [['ka1', 'A1'], ['ka2', 'A2']]).collection
        })
      } else if (r < 0.79 && added.variables.length === 0 && added.collections.length > 0) {
        added.variables.push('va')
        variables.push({ id: 'va', type: 'FLOAT', collection: 'ca' })
        ops.push({
          op: 'editorAddVariable',
          variable: variable('va', 'ca', 'FLOAT', { ka1: 1, ka2: 2 }).variable
        })
      } else if (r < 0.81)
        ops.push({
          op: 'editorSetDesignMemory',
          memory: random() < 0.2 ? null : { ...MEMORY, spacing: { ...MEMORY.spacing, values: [counter++] } }
        })
      else if (r < 0.9) ops.push({ op: 'undoAction' })
      else if (r < 0.96) ops.push({ op: 'redoAction' })
      else if (r < 0.99 && iconFrame)
        ops.push({
          op: 'editorSetIconColor',
          frameId: random() < 0.1 ? 'missing' : iconFrame,
          r: random(),
          g: random(),
          b: random(),
          a: Math.round(random() * 10) / 10
        })
      else ops.push({ op: pick(['variablesState', 'editorState']) })
    }
    ops.push(...END, ...(iconFrame ? [{ op: 'editorGetChildren', id: iconFrame }] : []), ...nodes.slice(0, 2).map((id): Op => ({ op: 'editorGetNode', id })))
    scripts.push(ops)
  }
  return scripts
}

// --- Lane W: shared styles from the selection and edits of a shared definition
// (`editor/styles.ts`), and forgetting a link to code (`editor/design-tokens.ts:95`).
const W_FILL = (r: number, g: number, b: number): Op => ({ type: 'SOLID', color: rgb(r, g, b), opacity: 1, visible: true })
const W_STROKE = (r: number, g: number, b: number): Op => ({ ...W_FILL(r, g, b), weight: 1, align: 'INSIDE' })
const W_LINK = (id: string): Op => ({ id, kind: 'css', name: `${id}.css`, snapshot: { 'old:1': { 'old:m': 'sig' } } })
HAND.push(
  [
    { op: 'editorCreateStyleFromSelection', kind: 'fill', name: 'x' },
    { op: 'editorCreateStyleFromSelection', kind: 'paint', name: 'x' },
    { op: 'editorCanCreateStyle', kind: 3 },
    { op: 'editorUpdateSharedStyle', styleId: 's', kind: 'fill', changes: 4 },
    { op: 'editorUnlinkTokenSource' },
    { op: 'editorCreate' },
    // nothing selected, a page selected, a layer with no fills
    { op: 'editorCanCreateStyle', kind: 'fill' },
    { op: 'editorCreateStyleFromSelection', kind: 'fill', name: 'x' },
    rect(P, 0, 0, { fills: [] }),
    node('TEXT', P, { text: 'Hi', fills: [W_FILL(0, 0, 0)] }),
    node('FRAME', P, { width: 50, height: 50, fills: [W_FILL(0, 1, 0)], effects: [{ type: 'DROP_SHADOW', color: rgb(0, 0, 0, 0.3), offset: { x: 0, y: 2 }, radius: 4, spread: 0, visible: true }], layoutGrids: [{ pattern: 'GRID', sectionSize: 8, visible: true }] }),
    rect(P, 10, 10, { fills: [W_FILL(1, 0, 0)], strokes: [W_STROKE(0, 0, 1)] }),
    { op: 'select', ids: ['0:3'] },
    ...['fill', 'stroke', 'text', 'effect', 'grid'].map((kind) => ({ op: 'editorCanCreateStyle', kind })),
    { op: 'editorCreateStyleFromSelection', kind: 'fill', name: 'none' },
    { op: 'select', ids: ['0:3', '0:6', '0:4', 'missing'] },
    ...['fill', 'stroke', 'text', 'effect', 'grid'].map((kind) => ({ op: 'editorCanCreateStyle', kind })),
    { op: 'editorCreateStyleFromSelection', kind: 'fill', name: '  Brand/Red  ' },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorGetChildren', id: P },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorCreateStyleFromSelection', kind: 'stroke', name: ' ' },
    { op: 'select', ids: ['0:4'] },
    { op: 'editorCreateStyleFromSelection', kind: 'text', name: 'Body' },
    { op: 'editorGetNode', id: '0:9' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'select', ids: ['0:5'] },
    { op: 'editorCreateStyleFromSelection', kind: 'effect', name: 'Shadow' },
    { op: 'editorCreateStyleFromSelection', kind: 'grid', name: 'Grid' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'editorGetNode', id: '0:11' },
    ...END
  ],
  // editing a definition: linked layers follow, detached ones and instance overrides do not
  [
    { op: 'editorCreate' },
    node('COMPONENT', P, { width: 100, height: 100 }),
    rect('0:3', 0, 0, { fills: [W_FILL(1, 0, 0)] }),
    rect(P, 200, 0, { fills: [W_FILL(1, 0, 0)] }),
    rect(P, 300, 0, { fills: [W_FILL(1, 0, 0)] }),
    { op: 'select', ids: ['0:4', '0:5', '0:6'] },
    { op: 'editorCreateStyleFromSelection', kind: 'fill', name: 'Red' },
    { op: 'createInstance', componentId: '0:3', parent: P },
    { op: 'editorGetChildren', id: '0:8' },
    { op: 'updateNode', id: '0:9', changes: { fills: [W_FILL(0, 1, 0)] } },
    { op: 'recordInstanceOverride', id: '0:9', fields: ['fills'] },
    { op: 'updateNode', id: '0:6', changes: { fillStyleId: null } },
    { op: 'editorGetNode', id: '0:9' },
    { op: 'editorUpdateSharedStyle', styleId: '00000000-0000-4000-8000-000000000001', kind: 'fill', changes: { fills: [W_FILL(0, 0, 1)], name: '  ', symbolDescription: 'Primary', strokes: [W_STROKE(0, 0, 0)] } },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'editorGetNode', id: '0:9' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'redoAction' },
    { op: 'editorUpdateSharedStyle', styleId: '00000000-0000-4000-8000-000000000001', kind: 'fill', changes: { name: 'Brand/Blue' } },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorUpdateSharedStyle', styleId: '00000000-0000-4000-8000-000000000001', kind: 'text', changes: { fontSize: 3 } },
    { op: 'editorUpdateSharedStyle', styleId: 'missing', kind: 'fill', changes: {} },
    { op: 'editorUpdateSharedStyle', styleId: '00000000-0000-4000-8000-000000000001', kind: 'stroke', changes: { strokes: [] } },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'setReadOnly', readOnly: true },
    { op: 'editorCanCreateStyle', kind: 'fill' },
    { op: 'editorUpdateSharedStyle', styleId: 'missing', kind: 'fill', changes: {} },
    ...END
  ],
  // links to code: unlink one, a missing one, then undo
  [
    { op: 'editorCreate' },
    { op: 'editorUnlinkTokenSource', id: 'A' },
    { op: 'setTokenSources', sources: [W_LINK('A'), W_LINK('B')] },
    { op: 'readTokenSources' },
    { op: 'editorUnlinkTokenSource', id: 'C' },
    { op: 'editorUnlinkTokenSource', id: 'A' },
    { op: 'readTokenSources' },
    { op: 'editorUnlinkTokenSource', id: 'B' },
    { op: 'readTokenSources' },
    { op: 'editorGetNode', id: '0:0' },
    { op: 'undoAction' },
    { op: 'readTokenSources' },
    { op: 'undoAction' },
    { op: 'readTokenSources' },
    { op: 'redoAction' },
    { op: 'readTokenSources' },
    ...END
  ]
)

// --- Lane W: the color-contrast rule measured (rules/color-contrast.ts): text over the layers
// under it, translucent paints and layers, rotated boxes covering all or part of the text, ancestor
// opacity, style runs, a bound fill colour; then generated scenes (seed `SEED + 2`).
function contrastHand(): Op[][] {
  const scripts: Op[][] = []
  const rule = (): Op[] => [
    lint({ rules: ['color-contrast'], config: configOf('color-contrast', 'error') }),
    lint({ preset: 'accessibility' })
  ]
  const fill = (r: number, g: number, b: number, a = 1, opacity = 1): Op => ({ ...solid(r, g, b), color: rgb(r, g, b, a), opacity })
  const text = (d: Doc, parent: string, name: string, fills: Op[], extra: Op = {}) =>
    d.add('TEXT', parent, { name, text: 'Hello', fontSize: 14, x: 10, y: 10, width: 50, height: 20, fills, ...extra })
  {
    // on the page, over an opaque frame, over a translucent frame, inside a faded frame
    const d = new Doc()
    text(d, P, 'bare', [fill(0.5, 0.5, 0.5)])
    const white = d.add('FRAME', P, { name: 'white', x: 0, y: 100, width: 200, height: 100, fills: [fill(1, 1, 1)] })
    text(d, white, 'grey', [fill(0.6, 0.6, 0.6)])
    text(d, white, 'black', [fill(0, 0, 0)])
    text(d, white, 'thin', [fill(0, 0, 0, 0.2)])
    text(d, white, 'two', [fill(1, 0, 0), fill(0, 0, 1, 0.5), fill(0, 1, 0, 1, 0.3)])
    text(d, white, 'large', [fill(0.55, 0.55, 0.55)], { fontSize: 24 })
    text(d, white, 'bold', [fill(0.55, 0.55, 0.55)], { fontSize: 19, fontWeight: 700 })
    text(d, white, 'runs', [fill(0.55, 0.55, 0.55)], { fontSize: 30, styleRuns: [{ start: 0, length: 2, style: { fontSize: 12 } }] })
    text(d, white, 'covered', [fill(0.55, 0.55, 0.55)], { fontSize: 30, styleRuns: [{ start: 0, length: 5, style: { fontWeight: 700 } }] })
    const faded = d.add('FRAME', P, { name: 'faded', x: 300, y: 0, width: 200, height: 100, opacity: 0.4, fills: [fill(0, 0, 0)] })
    text(d, faded, 'onfaded', [fill(1, 1, 1)])
    const clear = d.add('FRAME', P, { name: 'clear', x: 600, y: 0, width: 200, height: 100, fills: [fill(0, 0, 1, 0.5)] })
    text(d, clear, 'onclear', [fill(0.2, 0.2, 0.2)])
    const gone = d.add('FRAME', P, { name: 'gone', x: 900, y: 0, width: 100, height: 100, opacity: 0, fills: [] })
    text(d, gone, 'ingone', [fill(0, 0, 0)])
    const grad = d.add('FRAME', P, { name: 'grad', x: 1100, y: 0, width: 100, height: 100, fills: [gradient] })
    text(d, grad, 'ongrad', [fill(0, 0, 0)])
    scripts.push([...d.ops, ...rule()])
  }
  {
    // siblings under the text: covering all of it, part of it, none, rotated, nested, not a box
    const d = new Doc()
    const page = d.add('FRAME', P, { name: 'page', width: 400, height: 400, fills: [fill(1, 1, 1)] })
    d.add('RECTANGLE', page, { name: 'card', x: 0, y: 0, width: 100, height: 60, fills: [fill(0.1, 0.1, 0.4)] })
    text(d, page, 'oncard', [fill(0.2, 0.2, 0.5)])
    d.add('RECTANGLE', page, { name: 'half', x: 120, y: 0, width: 30, height: 60, fills: [fill(0, 0, 0)] })
    text(d, page, 'onhalf', [fill(0.5, 0.5, 0.5)], { x: 120 })
    d.add('RECTANGLE', page, { name: 'turned', x: 200, y: 100, width: 80, height: 80, rotation: 45, fills: [fill(0, 0.4, 0)] })
    text(d, page, 'onturned', [fill(0, 0.5, 0)], { x: 215, y: 130, width: 40, height: 10 })
    d.add('ELLIPSE', page, { name: 'dot', x: 0, y: 200, width: 100, height: 100, fills: [fill(0, 0, 0)] })
    text(d, page, 'ondot', [fill(0.1, 0.1, 0.1)], { x: 20, y: 240 })
    const holder = d.add('FRAME', page, { name: 'holder', x: 200, y: 250, width: 100, height: 100, fills: [] })
    d.add('RECTANGLE', holder, { name: 'inner', width: 100, height: 100, fills: [fill(0, 0, 0)] })
    text(d, page, 'onholder', [fill(0.1, 0.1, 0.1)], { x: 210, y: 260 })
    d.add('RECTANGLE', page, { name: 'glass', x: 0, y: 320, width: 200, height: 60, opacity: 0.5, fills: [fill(0, 0, 0)] })
    d.add('RECTANGLE', page, { name: 'hidden', x: 0, y: 320, width: 200, height: 60, visible: false, fills: [fill(1, 0, 0)] })
    d.add('TEXT', page, { name: 'textunder', x: 0, y: 320, width: 200, height: 60, text: 'x', fills: [fill(1, 0, 0)] })
    d.add('RECTANGLE', page, { name: 'empty', x: 0, y: 320, width: 200, height: 60, fills: [] })
    text(d, page, 'onglass', [fill(0.4, 0.4, 0.4)], { y: 330 })
    scripts.push([...d.ops, ...rule()])
  }
  {
    // a rotated text inside a rotated frame, and a bound fill colour in a mode
    const d = new Doc()
    d.ops.push(
      collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark']]),
      variable('v1', 'c1', 'COLOR', { m1: rgb(0.9, 0.9, 0.9), m2: rgb(0.1, 0.1, 0.1) })
    )
    const frame = d.add('FRAME', P, { name: 'frame', x: 50, y: 50, width: 200, height: 120, rotation: 30, fills: [fill(1, 1, 1)] })
    const t = text(d, frame, 'turned', [fill(0.9, 0.9, 0.9)], { rotation: -15 })
    const t2 = text(d, frame, 'bound', [fill(0, 0, 0)], { x: 60, y: 60 })
    d.ops.push(bind(t2, 'fills/0/color', 'v1'))
    scripts.push([
      ...d.ops,
      ...rule(),
      { op: 'updateNode', id: frame, changes: { variableModes: { c1: 'm2' } } },
      ...rule(),
      lint({ rules: ['color-contrast'], rootIds: [t] })
    ])
  }
  // generated scenes
  const random = mulberry32(SEED + 2)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const color = (): Op => fill(pick([0, 0.2, 0.5, 0.8, 1]), pick([0, 0.3, 0.6, 1]), pick([0, 0.4, 1]), pick([1, 1, 0.5, 0]), pick([1, 1, 0.6, 0]))
  const paints = (): Op[] => {
    const count = Math.floor(random() * 3)
    return Array.from({ length: count }, () => (random() < 0.08 ? gradient : random() < 0.1 ? { ...color(), visible: false } : color()))
  }
  for (let n = 0; n < 40; n++) {
    const d = new Doc()
    const parents = [P]
    for (let i = 0; i < 2 + Math.floor(random() * 6); i++) {
      const type = pick(['FRAME', 'FRAME', 'RECTANGLE', 'RECTANGLE', 'ELLIPSE', 'GROUP', 'TEXT', 'TEXT', 'TEXT'])
      const parent = pick(parents)
      const overrides: Op = {
        name: `n${i}`,
        x: Math.floor(random() * 60),
        y: Math.floor(random() * 60),
        width: 10 + Math.floor(random() * 120),
        height: 10 + Math.floor(random() * 80),
        fills: paints(),
        ...(random() < 0.2 ? { rotation: pick([15, 45, 90, -30]) } : {}),
        ...(random() < 0.2 ? { opacity: pick([0, 0.5, 0.8]) } : {}),
        ...(random() < 0.1 ? { visible: false } : {})
      }
      if (type === 'TEXT') Object.assign(overrides, { text: 'Hello', fontSize: pick([10, 14, 19, 24, 30]), fontWeight: pick([400, 700]) })
      const id = d.add(type, parent, overrides)
      if (type === 'FRAME' || type === 'GROUP') parents.push(id)
    }
    scripts.push([...d.ops, lint({ rules: ['color-contrast'], config: configOf('color-contrast', 'warning') })])
  }
  return scripts
}

// --- Lane W: the rules that suggest a variable in a document with live colour and number
// variables (rules/no-hardcoded-colors.ts, no-unbound-token-values.ts; linter.ts:359): namespaces
// from scopes and names, values per node mode, several matches, bound paints, then generated
// documents (seed `SEED + 3`).
function tokenHand(): Op[][] {
  const scripts: Op[][] = []
  const rules = (): Op[] => [
    lint({ rules: ['no-hardcoded-colors', 'no-unbound-token-values'], config: allOn('info') }),
    lint({ preset: 'recommended' })
  ]
  const fill = (r: number, g: number, b: number, a = 1, opacity = 1): Op => ({ ...solid(r, g, b), color: rgb(r, g, b, a), opacity })
  const line = (r: number, g: number, b: number): Op => ({ ...fill(r, g, b), weight: 1, align: 'INSIDE' })
  {
    const d = new Doc()
    d.ops.push(
      collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark']]),
      variable('red', 'c1', 'COLOR', { m1: rgb(1, 0, 0), m2: rgb(0, 0, 1) }, { name: 'brand/red' }),
      variable('red2', 'c1', 'COLOR', { m1: rgb(1, 0, 0), m2: rgb(1, 0, 0) }, { name: 'also red' }),
      variable('see', 'c1', 'COLOR', { m1: rgb(0, 1, 0, 0.5), m2: rgb(0, 1, 0) }, { name: 'see' }),
      variable('r8', 'c1', 'FLOAT', { m1: 8, m2: 12 }, { name: 'radius/md' }),
      variable('r8b', 'c1', 'FLOAT', { m1: 8, m2: 8 }, { name: 'Rounded/x' }),
      variable('s16', 'c1', 'FLOAT', { m1: 16, m2: 16 }, { name: 'whatever', scopes: ['GAP'] }),
      variable('both', 'c1', 'FLOAT', { m1: 16, m2: 16 }, { name: 'space/16', scopes: ['GAP', 'CORNER_RADIUS'] }),
      variable('all', 'c1', 'FLOAT', { m1: 16, m2: 16 }, { name: 'spacing', scopes: ['ALL_SCOPES'] }),
      variable('fs', 'c1', 'FLOAT', { m1: 14, m2: 14 }, { name: 'fontSize/body' }),
      variable('fs2', 'c1', 'FLOAT', { m1: 14, m2: 14 }, { name: 'ＴＥＸＴ/body' }),
      variable('lh', 'c1', 'FLOAT', { m1: 14, m2: 14 }, { name: 'x', scopes: ['LINE_HEIGHT'] }),
      variable('proto', 'c1', 'FLOAT', { m1: 8, m2: 8 }, { name: 'constructor/x' }),
      variable('alias', 'c1', 'FLOAT', { m1: { aliasId: 'r8' }, m2: 3 }, { name: 'corner/alias' })
    )
    const card = d.add('FRAME', P, { name: 'card', width: 100, height: 100, cornerRadius: 8, layoutMode: 'VERTICAL', itemSpacing: 16, paddingTop: 16, paddingLeft: 0, paddingRight: -16, fills: [fill(1, 0, 0), fill(0, 1, 0), fill(1, 0, 0, 1, 0.5)], strokes: [line(1, 0, 0)] })
    d.add('RECTANGLE', card, { name: 'r', width: 10, height: 10, cornerRadius: 12, fills: [fill(0, 0, 1)] })
    d.add('TEXT', card, { name: 't', text: 'Hi', fontSize: 14, fills: [fill(1, 0, 0)] })
    d.add('TEXT', card, { name: 'styled', text: 'Hi', fontSize: 14, textStyleId: 'S:1', fills: [] })
    const bound = d.add('RECTANGLE', P, { name: 'bound', width: 10, height: 10, cornerRadius: 8, fills: [fill(1, 0, 0)] })
    d.ops.push(bind(bound, 'fills/0/color', 'red'), bind(bound, 'cornerRadius', 'r8'))
    d.add('ELLIPSE', P, { name: 'e', width: 10, height: 10, fills: [fill(1, 0, 0), { ...fill(1, 0, 0), visible: false }, gradient] })
    scripts.push([
      ...d.ops,
      ...rules(),
      { op: 'updateNode', id: card, changes: { variableModes: { c1: 'm2' } } },
      ...rules(),
      { op: 'updateNode', id: card, changes: { variableModes: { c1: '' } } },
      lint({ rules: ['no-unbound-token-values'], config: allOn('info'), rootIds: [card] })
    ])
  }
  const random = mulberry32(SEED + 3)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const NAMES = ['radius/a', 'spacing/b', 'text/c', 'space', 'Rounded', 'corner', 'font-size/x', 'colors/x', 'misc', 'toString']
  const SCOPES = [[], ['GAP'], ['CORNER_RADIUS'], ['FONT_SIZE'], ['WIDTH_HEIGHT', 'GAP'], ['GAP', 'CORNER_RADIUS'], ['ALL_SCOPES']]
  const NUMS = [0, 4, 8, 12, 16]
  const COLORS = [rgb(1, 0, 0), rgb(0, 0, 1), rgb(0, 1, 0, 0.5), rgb(1, 1, 1)]
  for (let n = 0; n < 30; n++) {
    const d = new Doc()
    d.ops.push(collection('c1', 'T', [['m1', 'A'], ['m2', 'B']]))
    for (let i = 0; i < 1 + Math.floor(random() * 6); i++) {
      if (random() < 0.4)
        d.ops.push(variable(`k${i}`, 'c1', 'COLOR', { m1: pick(COLORS), m2: pick(COLORS) }, { name: `c${i}` }))
      else
        d.ops.push(variable(`k${i}`, 'c1', 'FLOAT', { m1: pick(NUMS), m2: pick(NUMS) }, { name: pick(NAMES), ...(random() < 0.5 ? { scopes: pick(SCOPES) } : {}) }))
    }
    const parents = [P]
    for (let i = 0; i < 2 + Math.floor(random() * 5); i++) {
      const type = pick(['FRAME', 'RECTANGLE', 'TEXT', 'ELLIPSE', 'COMPONENT'])
      const c = pick(COLORS)
      const overrides: Op = {
        name: `n${i}`,
        width: 20,
        height: 20,
        cornerRadius: pick(NUMS),
        fills: random() < 0.8 ? [fill(c.r as number, c.g as number, c.b as number)] : [],
        ...(random() < 0.3 ? { strokes: [line(1, 0, 0)] } : {}),
        ...(type === 'FRAME' && random() < 0.6 ? { layoutMode: 'HORIZONTAL', itemSpacing: pick(NUMS), paddingTop: pick(NUMS) } : {}),
        ...(type === 'TEXT' ? { text: 'a', fontSize: pick(NUMS) } : {}),
        ...(random() < 0.2 ? { variableModes: { c1: 'm2' } } : {})
      }
      const id = d.add(type, pick(parents), overrides)
      if (type === 'FRAME') parents.push(id)
    }
    scripts.push([...d.ops, lint({ rules: ['no-hardcoded-colors', 'no-unbound-token-values'], config: allOn('info') })])
  }
  return scripts
}

// --- Lane W: lint fixes through the editor (editor/bridges/lint.ts, lint/fixes.ts): number
// changes merged per layer, variable bindings that still hold (with their undo), groups turned
// into frames, and deletions skipped while the layer shows. Deleting a hidden layer goes through
// the clipboard (slice E3), which no script reaches.
function fixHand(): Op[][] {
  const fixes = (requests: unknown): Op => ({ op: 'editorApplyLintFixes', requests })
  const set = (nodeId: string, changes: Op): Op => ({ nodeId, fix: { kind: 'set', changes } })
  const bindFix = (nodeId: string, path: string, variableId: string): Op => ({
    nodeId,
    fix: { kind: 'bind-variable', path, variableId, variableName: variableId }
  })
  const fill = (r: number, g: number, b: number, opacity = 1): Op => ({ ...solid(r, g, b), opacity })
  const scripts: Op[][] = []
  scripts.push([
    fixes([]),
    { op: 'editorCreate' },
    fixes('x'),
    fixes([3]),
    fixes([{ nodeId: 3, fix: { kind: 'delete' } }]),
    fixes([{ nodeId: 'a', fix: { kind: 'nope' } }]),
    fixes([{ nodeId: 'a' }]),
    fixes([set('a', { name: 3 })]),
    fixes([set('a', { x: '3' })]),
    fixes([set('a', [])]),
    fixes([bindFix('a', 'opacity', 'v')]),
    fixes([bindFix('a', 'fills/x/color', 'v')]),
    fixes([{ nodeId: 'a', fix: { kind: 'bind-variable', path: 'fills/0/color' } }]),
    fixes([]),
    fixes([set('missing', { x: 1 }), { nodeId: 'missing', fix: { kind: 'delete' } }]),
    ...END
  ])
  {
    const d = new Doc()
    const r = d.add('RECTANGLE', P, { name: 'r', x: 10.4, y: 3, width: 20.6, height: 10, cornerRadius: 5 })
    const t = d.add('TEXT', P, { name: 't', text: 'Hi', fontSize: 9 })
    const f = d.add('FRAME', P, { name: 'f', width: 100, height: 100, layoutMode: 'VERTICAL', itemSpacing: 7 })
    scripts.push([
      { op: 'editorCreate' },
      ...d.ops,
      fixes([
        set(r, { x: 10, width: 21 }),
        set(r, { y: 3, cornerRadius: 4 }),
        set(r, { x: 10 }),
        set(t, { fontSize: 12 }),
        set(f, { itemSpacing: 8, paddingTop: 0 }),
        { nodeId: r, fix: { kind: 'delete' } },
        { nodeId: r, fix: { kind: 'convert-to-frame' } }
      ]),
      { op: 'editorGetNode', id: r },
      { op: 'editorGetNode', id: t },
      { op: 'editorGetNode', id: f },
      { op: 'editorState' },
      { op: 'undoAction' },
      { op: 'editorGetNode', id: r },
      { op: 'editorGetNode', id: f },
      { op: 'redoAction' },
      { op: 'editorGetNode', id: r },
      { op: 'setReadOnly', readOnly: true },
      fixes([set(r, { x: 0 })]),
      ...END
    ])
  }
  {
    const d = new Doc()
    d.ops.push(
      collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark']]),
      variable('red', 'c1', 'COLOR', { m1: rgb(1, 0, 0), m2: rgb(0, 0, 1) }, { name: 'red' }),
      variable('half', 'c1', 'COLOR', { m1: rgb(0, 1, 0, 0.5), m2: rgb(0, 1, 0, 0.5) }, { name: 'half' }),
      variable('r8', 'c1', 'FLOAT', { m1: 8, m2: 12 }, { name: 'radius/md' }),
      variable('s16', 'c1', 'FLOAT', { m1: 16, m2: 16 }, { name: 'spacing/lg' })
    )
    const a = d.add('RECTANGLE', P, { name: 'a', width: 10, height: 10, cornerRadius: 8, fills: [fill(1, 0, 0), fill(0, 1, 0, 0.5)], strokes: [{ ...fill(1, 0, 0), weight: 1, align: 'INSIDE' }] })
    const b = d.add('RECTANGLE', P, { name: 'b', width: 10, height: 10, cornerRadius: 12, fills: [fill(0, 0, 1)] })
    const t = d.add('TEXT', P, { name: 't', text: 'Hi', fontSize: 16, textStyleId: 'S:1' })
    const comp = d.add('COMPONENT', P, { name: 'C', width: 50, height: 50, layoutMode: 'HORIZONTAL', itemSpacing: 16 })
    d.add('RECTANGLE', comp, { name: 'inner', width: 10, height: 10, cornerRadius: 8, fills: [fill(1, 0, 0)] })
    scripts.push([
      { op: 'editorCreate' },
      ...d.ops,
      { op: 'createInstance', componentId: comp, parent: P },
      { op: 'editorGetChildren', id: '0:8' },
      fixes([
        bindFix(a, 'fills/0/color', 'red'),
        bindFix(a, 'fills/1/color', 'half'),
        bindFix(a, 'strokes/0/color', 'red'),
        bindFix(a, 'fills/5/color', 'red'),
        bindFix(a, 'cornerRadius', 'r8'),
        bindFix(a, 'cornerRadius', 'r8'),
        bindFix(b, 'fills/0/color', 'red'),
        bindFix(b, 'cornerRadius', 'r8'),
        bindFix(b, 'cornerRadius', 'missing'),
        bindFix(t, 'fontSize', 's16'),
        bindFix('0:8', 'itemSpacing', 's16'),
        bindFix('0:9', 'fills/0/color', 'red')
      ]),
      { op: 'editorGetNode', id: a },
      { op: 'editorGetNode', id: b },
      { op: 'editorGetNode', id: '0:8' },
      { op: 'editorGetNode', id: '0:9' },
      { op: 'editorState' },
      { op: 'undoAction' },
      { op: 'editorGetNode', id: a },
      { op: 'editorGetNode', id: '0:8' },
      { op: 'editorGetNode', id: '0:9' },
      { op: 'redoAction' },
      { op: 'editorGetNode', id: a },
      { op: 'editorGetNode', id: '0:9' },
      { op: 'updateNode', id: b, changes: { variableModes: { c1: 'm2' } } },
      fixes([bindFix(b, 'cornerRadius', 'r8'), bindFix(b, 'fills/0/color', 'red')]),
      { op: 'editorGetNode', id: b },
      ...END
    ])
  }
  {
    const d = new Doc()
    const g1 = d.add('GROUP', P, { name: 'g1', width: 20, height: 20 })
    d.add('RECTANGLE', g1, { name: 'x', width: 20, height: 20 })
    const g2 = d.add('GROUP', P, { name: 'g2', width: 20, height: 20, locked: true })
    d.add('RECTANGLE', g2, { name: 'y', width: 20, height: 20 })
    const comp = d.add('COMPONENT', P, { name: 'C', width: 50, height: 50 })
    const g3 = d.add('GROUP', comp, { name: 'g3', width: 20, height: 20 })
    d.add('RECTANGLE', g3, { name: 'z', width: 20, height: 20 })
    const frame = d.add('FRAME', P, { name: 'f', width: 20, height: 20 })
    const shown = d.add('RECTANGLE', P, { name: 'shown', width: 5, height: 5 })
    scripts.push([
      { op: 'editorCreate' },
      ...d.ops,
      fixes([
        { nodeId: g1, fix: { kind: 'convert-to-frame' } },
        { nodeId: g1, fix: { kind: 'convert-to-frame' } },
        { nodeId: g2, fix: { kind: 'convert-to-frame' } },
        { nodeId: g3, fix: { kind: 'convert-to-frame' } },
        { nodeId: frame, fix: { kind: 'convert-to-frame' } },
        { nodeId: shown, fix: { kind: 'delete' } },
        set(g1, { width: 30 })
      ]),
      { op: 'editorGetNode', id: g1 },
      { op: 'editorGetNode', id: g3 },
      { op: 'editorState' },
      { op: 'undoAction' },
      { op: 'editorGetNode', id: g1 },
      { op: 'redoAction' },
      { op: 'editorGetNode', id: g1 },
      ...END
    ])
  }
  return scripts
}

// --- Lane W: linting with a design memory (lint/rules/design-memory.ts, design-memory/rules.ts,
// values.ts, check.ts): each group's allowed values from the memory and the document's variables
// and style layers, the values on each layer that break them, the rules a memory adds or
// supersedes, and the findings' severities and suggested fixes.
function memoryHand(): Op[][] {
  const scripts: Op[][] = []
  const group = (fromSystem: boolean, values: unknown[], enforce: string): Op => ({ fromSystem, values, enforce })
  const memory = (groups: Op): Op => ({
    version: 1,
    colors: group(true, [], 'refuse'),
    fonts: group(true, [], 'refuse'),
    fontSizes: group(true, [], 'warn'),
    spacing: group(true, [], 'warn'),
    radius: group(true, [], 'warn'),
    decisions: [],
    examples: [],
    ...groups
  })
  const fill = (r: number, g: number, b: number, a = 1, visible = true): Op => ({ ...solid(r, g, b), color: rgb(r, g, b, a), visible })
  const line = (r: number, g: number, b: number): Op => ({ ...fill(r, g, b), weight: 1, align: 'INSIDE' })
  const stops = (...colors: Op[]): Op => ({
    ...gradient,
    gradientStops: colors.map((color, i) => ({ color, position: i / Math.max(1, colors.length - 1) }))
  })
  const drop = (r: number, g: number, b: number, type = 'DROP_SHADOW', visible = true): Op => ({ ...shadow(3), type, visible, color: rgb(r, g, b, 0.5) })
  const lints = (): Op[] => [
    lint(),
    lint({ preset: 'recommended' }),
    lint({ preset: 'strict' }),
    lint({ rules: ['design-memory-colors', 'consistent-spacing'] }),
    lint({ config: { rules: { 'design-memory-spacing': 'info', 'consistent-radius': 'warning' } } }),
    lint({ config: { extends: 'recommended', rules: { 'design-memory-radius': 'off' } } })
  ]
  const build = (d: Doc) => {
    d.ops.push(
      collection('c1', 'Theme', [['m1', 'Light'], ['m2', 'Dark']]),
      variable('brand', 'c1', 'COLOR', { m1: rgb(0.2, 0.4, 0.8), m2: rgb(0.9, 0.9, 0.9) }, { name: 'brand/primary' }),
      variable('alias', 'c1', 'COLOR', { m1: { aliasId: 'brand' }, m2: rgb(0, 0, 0) }, { name: 'alias' }),
      variable('family', 'c1', 'STRING', { m1: '  Roboto ', m2: 'Inter' }, { name: 'font/body', scopes: ['FONT_FAMILY'] }),
      variable('plain', 'c1', 'STRING', { m1: 'Comic', m2: '' }, { name: 'plain' }),
      variable('gap', 'c1', 'FLOAT', { m1: 8, m2: 16 }, { name: 'space/md', scopes: ['GAP', 'CORNER_RADIUS'] }),
      variable('size', 'c1', 'FLOAT', { m1: 14, m2: 18 }, { name: 'text/body', scopes: ['FONT_SIZE'] }),
      variable('every', 'c1', 'FLOAT', { m1: 7, m2: 7 }, { name: 'every' })
    )
    const style = styleLayer(d, 'FILL', 'S:fill')
    d.ops.push({ op: 'updateNode', id: style, changes: { fills: [fill(0.5, 0, 0.5)], strokes: [line(0, 0.5, 0)] } })
    const text = d.add('TEXT', P, { name: 'Style T', sharedStyleType: 'TEXT', source: SRC('S:text'), fontFamily: 'Georgia', fontSize: 22 })
    const frame = d.add('FRAME', P, {
      name: 'frame', width: 300, height: 200, layoutMode: 'HORIZONTAL', itemSpacing: 9, paddingTop: 8, paddingLeft: 3,
      counterAxisSpacing: 5, cornerRadius: 6, fills: [fill(0.2, 0.4, 0.8), fill(0.21, 0.41, 0.8), fill(1, 0, 0, 1, false), stops(rgb(1, 1, 0), rgb(0, 1, 1))],
      strokes: [line(0.9, 0.1, 0.1)], effects: [drop(0, 0, 0), drop(0.3, 0.3, 0.3, 'INNER_SHADOW'), drop(1, 0, 0, 'DROP_SHADOW', false)]
    })
    d.add('FRAME', P, { name: 'wrap', layoutMode: 'HORIZONTAL', layoutWrap: 'WRAP', counterAxisSpacing: 5, itemSpacing: 8 })
    d.add('FRAME', P, { name: 'grid', layoutMode: 'GRID', itemSpacing: 3, gridColumnGap: 6, gridRowGap: 16, paddingRight: 2 })
    const t = d.add('TEXT', frame, {
      name: 'label', text: 'Hello there', fontFamily: 'Helvetica', fontSize: 15, fills: [fill(0, 0, 0)],
      styleRuns: [
        { start: 0, length: 2, style: { fontFamily: 'roboto', fontSize: 18, fills: [fill(0.5, 0, 0.5), fill(0, 1, 0)] } },
        { start: 2, length: 2, style: { fontSize: 13.995, textStyleId: 'S:text' } },
        { start: 4, length: 2, style: { fontFamily: 'Papyrus', fillStyleId: 'S:fill', fills: [fill(0, 1, 0)] } }
      ]
    })
    d.add('TEXT', P, { name: 'styled', text: 'x', fontFamily: 'Wingdings', fontSize: 40, textStyleId: 'S:text' })
    const r = d.add('RECTANGLE', P, { name: 'pill', width: 40, height: 10, cornerRadius: 5, fills: [fill(0.2, 0.4, 0.8)], fillStyleId: 'S:fill' })
    const corners = d.add('RECTANGLE', P, { name: 'corners', width: 40, height: 40, independentCorners: true, topLeftRadius: 3, topRightRadius: 8, bottomRightRadius: 0, bottomLeftRadius: 25 })
    const bound = d.add('RECTANGLE', P, { name: 'bound', width: 40, height: 40, cornerRadius: 11, fills: [fill(1, 1, 1)] })
    d.ops.push(bind(bound, 'cornerRadius', 'gap'), bind(bound, 'fills/0/color', 'brand'), bind(frame, 'itemSpacing', 'gap'))
    return { style, text, frame, t, r, corners, bound }
  }
  {
    const d = new Doc()
    build(d)
    scripts.push([
      { op: 'editorCreate' },
      ...d.ops,
      ...lints(),
      { op: 'editorSetDesignMemory', memory: memory({}) },
      ...lints(),
      { op: 'editorSetDesignMemory', memory: memory({ colors: group(false, ['#FF0000', '#3366CC'], 'warn'), fonts: group(false, ['Inter', 'helvetica'], 'refuse'), fontSizes: group(false, [12, 16], 'refuse'), spacing: group(false, [], 'refuse'), radius: group(false, [4], 'off') }) },
      ...lints(),
      { op: 'editorSetDesignMemory', memory: memory({ colors: group(true, ['#000000'], 'refuse'), spacing: group(true, [0, 4, 12], 'refuse'), radius: group(true, [2, 24], 'refuse') }) },
      ...lints(),
      { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
      lint(),
      ...END
    ])
  }
  {
    // no system values at all, so every group is off; then a memory on a bare document
    const d = new Doc()
    d.add('RECTANGLE', P, { name: 'r', width: 30, height: 30, cornerRadius: 3, fills: [fill(1, 0, 0)] })
    scripts.push([
      { op: 'editorCreate' },
      ...d.ops,
      { op: 'editorSetDesignMemory', memory: memory({}) },
      ...lints(),
      { op: 'editorSetDesignMemory', memory: memory({ colors: group(false, ['#FE0101'], 'refuse'), radius: group(false, [3.005], 'warn') }) },
      ...lints(),
      ...END
    ])
  }
  // generated: the same document under random memories
  const random = mulberry32(SEED + 7)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const enforce = () => pick(['refuse', 'warn', 'off'])
  const some = <T>(list: readonly T[]): T[] => list.filter(() => random() < 0.4)
  for (let n = 0; n < 30; n++) {
    const d = new Doc()
    build(d)
    const count = Math.floor(random() * 6)
    const ops: Op[] = []
    for (let i = 0; i < count; i++) {
      ops.push(node(pick(['RECTANGLE', 'FRAME', 'TEXT', 'ELLIPSE']), P, {
        name: `g${i}`,
        width: pick([10, 40, 100]),
        height: pick([10, 40, 100]),
        cornerRadius: pick([0, 2, 4, 8, 9, 20, 50]),
        fills: [fill(pick([0, 0.2, 0.5, 1]), pick([0, 0.4, 1]), pick([0, 0.8, 1]))],
        ...(random() < 0.5 ? { layoutMode: pick(['HORIZONTAL', 'VERTICAL', 'GRID', 'NONE']), itemSpacing: pick([0, 4, 8, 10]), paddingBottom: pick([0, 4, 16]) } : {}),
        ...(random() < 0.4 ? { fontFamily: pick(['Inter', 'Roboto', 'Georgia', 'Arial']), fontSize: pick([12, 14, 15, 18, 22]) } : {})
      }))
    }
    scripts.push([
      { op: 'editorCreate' },
      ...d.ops,
      ...ops,
      {
        op: 'editorSetDesignMemory',
        memory: memory({
          colors: group(random() < 0.6, some(['#FF0000', '#3366CC', '#000000', '#FFFFFF', '#00FF00']), enforce()),
          fonts: group(random() < 0.6, some(['Inter', 'Roboto', 'Arial']), enforce()),
          fontSizes: group(random() < 0.6, some([12, 14, 16, 22]), enforce()),
          spacing: group(random() < 0.6, some([0, 4, 8, 16]), enforce()),
          radius: group(random() < 0.6, some([2, 4, 8, 24]), enforce())
        })
      },
      lint(),
      lint({ preset: pick(['recommended', 'strict', 'accessibility']) }),
      lint({ rules: some(['design-memory-colors', 'design-memory-fonts', 'design-memory-font-sizes', 'design-memory-spacing', 'design-memory-radius', 'consistent-spacing', 'consistent-radius']) })
    ])
  }
  return scripts
}

/** The square and outline glyphs the icon hand scripts place and swap. */
const NET = (size: number): Op => ({
  vertices: [{ x: 0, y: 0 }, { x: size, y: 0 }, { x: size, y: size }, { x: 0, y: size }],
  segments: [
    { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
  ],
  regions: []
})
const path = (size: number, fill: string | null, stroke: string | null): Op => ({
  vectorNetwork: NET(size),
  fill,
  fillOpacity: 1,
  stroke,
  strokeWidth: 2,
  strokeCap: 'round',
  strokeJoin: 'round'
})
const icon = (prefix: string, name: string, width: number, height: number, paths: Op[]): Op => ({
  prefix,
  name,
  width,
  height,
  paths
})
const ICONS: Op = {
  'test:box': icon('test', 'box', 24, 24, [path(24, 'currentColor', null)]),
  'test:outline': icon('test', 'outline', 24, 24, [path(24, null, 'currentColor')]),
  'test:two': icon('test', 'two', 24, 24, [path(24, 'currentColor', null), path(24, '#00ff00', null)]),
  'test:big': icon('test', 'big', 48, 24, [path(48, 'currentColor', null)])
}
/** The icons the async icon-action scripts insert: the same glyphs plus options and an empty one. */
const ACTION_ICONS: Op = {
  ...ICONS,
  'test:empty': icon('test', 'empty', 24, 24, []),
  'mat:home': {
    ...icon('mat', 'home', 24, 24, [path(24, 'currentColor', null)]),
    options: { opsz: 24, wght: 400, FILL: 0, GRAD: 0 }
  },
  'mat:star': {
    ...icon('mat', 'star', 24, 24, [path(24, '#ff0000', null)]),
    options: { opsz: 24, wght: 400, FILL: 0, GRAD: 0 }
  }
}
const createWithIcons = (): Op => ({ op: 'editorCreate', icons: ICONS })
/** The first segment spells `tangentStart` wrong, a key the typed graph drops. */
const typoNet = (size: number): Op => {
  const net = NET(size) as { segments: Record<string, unknown>[] } & Op
  const segments = net.segments.map((segment, index) =>
    index === 0 ? { ...segment, tangenZStart: { x: 0, y: 0 } } : segment
  )
  return { ...net, segments }
}
const place = (name: string, extra: Op = {}): Op => ({
  op: 'editorPlaceIcon',
  name,
  parentId: P,
  size: 24,
  ...rgb(1, 0, 0),
  ...extra
})
const swap = (frameId: string, name: string): Op => ({ op: 'editorSwapIcon', frameId, name })
const read = (id: string): Op[] => [{ op: 'editorGetNode', id }, { op: 'editorGetChildren', id }]

/** Icon hand scripts: placement, identity, overrides, swap names and colors, resized frames. */
function iconHand(): Op[][] {
  return [
    [createWithIcons(), place('test:box'), ...read('0:3'), ...END],
    [createWithIcons(), place('test:box', { size: 12 }), ...read('0:3'), ...END],
    [
      createWithIcons(),
      place('test:box', { overrides: { x: 5, y: 6, name: 'Named' } }),
      ...read('0:3'),
      ...END
    ],
    [createWithIcons(), place('test:box', { identity: false }), ...read('0:3'), ...END],
    [createWithIcons(), place('test:outline'), ...read('0:3'), ...END],
    [createWithIcons(), place('test:two'), ...read('0:3'), ...END],
    [createWithIcons(), place('test:big', { size: 48 }), ...read('0:3'), ...END],
    // Swap keeps the frame's position and color; a layer named after the icon takes the new name.
    [createWithIcons(), place('test:box'), swap('0:3', 'test:outline'), ...read('0:3'), ...END],
    [
      createWithIcons(),
      place('test:box'),
      { op: 'updateNode', id: '0:3', changes: { name: 'Mine' } },
      swap('0:3', 'test:outline'),
      ...read('0:3'),
      ...END
    ],
    // A resized frame is swapped at the shape it has, not as a square.
    [
      createWithIcons(),
      place('test:box'),
      { op: 'updateNode', id: '0:3', changes: { width: 40, height: 20 } },
      swap('0:3', 'test:outline'),
      ...read('0:3'),
      ...END
    ],
    // Swapping a frame that is not an icon does nothing.
    [
      createWithIcons(),
      { op: 'createNode', type: 'FRAME', parent: P, overrides: { x: 0, y: 0, width: 24, height: 24 } },
      swap('0:3', 'test:box'),
      ...read('0:3'),
      ...END
    ],
    // Detach forgets the icon and its paths' tint, keeping the paths as drawn.
    [createWithIcons(), place('test:box'), { op: 'editorDetachIcon', frameId: '0:3' }, ...read('0:3'), ...END],
    [createWithIcons(), { op: 'editorDetachIcon', frameId: '9:9' }, ...END],
    [createWithIcons(), { op: 'editorDetachIcon' }, ...END],
    // A network key the typed graph drops: the canonical node check refuses the final graph.
    [
      {
        op: 'editorCreate',
        icons: {
          'test:typo': icon('test', 'typo', 24, 24, [
            { ...path(24, 'currentColor', null), vectorNetwork: typoNet(24) }
          ])
        }
      },
      place('test:typo'),
      ...END
    ],
    // Argument errors and unknown names.
    [createWithIcons(), { op: 'editorPlaceIcon', name: 'test:nope', parentId: P, size: 24, ...rgb(1, 0, 0) }, ...END],
    [createWithIcons(), { op: 'editorPlaceIcon', name: 'test:box', size: 24, ...rgb(1, 0, 0) }, ...END],
    // Redrawing a bound icon (`loadBoundIcons`, editor/icons.ts:187): the variable's name swaps
    // the frame; an unknown, unchanged or invalid name leaves it and still asks for a render.
    [
      createWithIcons(),
      collection('c1', 'Theme', [['m1', 'Light']]),
      variable('v1', 'c1', 'STRING', { m1: 'test:box' }),
      node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
      bind('0:3', 'iconName', 'v1'),
      { op: 'editorRefreshVariables', variables: ['v1'] },
      ...read('0:3'),
      { op: 'editorEvents' },
      ...END
    ],
    [
      createWithIcons(),
      collection('c1', 'Theme', [['m1', 'Light']]),
      variable('v1', 'c1', 'STRING', { m1: 'nope:missing' }),
      node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
      bind('0:3', 'iconName', 'v1'),
      { op: 'editorRefreshVariables', variables: ['v1'] },
      ...read('0:3'),
      { op: 'editorEvents' },
      ...END
    ],
    [
      createWithIcons(),
      collection('c1', 'Theme', [['m1', 'Light']]),
      variable('v1', 'c1', 'STRING', { m1: 'lucide:home' }),
      node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
      bind('0:3', 'iconName', 'v1'),
      { op: 'editorRefreshVariables', variables: ['v1'] },
      ...read('0:3'),
      ...END
    ],
    [
      createWithIcons(),
      collection('c1', 'Theme', [['m1', 'Light']]),
      variable('v1', 'c1', 'STRING', { m1: 'Not A Name' }),
      node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
      bind('0:3', 'iconName', 'v1'),
      { op: 'editorRefreshVariables', variables: ['v1'] },
      ...read('0:3'),
      ...END
    ],
    [
      createWithIcons(),
      collection('c1', 'Theme', [['m1', 'Light']]),
      variable('v1', 'c1', 'STRING', { m1: 'test:box' }),
      node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
      bind('0:3', 'iconName', 'v1'),
      { op: 'editorUpdateVariableValue', id: 'v1', modeId: 'm1', value: 'test:outline' },
      ...read('0:3'),
      { op: 'editorEvents' },
      ...END
    ],
    [
      createWithIcons(),
      collection('c1', 'Theme', [['m1', 'Light']]),
      variable('v1', 'c1', 'STRING', { m1: 'test:two' }),
      node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
      bind('0:3', 'iconName', 'v1'),
      { op: 'editorRefreshVariables', subtrees: ['0:3'] },
      ...read('0:3'),
      ...END
    ],
    [
      createWithIcons(),
      node('FRAME', P, { width: 24, height: 24, pluginData: [iconData('lucide:home')] }),
      { op: 'editorRefreshVariables' },
      ...read('0:3'),
      ...END
    ],
    [createWithIcons(), swap('9:9', 'test:box'), ...END],
    // The icon name is read before the other arguments, as the TS op does.
    [createWithIcons(), { op: 'editorPlaceIcon', name: 'test:nope', size: 24, ...rgb(1, 0, 0) }, ...END],
    [createWithIcons(), { op: 'editorSwapIcon', name: 'test:nope' }, ...END],
    [{ op: 'editorCreate', icons: 3 }, ...END]
  ]
}

/** `describeDesignMemory` and `checkDesignValues`, as the MCP `design_memory` tool calls them. */
function memoryToolHand(): Op[][] {
  const group = (fromSystem: boolean, values: unknown[], enforce: string): Op => ({ fromSystem, values, enforce })
  const check = (proposal: Op): Op => ({ op: 'designMemoryCheck', proposal })
  const set = (memory: Op | null): Op => ({ op: 'editorSetDesignMemory', memory })
  return [
    // `designMemoryCheck` before any editor or memory: its first result is the failure.
    [check({})],
    [{ op: 'editorDesignMemory' }, { op: 'designMemoryDescribe' }, check({})],
    [{ op: 'editorDesignMemory' }, check({ colors: ['#FF0000'] })],
    [{ op: 'editorDesignMemory' }, set(MEMORY), { op: 'designMemoryDescribe' }],
    [{ op: 'editorDesignMemory' }, set(MEMORY), { op: 'designMemoryDescribe', limit: 1 }],
    [{ op: 'editorDesignMemory' }, set(MEMORY), { op: 'designMemoryDescribe', limit: 0 }],
    [{ op: 'editorDesignMemory' }, set(MEMORY), { op: 'designMemoryDescribe', limit: 'x' }],
    [
      { op: 'editorDesignMemory' },
      set(MEMORY),
      check({
        colors: ['#FF0000', '#ff0001', '#123456', 'nope', 3],
        fonts: ['Inter', 'inter', ' Comic Sans '],
        fontSizes: [12, 13, 0, -2, '16', 'x'],
        spacing: [4, 4.005, 0, 4.2, -1],
        radius: [0, 3, '2', 4]
      })
    ],
    [{ op: 'editorDesignMemory' }, set({ ...MEMORY, colors: group(false, [], 'off') }), check({ colors: ['#000000'] })],
    [{ op: 'editorDesignMemory' }, set({ ...MEMORY, spacing: group(false, [4], 'refuse') }), check({ spacing: [8, 4] })],
    [{ op: 'editorDesignMemory' }, set({ ...MEMORY, fonts: group(false, ['Inter'], 'refuse') }), check({ fonts: ['Inter', 'Ileri'] })],
    [{ op: 'editorDesignMemory' }, set(MEMORY), check({ spacing: [4], radius: [4] })],
    [{ op: 'editorDesignMemory' }, set({ ...MEMORY, examples: [{ nodeId: '0:3' }, { nodeId: '9:9' }, { nodeId: 4 }] }), { op: 'designMemoryDescribe' }],
    [{ op: 'editorDesignMemory' }, set(MEMORY), check({ colors: [], fonts: [], fontSizes: [], spacing: [], radius: [] })]
  ]
}

/** Icon action scripts (`createIconActions`, editor/icons.ts): insert, swap, reset and options. */
function iconActionHand(): Op[][] {
  const createWithIcons = (): Op => ({ op: 'editorCreate', icons: ACTION_ICONS })
  const state: Op = { op: 'editorState' }
  const events: Op = { op: 'editorEvents' }
  const get = (id: string): Op => ({ op: 'getNode', id })
  const children = (id: string): Op => ({ op: 'getChildren', id })
  return [
    // Insert at the middle of the view, in the page; undo deletes it, redo puts it back.
    [
      createWithIcons(),
      { op: 'editorInsertIcon', name: 'test:box' },
      get('0:3'),
      state,
      events,
      { op: 'undoAction' },
      state,
      children(P),
      { op: 'redoAction' },
      get('0:3'),
      state,
      events
    ],
    // A color and a panned, zoomed view put the icon where the view's middle is.
    [
      createWithIcons(),
      { op: 'setViewport', panX: 100, panY: -50, zoom: 2 },
      { op: 'editorInsertIcon', name: 'test:box', ...rgb(0.2, 0.4, 0.6, 0.5) },
      get('0:3'),
      children('0:3'),
      state
    ],
    // Inside the entered container, the icon is placed relative to the container's origin.
    [
      createWithIcons(),
      { op: 'createNode', type: 'FRAME', parent: P, overrides: { x: 10, y: 20, width: 100, height: 100 } },
      { op: 'enterContainer', id: '0:3' },
      { op: 'editorInsertIcon', name: 'test:outline' },
      get('0:3'),
      get('0:4'),
      children('0:4'),
      state
    ],
    // Undo puts the previous selection back; redo selects the icon again.
    [
      createWithIcons(),
      { op: 'createNode', type: 'RECTANGLE', parent: P, overrides: { x: 1, y: 2, width: 5, height: 5 } },
      { op: 'select', ids: ['0:3'] },
      { op: 'editorInsertIcon', name: 'test:box' },
      state,
      events,
      { op: 'undoAction' },
      state,
      events,
      { op: 'redoAction' },
      get('0:4'),
      state,
      events
    ],
    // Unknown and empty icons fail as fetchIcon does.
    [createWithIcons(), { op: 'editorInsertIcon', name: 'test:nope' }, state],
    [createWithIcons(), { op: 'editorInsertIcon', name: 'test:empty' }, state],
    // Swapping in the same set keeps the icon's options; another set drops them.
    [
      createWithIcons(),
      { op: 'editorInsertIcon', name: 'mat:home' },
      { op: 'editorSetIconOptions', frameId: '0:3', options: { wght: 600 } },
      get('0:3'),
      state,
      { op: 'editorSwapIconGlyph', frameId: '0:3', name: 'mat:star' },
      get('0:3'),
      state,
      { op: 'undoAction' },
      get('0:3'),
      state,
      { op: 'redoAction' },
      get('0:3')
    ],
    [
      createWithIcons(),
      { op: 'editorInsertIcon', name: 'mat:home' },
      { op: 'editorSwapIconGlyph', frameId: '0:3', name: 'test:box' },
      get('0:3'),
      { op: 'editorSwapIconGlyph', frameId: '0:3', name: 'mat:star' },
      get('0:3')
    ],
    // Reset redraws the icon as placed, discarding path edits, as one undo step.
    [
      createWithIcons(),
      { op: 'editorInsertIcon', name: 'test:box' },
      { op: 'updateNode', id: '0:4', changes: { name: 'edited', fills: [] } },
      get('0:3'),
      { op: 'editorResetIcon', frameId: '0:3' },
      get('0:3'),
      state,
      { op: 'undoAction' },
      get('0:3'),
      { op: 'redoAction' },
      get('0:3')
    ],
    // Options are set over the icon's own, as one undo step.
    [
      createWithIcons(),
      { op: 'editorInsertIcon', name: 'mat:home' },
      { op: 'editorSetIconOptions', frameId: '0:3', options: { FILL: 1, GRAD: 50 } },
      get('0:3'),
      state,
      { op: 'undoAction' },
      get('0:3'),
      state,
      { op: 'redoAction' },
      get('0:3')
    ],
    // A frame that is not an icon leaves swap, reset and options alone.
    [
      createWithIcons(),
      { op: 'editorSwapIconGlyph', frameId: '9:9', name: 'mat:star' },
      { op: 'editorResetIcon', frameId: '9:9' },
      { op: 'editorSetIconOptions', frameId: '9:9', options: { wght: 100 } },
      { op: 'createNode', type: 'RECTANGLE', parent: P, overrides: { x: 0, y: 0, width: 10, height: 10 } },
      { op: 'editorSwapIconGlyph', frameId: '0:3', name: 'test:nope' },
      { op: 'editorResetIcon', frameId: '0:3' },
      state
    ],
    // Swapping an icon frame to a name the provider lacks fails without changing it.
    [
      createWithIcons(),
      { op: 'editorInsertIcon', name: 'test:box' },
      { op: 'editorSwapIconGlyph', frameId: '0:3', name: 'test:nope' },
      get('0:3'),
      state
    ],
    // Argument errors.
    [
      createWithIcons(),
      { op: 'editorInsertIcon' },
      { op: 'editorInsertIcon', name: 'test:box', g: 1 },
      { op: 'editorInsertIcon', name: 'test:box', r: 1 },
      { op: 'editorSwapIconGlyph' },
      { op: 'editorResetIcon' },
      { op: 'editorSetIconOptions', frameId: '0:3', options: 3 },
      state
    ],
    [{ op: 'editorInsertIcon', name: 'test:box' }],
    [{ op: 'editorInsertIcon', name: 'test:box', ...rgb(1, 0, 0) }]
  ]
}

const lines = [
  ...[
    ...HAND,
    ...lintHand(),
    ...iconHand(),
    ...generated(SEED),
    ...generatedLint(SEED + 1),
    ...contrastHand(),
    ...tokenHand(),
    ...fixHand(),
    ...memoryHand(),
    ...memoryToolHand()
  ].map((ops) => JSON.stringify({ fn: 'runEditorE7Script', args: [JSON.stringify(ops)] })),
  ...iconActionHand().map((ops) =>
    JSON.stringify({ fn: 'runEditorIconScript', args: [JSON.stringify(ops)] })
  )
]
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
