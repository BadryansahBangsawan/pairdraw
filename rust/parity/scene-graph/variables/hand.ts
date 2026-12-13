/**
 * Hand-written S3 driver scripts: every variable member and helper op, with its error paths
 * (missing arguments, unknown ids, refused values, wrong binding types, listeners that throw).
 */
import { FORMULA_SCRIPTS } from './formulas.ts'
import { TOKEN_SOURCE_SCRIPTS } from './token-sources.ts'
import { UNIFORM_SCRIPTS } from './uniforms.ts'

type Op = Record<string, unknown>

const RED = { r: 1, g: 0, b: 0, a: 1 }
const BLUE = { r: 0, g: 0, b: 1, a: 0.5 }
const fill = (color: object, opacity = 1) => ({ type: 'SOLID', color, opacity, visible: true })
const stroke = (color: object) => ({ ...fill(color), weight: 1, align: 'CENTER' })

/** Collection 0:3 (modes 0:4 and 0:5 "Dark"), variables 0:6 red, 0:7 size, 0:8 label, 0:9 flag,
 * frame 0:10 and rectangle 0:11 with a fill and a stroke, text 0:12. */
export const SETUP: Op[] = [
  { op: 'createCollection', name: 'Colors' },
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  { op: 'createVariable', name: 'red', type: 'COLOR', collectionId: '0:3', value: RED },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:3', value: 10 },
  { op: 'createVariable', name: 'label', type: 'STRING', collectionId: '0:3' },
  { op: 'createVariable', name: 'flag', type: 'BOOLEAN', collectionId: '0:3' },
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { width: 100, height: 100, fills: [fill(BLUE)] } },
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:10',
    overrides: { width: 10, height: 10, fills: [fill(BLUE), fill(RED, 0.3)], strokes: [stroke(BLUE)] }
  },
  { op: 'createNode', type: 'TEXT', parent: '0:10', overrides: { text: 'hi' } }
]

const state: Op = { op: 'variablesState' }
const s = (name: string, ops: Op[]) => ({ name, ops: [...SETUP, ...ops, state] })

function firstModeId(modes: unknown[]): string {
  const first = modes[0]
  return typeof first === 'object' && first !== null && 'modeId' in first && typeof first.modeId === 'string' ? first.modeId : ''
}

const collection = (id: string, modes: unknown[], extra: object = {}) => ({
  id,
  name: id,
  modes,
  defaultModeId: firstModeId(modes),
  variableIds: [],
  ...extra
})
const variable = (id: string, collectionId: string, valuesByMode: object, extra: object = {}) => ({
  id,
  name: id,
  type: 'COLOR',
  collectionId,
  valuesByMode,
  description: '',
  hiddenFromPublishing: false,
  ...extra
})

