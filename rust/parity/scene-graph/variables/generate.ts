/**
 * Fixed-seed generator of random S3 driver scripts: collections, modes and variables created,
 * aliased, updated and removed, layers created and moved, bindings on paints and numbers, mode
 * overrides on layers, active-mode switches and refreshes. After each operation it reads the state
 * through the driver and picks the next targets from the entities that exist.
 */
import { isRecord } from '../core/codec.ts'
import { prng } from '../core/generate.ts'
import { runVariablesScript } from '../variables.ts'

type Op = Record<string, unknown>

interface State {
  variables: Array<{ id: string; type: string; collectionId: string }>
  collections: Array<{ id: string; modes: string[] }>
  nodes: string[]
}

const TYPES = ['COLOR', 'FLOAT', 'STRING', 'BOOLEAN']
const NODE_TYPES = ['FRAME', 'RECTANGLE', 'ELLIPSE', 'TEXT', 'GROUP', 'COMPONENT', 'INSTANCE']
const FIELDS = ['fills/0/color', 'fills/1/color', 'strokes/0/color', 'width', 'opacity', 'itemSpacing', 'visible', 'text']

function readState(ops: Op[]): State {
  const result: unknown = JSON.parse(runVariablesScript(JSON.stringify([...ops, { op: 'variablesState' }])))
  const state: State = { variables: [], collections: [], nodes: [] }
  if (!isRecord(result)) return state
  const results = Array.isArray(result.results) ? result.results : []
  const last: unknown = results[results.length - 1]
  const vars = isRecord(last) && isRecord(last.ok) ? last.ok : {}
  for (const v of Array.isArray(vars.variables) ? vars.variables : []) {
    if (isRecord(v) && typeof v.id === 'string' && typeof v.type === 'string' && typeof v.collectionId === 'string') {
      state.variables.push({ id: v.id, type: v.type, collectionId: v.collectionId })
    }
  }
  for (const c of Array.isArray(vars.collections) ? vars.collections : []) {
    if (!isRecord(c) || typeof c.id !== 'string' || !Array.isArray(c.modes)) continue
    const modes = c.modes.flatMap((m: unknown) => (isRecord(m) && typeof m.modeId === 'string' ? [m.modeId] : []))
    state.collections.push({ id: c.id, modes })
  }
  for (const n of Array.isArray(result.nodes) ? result.nodes : []) {
    // The root and the first page stay as parents: cloning the page into itself recurses until
    // the TS stack overflows (see `core/generate.ts`).
    if (isRecord(n) && typeof n.id === 'string' && n.id !== '0:1' && n.id !== '0:2') state.nodes.push(n.id)
  }
  return state
}

function color(rand: () => number): object {
  const c = () => Math.round(rand() * 100) / 100
  return { r: c(), g: c(), b: c(), a: c() }
}

function value(rand: () => number, type: string, state: State): unknown {
  if (state.variables.length > 0 && rand() < 0.2) {
    return { aliasId: state.variables[Math.floor(rand() * state.variables.length)]?.id }
  }
  if (type === 'COLOR') return color(rand)
  if (type === 'FLOAT') return Math.round(rand() * 400) / 4
  if (type === 'STRING') return `s${Math.floor(rand() * 10)}`
  return rand() < 0.5
}

/** `count` scripts of `length` operations each, deterministic in `seed`. */
export function generateVariableScripts(seed: number, count: number, length: number): Op[][] {
  const rand = prng(seed)
  const pick = <T>(list: readonly T[]): T | undefined => list[Math.floor(rand() * list.length)]
  const scripts: Op[][] = []
  for (let s = 0; s < count; s += 1) {
    const ops: Op[] = [{ op: 'createCollection', name: 'C' }]
    for (let i = 0; i < length; i += 1) {
      const state = readState(ops)
      const c = pick(state.collections)
      const v = pick(state.variables)
      const node = pick(state.nodes)
      const mode = c ? pick(c.modes) : undefined
      const r = rand()
      if (r < 0.12 && c) {
        const type = pick(TYPES) ?? 'COLOR'
        ops.push({ op: 'createVariable', name: `v${i}`, type, collectionId: c.id, value: value(rand, type, state) })
      } else if (r < 0.2) {
        const parent = rand() < 0.4 ? pick(state.nodes) : '0:2'
        const fills = [{ type: 'SOLID', color: color(rand), opacity: 1, visible: true }]
        ops.push({ op: 'createNode', type: pick(NODE_TYPES), parent, overrides: { fills, strokes: fills } })
      } else if (r < 0.32 && node && v) {
        ops.push({ op: 'bindVariable', nodeId: node, field: pick(FIELDS), variableId: v.id })
      } else if (r < 0.38 && c) {
        ops.push({ op: 'createMode', collectionId: c.id, name: `m${i}`, sourceModeId: rand() < 0.5 ? mode : undefined })
      } else if (r < 0.44 && c && mode) {
        ops.push({ op: 'setActiveMode', collectionId: c.id, modeId: mode })
      } else if (r < 0.5 && node && c && mode) {
        ops.push({ op: 'updateNode', id: node, changes: { variableModes: { [c.id]: mode } } })
      } else if (r < 0.56 && v && mode) {
        ops.push({ op: 'updateVariable', id: v.id, mutator: 'setValue', modeId: mode, value: value(rand, v.type, state) })
      } else if (r < 0.6 && node) {
        ops.push({ op: 'reparentNode', id: node, parent: pick(state.nodes) ?? '0:2' })
      } else if (r < 0.64 && node) {
        ops.push({ op: 'unbindVariable', nodeId: node, field: pick(FIELDS) })
      } else if (r < 0.67 && c && mode) {
        ops.push({ op: 'removeMode', collectionId: c.id, modeId: mode })
      } else if (r < 0.7 && c && mode) {
        ops.push({ op: 'setDefaultMode', collectionId: c.id, modeId: mode })
      } else if (r < 0.73 && v) {
        ops.push({ op: 'removeVariable', id: v.id })
      } else if (r < 0.75 && c) {
        ops.push({ op: 'removeCollection', id: c.id })
      } else if (r < 0.78) {
        ops.push({ op: 'createCollection', name: `c${i}` })
      } else if (r < 0.82 && node && v) {
        ops.push({ op: 'resolveVariableForNode', nodeId: node, variableId: v.id, fallback: rand() < 0.5 ? 'default' : 'active' })
      } else if (r < 0.86 && node) {
        ops.push({ op: 'cloneTree', id: node, parent: '0:2' })
      } else if (r < 0.9 && node) {
        ops.push({ op: 'deleteNode', id: node })
      } else if (r < 0.94 && node) {
        ops.push({ op: 'refreshBoundPaintsIn', id: node })
      } else if (v) {
        ops.push({ op: 'resolveVariable', variableId: v.id, modeId: mode })
      } else {
        ops.push({ op: 'getLiveVariables' })
      }
    }
    ops.push({ op: 'variablesState' })
    scripts.push(ops)
  }
  return scripts
}