export const HAND_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  { name: 'empty state', ops: [state] },
  s('setup', [
    { op: 'getLiveVariables' },
    { op: 'getLiveCollections' },
    { op: 'getVariablesForCollection', collectionId: '0:3' },
    { op: 'getVariablesForCollection', collectionId: 'missing' },
    { op: 'getVariablesByType', type: 'COLOR' },
    { op: 'getVariablesByType', type: 'NOPE' },
    { op: 'getVariablesByType' },
    { op: 'getActiveModeId', collectionId: '0:3' },
    { op: 'getActiveModeId', collectionId: 'missing' },
    { op: 'getActiveModeId' },
    { op: 'isEntityIdTaken', id: '0:4' },
    { op: 'isEntityIdTaken', id: '0:5' },
    { op: 'isEntityIdTaken', id: '0:6' },
    { op: 'entityIdMinter', count: 3 }
  ]),
  s('create errors', [
    { op: 'createVariable', name: 'x', type: 'FLOAT', collectionId: 'missing' },
    { op: 'createVariable', name: 'x', type: 'BAD', collectionId: '0:3' },
    { op: 'createVariable', type: 'FLOAT', collectionId: '0:3' },
    { op: 'createVariable', name: 'x', type: 'FLOAT' },
    { op: 'createVariable', name: 'x', type: 'FLOAT', collectionId: '0:3', value: { expression: 'FORMULA' } },
    { op: 'createVariable', name: 'x', type: 'FLOAT', collectionId: '0:3', value: { $undefined: true } },
    { op: 'createVariable', name: 'x', type: 'FLOAT', collectionId: '0:3', value: null },
    { op: 'createVariable', name: 'x', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 1, b: 1 } },
    { op: 'createVariable', name: 'x', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 1, b: 1, a: 1, z: 0 } },
    { op: 'createVariable', name: 'x', type: 'COLOR', collectionId: '0:3', value: { aliasId: 3 } },
    { op: 'createVariable', name: 'nan', type: 'FLOAT', collectionId: '0:3', value: { $num: 'NaN' } },
    { op: 'createVariable', name: 'alias', type: 'COLOR', collectionId: '0:3', value: { aliasId: '0:6' } },
    { op: 'createCollection' },
    { op: 'createMode', collectionId: 'missing', name: 'x' },
    { op: 'createMode', collectionId: '0:3' },
    { op: 'createMode', collectionId: '0:3', name: 'Copy', sourceModeId: '0:5' },
    { op: 'createMode', collectionId: '0:3', name: 'Copy', sourceModeId: 'missing' }
  ]),
  s('add collection and variable', [
    { op: 'addCollection', collection: collection('c2', [{ modeId: 'm1', name: 'A' }, { modeId: 'm2', name: 'B', condition: '.b' }]) },
    { op: 'addVariable', variable: variable('v1', 'c2', { m1: RED, m2: BLUE }) },
    { op: 'addVariable', variable: variable('v2', 'c2', { m2: { aliasId: 'v1' } }, { scopes: ['ALL_FILLS'], codeSyntax: { WEB: '--x' } }) },
    { op: 'addVariable', variable: variable('v3', 'nowhere', { 1: 3, b: 4, 0: 5 }, { type: 'FLOAT' }) },
    { op: 'addVariable', variable: variable('v1', 'c2', { m1: BLUE }, { deleted: true }) },
    { op: 'addVariable', variable: variable('v4', 'c2', {}, { deleted: { $undefined: true } }) },
    { op: 'addCollection', collection: collection('c2', [{ modeId: 'm3', name: 'C' }], { deleted: true, key: 'k' }) },
    { op: 'getLiveVariables' },
    { op: 'getLiveCollections' },
    { op: 'liveVariables' },
    { op: 'deletedVariablesOf', collectionId: 'c2' },
    { op: 'getVariablesForCollection', collectionId: 'c2' },
    { op: 'getActiveModeId', collectionId: 'c2' },
    { op: 'isEntityIdTaken', id: 'm3' },
    { op: 'isEntityIdTaken', id: 'm1' }
  ]),
  s('checker errors', [
    { op: 'addVariable' },
    { op: 'addVariable', variable: 3 },
    { op: 'addVariable', variable: {} },
    { op: 'addVariable', variable: variable('x', 'c', {}, { id: 3 }) },
    { op: 'addVariable', variable: variable('x', 'c', {}, { type: 'X' }) },
    { op: 'addVariable', variable: variable('x', 'c', {}, { type: 4 }) },
    { op: 'addVariable', variable: variable('x', 'c', [], {}) },
    { op: 'addVariable', variable: variable('x', 'c', { a: [] }) },
    { op: 'addVariable', variable: variable('x', 'c', {}, { hiddenFromPublishing: 1 }) },
    { op: 'addVariable', variable: variable('x', 'c', {}, { deleted: false }) },
    { op: 'addVariable', variable: variable('x', 'c', {}, { other: 1 }) },
    { op: 'addVariable', variable: variable('x', 'c', {}, { 7: 1 }) },
    { op: 'addVariable', variable: { id: 'x', name: 'x' } },
    { op: 'addVariable', variable: { name: 'x', valuesByMode: { m: null } } },
    { op: 'addCollection' },
    { op: 'addCollection', collection: [] },
    { op: 'addCollection', collection: { id: 'c' } },
    { op: 'addCollection', collection: collection('c', [3]) },
    { op: 'addCollection', collection: collection('c', [{ modeId: 'm' }]) },
    { op: 'addCollection', collection: collection('c', [{ modeId: 'm', name: 'n', x: 1 }]) },
    { op: 'addCollection', collection: collection('c', [{ modeId: 'm', name: 'n', sortPosition: 5 }]) },
    { op: 'addCollection', collection: collection('c', {} as unknown as object[]) },
    { op: 'addCollection', collection: { ...collection('c', []), variableIds: [1] } },
    { op: 'addCollection', collection: { ...collection('c', []), variableIds: 'x' } },
    { op: 'addCollection', collection: { ...collection('c', []), deleted: 'yes' } },
    { op: 'addCollection', collection: { ...collection('c', []), odd: 1 } }
  ]),
  s('modes', [
    { op: 'setActiveMode', collectionId: '0:3', modeId: '0:5' },
    { op: 'getActiveModeId', collectionId: '0:3' },
    { op: 'resolveVariable', variableId: '0:6' },
    { op: 'addMode', collectionId: '0:3', modeId: 'x1', name: 'Extra' },
    { op: 'addMode', collectionId: '0:3', modeId: 'x2', name: 'Extra2', sourceMode: '0:5' },
    { op: 'addMode', collectionId: 'missing', modeId: 'x3', name: 'n' },
    { op: 'addMode', collectionId: '0:3', name: 'n' },
    { op: 'renameMode', collectionId: '0:3', modeId: 'x1', name: 'Renamed' },
    { op: 'renameMode', collectionId: '0:3', modeId: 'missing', name: 'n' },
    { op: 'renameMode', collectionId: 'missing', modeId: 'x1', name: 'n' },
    { op: 'setDefaultMode', collectionId: '0:3', modeId: 'x2' },
    { op: 'setDefaultMode', collectionId: '0:3', modeId: 'missing' },
    { op: 'setDefaultMode', collectionId: 'missing', modeId: 'x2' },
    { op: 'modesInListedOrder', collectionId: '0:3' },
    { op: 'modesDefaultFirst', collectionId: '0:3' },
    { op: 'modesInListedOrder', collectionId: 'missing' },
    { op: 'updateNode', id: '0:11', changes: { variableModes: { '0:3': '0:5' } } },
    { op: 'removeMode', collectionId: '0:3', modeId: '0:5' },
    { op: 'getActiveModeId', collectionId: '0:3' },
    { op: 'removeMode', collectionId: '0:3', modeId: 'x2' },
    { op: 'removeMode', collectionId: '0:3', modeId: 'missing' },
    { op: 'removeMode', collectionId: '0:3', modeId: '0:4' },
    { op: 'removeMode', collectionId: '0:3', modeId: 'x1' },
    { op: 'removeMode', collectionId: 'missing', modeId: 'x1' }
  ]),
  s('sort positions', [
    {
      op: 'addCollection',
      collection: collection('c2', [
        { modeId: 'a', name: 'A', sortPosition: 'P' },
        { modeId: 'b', name: 'B' },
        { modeId: 'c', name: 'C', sortPosition: '!' },
        { modeId: 'd', name: 'D', sortPosition: '' }
      ])
    },
    { op: 'modesInListedOrder', collectionId: 'c2' },
    { op: 'modesDefaultFirst', collectionId: 'c2' },
    { op: 'setDefaultMode', collectionId: 'c2', modeId: 'b' },
    { op: 'modesInListedOrder', collectionId: 'c2' },
    { op: 'setDefaultMode', collectionId: 'c2', modeId: 'd' },
    { op: 'setDefaultMode', collectionId: 'c2', modeId: 'c' },
    { op: 'removeMode', collectionId: 'c2', modeId: 'c' }
  ]),
  s('resolution', [
    { op: 'addCollection', collection: collection('c2', [{ modeId: 'm1', name: 'A' }, { modeId: 'm2', name: 'B' }]) },
    { op: 'addVariable', variable: variable('a1', 'c2', { m1: { aliasId: '0:6' }, m2: { aliasId: 'a2' } }) },
    { op: 'addVariable', variable: variable('a2', 'c2', { m1: { aliasId: 'a1' }, m2: { aliasId: 'a1' } }) },
    { op: 'addVariable', variable: variable('f1', 'c2', { m2: 7 }, { type: 'FLOAT' }) },
    { op: 'addVariable', variable: variable('f2', 'c2', { m1: { aliasId: '0:6' } }, { type: 'FLOAT' }) },
    { op: 'addVariable', variable: variable('f3', 'c2', { m1: { $num: 'Infinity' } }, { type: 'FLOAT' }) },
    { op: 'addVariable', variable: variable('s1', 'c2', { m1: 'text' }, { type: 'STRING' }) },
    { op: 'addVariable', variable: variable('e1', 'c2', {}) },
    { op: 'resolveVariable', variableId: 'a1' },
    { op: 'resolveVariable', variableId: 'a1', modeId: 'm2' },
    { op: 'resolveVariable', variableId: 'a1', modeId: '' },
    { op: 'resolveVariable', variableId: 'a1', visited: ['0:6'] },
    { op: 'resolveVariable', variableId: 'a1', visited: ['x', 'x', 'y'] },
    { op: 'resolveVariable', variableId: 'f1' },
    { op: 'resolveVariable', variableId: 'f1', modeId: 'm9' },
    { op: 'resolveVariable', variableId: 'f2' },
    { op: 'resolveVariable', variableId: 'f3' },
    { op: 'resolveVariable', variableId: 'e1' },
    { op: 'resolveVariable', variableId: 'missing' },
    { op: 'resolveVariable' },
    { op: 'resolveVariable', variableId: 'a1', visited: 'x' },
    { op: 'resolveColorVariable', variableId: 'a1' },
    { op: 'resolveColorVariable', variableId: 'f1' },
    { op: 'resolveNumberVariable', variableId: 'f1' },
    { op: 'resolveNumberVariable', variableId: '0:6' },
    { op: 'setActiveMode', collectionId: 'c2', modeId: 'm2' },
    { op: 'resolveVariable', variableId: 'a1' },
    { op: 'resolveVariable', variableId: 'f1' },
    { op: 'updateNode', id: '0:10', changes: { variableModes: { c2: 'm1', '0:3': '0:5' } } },
    { op: 'resolveVariableForNode', nodeId: '0:11', variableId: 'a1' },
    { op: 'resolveVariableForNode', nodeId: '0:11', variableId: 'a1', fallback: 'default' },
    { op: 'resolveVariableForNode', nodeId: '0:2', variableId: 'a1', fallback: 'default' },
    { op: 'resolveVariableForNode', nodeId: '0:2', variableId: 'a1', fallback: 'bad' },
    { op: 'resolveColorVariableForNode', nodeId: '0:11', variableId: 'a1' },
    { op: 'resolveNumberVariableForNode', nodeId: '0:11', variableId: 'f1' },
    { op: 'resolveStringVariableForNode', nodeId: '0:11', variableId: 's1' },
    { op: 'resolveStringVariableForNode', nodeId: 'missing', variableId: 's1' },
    { op: 'getNodeVariableModeId', nodeId: '0:11', collectionId: 'c2' },
    { op: 'getNodeVariableModeId', nodeId: '0:2', collectionId: 'c2' },
    { op: 'getNodeVariableModeId', nodeId: '0:2' },
    { op: 'getNodeExplicitVariableModeId', nodeId: '0:11', collectionId: 'c2' },
    { op: 'getNodeExplicitVariableModeId', nodeId: '0:2', collectionId: 'c2' },
    { op: 'resolvedVariableModes', id: '0:11' },
    { op: 'resolvedVariableModes', id: 'missing' },
    { op: 'collectionsResolving', ids: ['a1', 'f2', 'missing'] },
    { op: 'variableValueInMode', variableId: 'f1', modeId: 'm1' },
    { op: 'variableValueInMode', variableId: 'e1', modeId: 'm1' },
    { op: 'variableValueInMode', variableId: 'missing', modeId: 'm1' }
  ]),
  s('bindings', [
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/0/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/1/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:11', field: 'strokes/0/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/2/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/0/color', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/0/color', variableId: 'missing' },
    { op: 'bindVariable', nodeId: 'missing', field: 'fills/0/color', variableId: 'missing' },
    { op: 'bindVariable', nodeId: '0:11', field: 'width', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:11', field: 'width', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:12', field: 'text', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'text', variableId: '0:9' },
    { op: 'bindVariable', nodeId: '0:12', field: 'fontFamily', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'visible', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'visible', variableId: '0:9' },
    { op: 'bindVariable', nodeId: '0:12', field: 'iconName', variableId: '0:9' },
    { op: 'bindVariable', nodeId: '0:12', field: 'iconName', variableId: '0:8' },
    { op: 'bindVariable', nodeId: '0:12', field: 'effects/0/color', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'effects/0/radius', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'layoutGrids/0/count', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'layoutGrids/0/count', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:12', field: 'fills/0/uniforms/speed', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'nonsense', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'fills/x/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:12' },
    { op: 'hasBoundPaints', id: '0:11' },
    { op: 'hasBoundPaints', id: '0:12' },
    { op: 'hasBoundPaints', id: 'missing' },
    { op: 'paintColorApplied', id: '0:11', field: 'fills/0/color' },
    { op: 'paintColorApplied', id: '0:11', field: 'fills/9/color' },
    { op: 'shownPaintBindings', id: '0:11' },
    { op: 'unbindVariable', nodeId: '0:11', field: 'fills/1/color' },
    { op: 'unbindVariable', nodeId: '0:11', field: 'missing' },
    { op: 'unbindVariable', nodeId: 'missing', field: 'width' },
    { op: 'unbindVariable', nodeId: '0:11', field: 'width' },
    { op: 'removeVariable', id: '0:6' },
    { op: 'removeVariable', id: 'missing' },
    { op: 'removeCollection', id: '0:3' },
    { op: 'removeCollection', id: 'missing' }
  ]),
  s('effects', [
    {
      op: 'updateNode',
      id: '0:11',
      changes: {
        effects: [
          { type: 'LAYER_BLUR', color: RED, offset: { x: 0, y: 0 }, radius: 4, spread: 0, visible: true },
          { type: 'DROP_SHADOW', color: RED, offset: { x: 1, y: 2 }, radius: 4, spread: 0, visible: true }
        ]
      }
    },
    { op: 'bindVariable', nodeId: '0:11', field: 'effects/0/spread', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:11', field: 'effects/0/radius', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:11', field: 'effects/0/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:11', field: 'effects/1/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:11', field: 'effects/1/offsetX', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:11', field: 'effects/7/offsetY', variableId: '0:7' }
  ]),
  s('bound paints follow modes', [
    { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: '0:5', value: BLUE },
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/0/color', variableId: '0:6' },
    { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { variableModes: { '0:3': '0:5' } } },
    { op: 'reparentNode', id: '0:11', parent: '0:13' },
    { op: 'getNode', id: '0:11' },
    { op: 'insertChildAt', id: '0:11', parent: '0:10', index: 0 },
    { op: 'insertChildAt', id: '0:11', parent: '0:10', index: 1 },
    { op: 'cloneTree', id: '0:11', parent: '0:13' },
    { op: 'updateNode', id: '0:11', changes: { fills: [fill({ r: 0, g: 1, b: 0, a: 1 })] } },
    { op: 'updateNode', id: '0:11', changes: { fills: [fill({ r: 0, g: 1, b: 0, a: 1 }), fill(RED)] } },
    { op: 'refreshBoundPaints', id: '0:11' },
    { op: 'setActiveMode', collectionId: '0:3', modeId: '0:5' },
    { op: 'refreshBoundPaints', id: '0:11' },
    { op: 'refreshBoundPaintsIn', id: '0:2' },
    { op: 'applyBoundPaintColor', id: '0:11', field: 'fills/0/color' },
    { op: 'applyBoundPaintColor', id: '0:11', field: 'width' },
    { op: 'applyBoundPaintColorsIn', id: '0:2' },
    { op: 'applyBoundPaintColorsIn', id: 'missing' },
    { op: 'copiesComponentPaints', id: '0:11', list: 'fills' },
    { op: 'copiesComponentPaints', id: '0:11', list: 'bad' },
    { op: 'subtreeNodes', ids: ['0:2', 'missing'] },
    { op: 'applyImportedStateDuring', ops: [{ op: 'reparentNode', id: '0:11', parent: '0:13' }] },
    { op: 'deleteNode', id: '0:11' },
    { op: 'paintColorApplied', id: '0:11', field: 'fills/0/color' }
  ]),
  s('instances', [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2' },
    { op: 'createNode', type: 'INSTANCE', parent: '0:2', overrides: { componentId: '0:13' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:14', overrides: { fills: [fill(BLUE)] } },
    { op: 'createNode', type: 'INSTANCE', parent: '0:14', overrides: { componentId: '0:13' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:16', overrides: { fills: [fill(BLUE)] } },
    { op: 'findInstanceAncestor', id: '0:17' },
    { op: 'findInstanceAncestor', id: '0:11' },
    { op: 'variableBindingOwner', id: '0:17' },
    { op: 'variableBindingOwner', id: 'missing' },
    { op: 'bindVariable', nodeId: '0:17', field: 'fills/0/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:17', field: 'width', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:16', field: 'opacity', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:15', field: 'fills/0/color', variableId: '0:6' },
    { op: 'copiesComponentPaints', id: '0:17', list: 'fills' },
    { op: 'copiesComponentPaints', id: '0:15', list: 'strokes' },
    { op: 'unbindVariable', nodeId: '0:17', field: 'width' },
    { op: 'updateNode', id: '0:17', changes: { variableModes: { '0:3': '0:5' } } },
    { op: 'removeMode', collectionId: '0:3', modeId: '0:5' },
    { op: 'removeVariable', id: '0:6' }
  ]),
  s('updateVariable mutators', [
    { op: 'updateVariable', id: '0:6', mutator: 'rename', name: 'crimson' },
    { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: 'x', value: 3 },
    { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: 'x', value: { expression: 'X' } },
    { op: 'updateVariable', id: '0:6', mutator: 'markDeleted' },
    { op: 'updateVariable', id: '0:6', mutator: 'throws' },
    { op: 'updateVariable', id: '0:6', mutator: 'nope' },
    { op: 'updateVariable', id: 'missing', mutator: 'rename', name: 'n' },
    { op: 'updateVariable', id: '0:7' },
    { op: 'updateVariableCollection', id: '0:3', mutator: 'rename', name: 'C2' },
    { op: 'updateVariableCollection', id: '0:3', mutator: 'setDefaultModeId', modeId: '0:5' },
    { op: 'updateVariableCollection', id: '0:3', mutator: 'throws' },
    { op: 'updateVariableCollection', id: '0:3', mutator: 'nope' },
    { op: 'updateVariableCollection', id: 'missing', mutator: 'throws' },
    { op: 'getLiveVariables' }
  ]),
  s('listeners that throw', [
    { op: 'observeNodeChanges', name: 'boom', hooks: ['beforeVariables'], throws: 'beforeVariables' },
    { op: 'createVariable', name: 'x', type: 'FLOAT', collectionId: '0:3' },
    { op: 'removeVariable', id: '0:7' },
    { op: 'addMode', collectionId: '0:3', modeId: 'q', name: 'q' },
    { op: 'unsubscribe', name: 'boom' },
    { op: 'onNodeEvents', name: 'loud', events: ['updated'], throws: 'updated' },
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/0/color', variableId: '0:6' },
    { op: 'unbindVariable', nodeId: '0:11', field: 'fills/0/color' },
    { op: 'unsubscribe', name: 'loud' }
  ]),
  s('text runs', [
    {
      op: 'updateNode',
      id: '0:12',
      changes: {
        variableBindingScales: { fontSize: 2 },
        styleRuns: [
          { start: 0, length: 1, style: { boundVariables: { fontSize: '0:7' } } },
          { start: 1, length: 1, style: { boundVariables: { fontSize: '0:7', lineHeight: '0:7' }, variableBindingScales: { fontSize: 3 } } },
          { start: 1, length: 1, style: { fontSize: 3 } }
        ]
      }
    },
    { op: 'bindVariable', nodeId: '0:12', field: 'fontSize', variableId: '0:7' },
    { op: 'bindVariable', nodeId: '0:12', field: 'lineHeight', variableId: '0:7' },
    { op: 'unbindVariable', nodeId: '0:12', field: 'lineHeight' },
    { op: 'removeVariable', id: '0:7' }
  ]),
  s('remove collection with modes on layers', [
    { op: 'updateNode', id: '0:10', changes: { variableModes: { '0:3': '0:5', other: 'x' } } },
    { op: 'addVariable', variable: variable('gone', '0:3', { '0:4': RED }, { deleted: true }) },
    { op: 'bindVariable', nodeId: '0:11', field: 'fills/0/color', variableId: 'gone' },
    { op: 'removeCollection', id: '0:3' },
    { op: 'getActiveModeId', collectionId: '0:3' }
  ]),
  {
    name: 'page name with a lone surrogate',
    ops: [
      { op: 'addPage', name: '\uD800 page \uDFFF' },
      { op: 'getPages' },
      { op: 'createCollection', name: '\uDC00' },
      state
    ]
  },
  s('unknown mutators quote lone surrogates', [
    { op: 'updateVariable', id: '0:6', mutator: '\uD83D' },
    { op: 'updateVariable', id: '0:6', mutator: 'a\uDC00b' },
    { op: 'updateVariable', id: '0:6', mutator: '\uD83D\uDE00 \uFDD0 \uFDD00041' },
    { op: 'updateVariableCollection', id: '0:3', mutator: '\uDFFFx\uD800' },
    { op: 'updateVariableCollection', id: '0:3', mutator: '\uD83D\uDE00\uFDD0' }
  ]),
  s('ids with variables', [
    { op: 'applyImportedStateDuring', generator: 'taken', ops: [{ op: 'createCollection', name: 'x' }] },
    { op: 'createNodeWithId', id: '0:6', type: 'FRAME', parent: '0:2' },
    { op: 'entityIdMinter', count: 5 }
  ]),
  s(
    'shared reader memo and the depth limit',
    (() => {
      // SETUP used 0:3..0:12; the collection is 0:13, v64 is 0:14 and v_k is 14 + (64 - k),
      // so v0 is 0:78, v1 is 0:77 and each v_k aliases v_(k+1).
      const ops: Op[] = [{ op: 'createCollection', name: 'Depth' }]
      ops.push({ op: 'createVariable', name: 'v64', type: 'COLOR', collectionId: '0:13', value: RED })
      for (let k = 63; k >= 0; k--)
        ops.push({
          op: 'createVariable',
          name: `v${k}`,
          type: 'COLOR',
          collectionId: '0:13',
          value: { aliasId: `0:${77 - k}` }
        })
      // A reads v64 then v0 in one reader (the memo carries v64 over); B reads only v0, whose 64
      // aliases pass the limit; C reads v1, one short of it.
      ops.push(
        {
          op: 'createNodeWithId',
          id: 'A',
          type: 'RECTANGLE',
          parent: '0:2',
          overrides: { width: 10, height: 10, fills: [fill(BLUE), fill(BLUE)] }
        },
        { op: 'bindVariable', nodeId: 'A', field: 'fills/0/color', variableId: '0:14' },
        { op: 'bindVariable', nodeId: 'A', field: 'fills/1/color', variableId: '0:78' },
        {
          op: 'createNodeWithId',
          id: 'B',
          type: 'RECTANGLE',
          parent: '0:2',
          overrides: { width: 10, height: 10, fills: [fill(BLUE)] }
        },
        { op: 'bindVariable', nodeId: 'B', field: 'fills/0/color', variableId: '0:78' },
        {
          op: 'createNodeWithId',
          id: 'C',
          type: 'RECTANGLE',
          parent: '0:2',
          overrides: { width: 10, height: 10, fills: [fill(BLUE)] }
        },
        { op: 'bindVariable', nodeId: 'C', field: 'fills/0/color', variableId: '0:77' },
        { op: 'applyBoundPaintColorsIn', id: '0:2' }
      )
      return ops
    })()
  ),
  s(
    'batch variable resolver shares one memo',
    (() => {
      // SETUP used 0:3..0:12. The collection is 0:13 with its default mode 0:14, the formula T is
      // 0:15, a_k is 0:16 + (62 - k) (a62 is 0:16 and aliases T; a0 is 0:78 and aliases a1), and F
      // is 0:79.
      const formula = (value: unknown) => ({ expression: 'FORMULA', type: 'COLOR', value })
      const ops: Op[] = [{ op: 'createCollection', name: 'Depth' }]
      ops.push({
        op: 'createVariable',
        name: 'T',
        type: 'COLOR',
        collectionId: '0:13',
        value: formula({ operator: 'if', operands: [true, { aliasId: '0:6' }, { aliasId: '0:6' }] })
      })
      for (let k = 62; k >= 0; k--) {
        ops.push(
          k === 62
            ? { op: 'createVariable', name: 'a62', type: 'COLOR', collectionId: '0:13', value: { aliasId: '0:15' } }
            : {
                op: 'createVariable',
                name: `a${k}`,
                type: 'COLOR',
                collectionId: '0:13',
                value: { aliasId: `0:${77 - k}` }
              }
        )
      }
      ops.push(
        {
          op: 'createVariable',
          name: 'F',
          type: 'COLOR',
          collectionId: '0:13',
          value: formula({ operator: 'if', operands: [true, { aliasId: '0:78' }, { aliasId: '0:6' }] })
        },
        {
          op: 'createNodeWithId',
          id: 'A',
          type: 'RECTANGLE',
          parent: '0:2',
          overrides: { width: 10, height: 10, fills: [fill(BLUE)] }
        },
        // F alone fails at T (64 linked variables); T read first caches it for F in one reader.
        { op: 'batchResolve', reads: [['0:11', '0:79'], ['0:11', '0:15']] },
        {
          op: 'batchResolve',
          reads: [
            ['0:11', '0:15'],
            ['0:11', '0:79'],
            ['A', '0:79'],
            ['0:11', '0:6'],
            ['0:11', 'missing'],
            ['zzz', '0:79']
          ]
        },
        { op: 'batchResolve', reads: [['0:11', '0:79']] }
      )
      return ops
    })()
  ),
  ...FORMULA_SCRIPTS,
  ...TOKEN_SOURCE_SCRIPTS,
  ...UNIFORM_SCRIPTS
]
