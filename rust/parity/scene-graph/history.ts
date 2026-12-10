/**
 * Parity driver for slice S7 of the Rust SceneGraph (history): every S1 operation (`core.ts`) and
 * the S3 variable operations (`variables.ts`), plus:
 *
 * - `UndoManager` (`undo.ts`): entries `{label, forward, inverse, coalesceKey?, name?}`, settling
 *   hooks (`undoOnBeforeHistory`), open edits and parked histories by name.
 * - `mutation-impact.ts`: `recordSceneMutations` (`impactStart`/`impactPause`/`impactStop`/
 *   `impactRead`/`impactLayoutScope`) and `collectSceneMutation` (via the async export
 *   `runCollectSceneMutation`).
 * - `checkpoint.ts`: `captureGraphCheckpoint` and `captureEditCheckpoint` (`checkpointCapture`,
 *   `checkpointAssertPropertiesOnly`, `checkpointChangedNodes`, `checkpointRestore`,
 *   `checkpointRelease`, `checkpointSnapshot`).
 * - `transfer/`: `prepareGraphTransfer` (with deterministic `crypto.randomUUID` per ADR-024),
 *   `applyGraphTransfer`, `removeGraphTransfer`, `captureTransferredState`,
 *   `prepareVariableTransfer`, `prepareNodeTransfer`, and `remapCopiedReferences`.
 *
 * The Rust counterpart is `rust/sg-history-graph-rs`.
 */
import * as v from 'valibot'

import {
  captureEditCheckpoint,
  captureGraphCheckpoint
} from '../../../packages/scene-graph/src/checkpoint.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import {
  collectSceneMutation,
  createSceneMutationImpact,
  mutationLayoutScopeIds,
  recordSceneMutations,
  type SceneMutationImpact
} from '../../../packages/scene-graph/src/mutation-impact.ts'
import {
  applyGraphTransfer,
  captureTransferredState,
  type GraphTransferPlan,
  prepareGraphTransfer,
  prepareNodeTransfer,
  prepareVariableTransfer,
  remapCopiedReferences,
  removeGraphTransfer
} from '../../../packages/scene-graph/src/transfer/index.ts'
import type {
  ComponentPropertyDefinition,
  ComponentPropertyType,
  DocumentColorSpace,
  DocumentKind,
  NodeType,
  SceneNode,
  VariableType
} from '../../../packages/scene-graph/src/types.ts'
import {
  type UndoEntry,
  type UndoHistory,
  UndoManager
} from '../../../packages/scene-graph/src/undo.ts'
import { encode, isRecord } from './core/codec.ts'
import {
  encodeNode,
  type ExtraOps,
  InvalidOpError,
  nodeFields,
  num,
  type Op,
  opList,
  optionalBool,
  optionalNum,
  optionalText,
  runGraphScriptWith,
  type ScriptRun,
  text,
  textList,
  textOrNull
} from './core.ts'
import { rejectWith } from './history/reject.ts'
import { variableOps } from './variables.ts'

interface Recorder {
  impact: SceneMutationImpact
  unbind: () => void
  paused: boolean
}

type StoredCheckpoint =
  | { kind: 'graph'; cp: ReturnType<typeof captureGraphCheckpoint> }
  | { kind: 'edit'; cp: ReturnType<typeof captureEditCheckpoint> }

interface HistoryState {
  manager: UndoManager | null
  changes: number
  names: Map<string, UndoEntry>
  entryNames: Map<UndoEntry, string>
  parked: Map<string, UndoHistory>
  edits: Map<string, () => void>
  hooks: Map<string, () => void>
  recorders: Map<string, Recorder>
  checkpoints: Map<string, StoredCheckpoint>
  sources: Map<string, SceneGraph>
  plans: Map<string, GraphTransferPlan>
  nextTransfer: number
}

const states = new WeakMap<SceneGraph, HistoryState>()

function stateOf(graph: SceneGraph): HistoryState {
  let state = states.get(graph)
  if (!state) {
    state = {
      manager: null,
      changes: 0,
      names: new Map(),
      entryNames: new Map(),
      parked: new Map(),
      edits: new Map(),
      hooks: new Map(),
      recorders: new Map(),
      checkpoints: new Map(),
      sources: new Map(),
      plans: new Map(),
      nextTransfer: 0
    }
    states.set(graph, state)
  }
  return state
}

function managerOf(state: HistoryState): UndoManager {
  if (!state.manager) throw new InvalidOpError('no undo manager')
  return state.manager
}

function objectField(op: Op, key: string): Op {
  const value = op[key]
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new InvalidOpError(`"${key}" must be an object`)
  return { ...value }
}

/** The entry an op carries in `entry`, its sides running nested operations. */
function entryOf(state: HistoryState, op: Op, run: ScriptRun): UndoEntry {
  const given = objectField(op, 'entry')
  const label = text(given, 'label')
  const forward = opList({ ops: given.forward })
  const inverse = opList({ ops: given.inverse })
  const coalesceKey = optionalText(given, 'coalesceKey')
  const name = optionalText(given, 'name')
  const entry: UndoEntry = {
    label,
    forward: () => run.runNested(forward),
    inverse: () => run.runNested(inverse),
    ...(coalesceKey === undefined ? {} : { coalesceKey })
  }
  if (name !== undefined) {
    state.names.set(name, entry)
    state.entryNames.set(entry, name)
  }
  return entry
}

function named<T>(map: Map<string, T>, op: Op, what: string, key = 'name'): T {
  const found = map.get(text(op, key))
  if (found === undefined) throw new InvalidOpError(`no such ${what}`)
  return found
}

function peeked(state: HistoryState, entry: UndoEntry | undefined): string {
  if (!entry) return 'null'
  return encode([entry.label, state.entryNames.get(entry) ?? null, entry.coalesceKey ?? null])
}

function recorderList(impact: SceneMutationImpact): string {
  return encode([
    [...impact.changedNodeIds],
    [...impact.previousParentIds],
    [...impact.currentParentIds],
    [...impact.createdNodeIds],
    [...impact.deletedNodeIds]
  ])
}

function byteArray(op: Op, key: string): Uint8Array {
  const raw = op[key]
  if (!Array.isArray(raw)) throw new InvalidOpError(`"${key}" must be a byte list`)
  const bytes = new Uint8Array(raw.length)
  for (let i = 0; i < raw.length; i++) {
    const item = raw[i]
    if (typeof item !== 'number' || !Number.isInteger(item) || item < 0 || item > 255)
      throw new InvalidOpError(`"${key}" must be a byte list`)
    bytes[i] = item
  }
  return bytes
}

function stringPairs(op: Op, key: string): Array<[string, string]> {
  const raw = op[key]
  if (raw === undefined || raw === null) return []
  if (!Array.isArray(raw)) throw new InvalidOpError(`"${key}" must be a list of string pairs`)
  const out: Array<[string, string]> = []
  for (const item of raw) {
    if (!Array.isArray(item) || item.length !== 2 || typeof item[0] !== 'string' || typeof item[1] !== 'string')
      throw new InvalidOpError(`"${key}" must be a list of string pairs`)
    out.push([item[0], item[1]])
  }
  return out
}

function encodeNodeMap(map: ReadonlyMap<string, SceneNode>): string {
  const items: string[] = []
  for (const [id, node] of map) items.push(`[${encode(id)},${encodeNode(node)}]`)
  return `[${items.join(',')}]`
}

function encodePlan(plan: GraphTransferPlan): string {
  return encode({
    nodeIds: [...plan.nodeIds],
    rootIds: plan.rootIds,
    dependencyPageIds: plan.dependencyPageIds,
    nodes: plan.nodes.map((n) => ({ id: n.id, type: n.type, parentId: n.parentId })),
    variables: plan.variables.map((variable) => variable.id),
    collections: plan.collections.map((c) => c.id),
    activeModes: [...plan.activeModes],
    images: [...plan.images].map(([h, b]) => [h, [...b]])
  })
}

/** Runs `call` with `crypto.randomUUID` returning `namespace`, then restores it (ADR-024). */
function withNamespace<R>(namespace: string, call: () => R): R {
  const random = globalThis.crypto
  const own = Object.hasOwn(random, 'randomUUID')
  const saved = random.randomUUID
  random.randomUUID = (() => namespace) as Crypto['randomUUID']
  try {
    return call()
  } finally {
    if (own) random.randomUUID = saved
    else Reflect.deleteProperty(random, 'randomUUID')
  }
}

function tamperPlan(plan: GraphTransferPlan, op: Op): void {
  const kind = text(op, 'kind')
  const nodeAt = () => {
    const idx = num(op, 'index')
    const entry = plan.nodes[idx]
    if (!entry) throw new InvalidOpError('no such plan node')
    return entry
  }
  const varAt = () => {
    const idx = num(op, 'index')
    const entry = plan.variables[idx]
    if (!entry) throw new InvalidOpError('no such plan variable')
    return entry
  }
  const colAt = () => {
    const idx = num(op, 'index')
    const entry = plan.collections[idx]
    if (!entry) throw new InvalidOpError('no such plan collection')
    return entry
  }
  switch (kind) {
    case 'addRoot':
      plan.rootIds.push(text(op, 'id'))
      return
    case 'addDependencyPage':
      plan.dependencyPageIds.push(text(op, 'id'))
      return
    case 'setNodeParent':
      nodeAt().parentId = text(op, 'parentId')
      return
    case 'setNodeId':
      nodeAt().id = text(op, 'id')
      return
    case 'setNodeType':
      nodeAt().type = text(op, 'type') as NodeType
      return
    case 'setNodeProps': {
      const entry = nodeAt()
      const fields = nodeFields(op, 'changes')
      Object.assign(entry.props, fields)
      return
    }
    case 'setNodeHierarchyProp': {
      const entry = nodeAt()
      const key = text(op, 'key')
      if (key === 'id') entry.props.id = text(op, 'value')
      else if (key === 'parentId') entry.props.parentId = textOrNull(op, 'value')
      else if (key === 'childIds') entry.props.childIds = textList(op, 'value')
      else throw new InvalidOpError('unknown hierarchy key')
      return
    }
    case 'addDescendantOverride': {
      const entry = nodeAt()
      const targetId = text(op, 'targetId')
      const field = optionalText(op, 'field')
      const value = optionalText(op, 'value')
      const overrides = entry.props.instanceOverrides ?? { self: new Map(), descendants: new Map() }
      const map = overrides.descendants.get(targetId) ?? new Map<string, unknown>()
      if (field !== undefined) map.set(field, value ?? '')
      overrides.descendants.set(targetId, map)
      entry.props.instanceOverrides = overrides
      return
    }
    case 'setVariableCollection':
      varAt().collectionId = text(op, 'collectionId')
      return
    case 'duplicateVariable':
      plan.variables.push(structuredClone(varAt()))
      return
    case 'duplicateCollection':
      plan.collections.push(structuredClone(colAt()))
      return
    case 'setCollectionDefaultMode':
      colAt().defaultModeId = text(op, 'modeId')
      return
    case 'duplicateCollectionMode': {
      const col = colAt()
      if (!col.modes[0]) throw new InvalidOpError('collection has no modes')
      col.modes.push(structuredClone(col.modes[0]))
      return
    }
    case 'removeCollectionVariableId': {
      const col = colAt()
      const varId = text(op, 'varId')
      col.variableIds = col.variableIds.filter((id) => id !== varId)
      return
    }
    case 'addCollectionVariableId':
      colAt().variableIds.push(text(op, 'varId'))
      return
    case 'addVariableValueMode':
      varAt().valuesByMode[text(op, 'modeId')] = num(op, 'value')
      return
    case 'setActiveMode':
      plan.activeModes.set(text(op, 'collectionId'), text(op, 'modeId'))
      return
    case 'setImage':
      plan.images.set(text(op, 'hash'), byteArray(op, 'bytes'))
      return
    case 'setNodePropDefs': {
      const entry = nodeAt()
      const raw = op.defs
      if (!Array.isArray(raw)) throw new InvalidOpError('"defs" must be a list')
      const defs: ComponentPropertyDefinition[] = raw.map((item) => {
        if (!isRecord(item)) throw new InvalidOpError('def must be an object')
        return {
          id: text(item, 'id'),
          name: text(item, 'name'),
          type: text(item, 'type') as ComponentPropertyType,
          defaultValue: text(item, 'defaultValue')
        }
      })
      entry.props.componentPropertyDefinitions = defs
      return
    }
    default:
      throw new InvalidOpError(`unknown tamper kind "${kind}"`)
  }
}

// eslint-disable-next-line complexity -- one case per operation
const historyOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  const state = stateOf(g)
  switch (name) {
    case 'undoCreate': {
      const limit = optionalNum(op, 'limit')
      const marks = optionalBool(op, 'marks') ?? false
      if (state.manager) throw new InvalidOpError('undo manager already exists')
      state.manager = new UndoManager({
        ...(limit === undefined ? {} : { limit }),
        onChange: () => {
          state.changes++
        },
        ...(marks
          ? {
              marks: {
                take: () => g.takeSourceMarks(),
                add: (id: string, fields: readonly string[]) => g.addSourceMarks(id, fields),
                remove: (id: string, fields: readonly string[]) => g.removeSourceMarks(id, fields),
                preserve: (replay: () => void) => {
                  g.preserveSourceMetadataDuring(replay)
                }
              }
            }
          : {})
      })
      return encode(undefined)
    }
    case 'undoExecute':
    case 'undoApply': {
      const manager = managerOf(state)
      manager.execute(entryOf(state, op, run))
      return encode(undefined)
    }
    case 'undoPush':
    case 'undoRecord': {
      const manager = managerOf(state)
      manager.record(entryOf(state, op, run))
      return encode(undefined)
    }
    case 'undoPushStep': {
      const manager = managerOf(state)
      manager.pushStep(entryOf(state, op, run))
      return encode(undefined)
    }
    case 'undoUndo':
      return encode(managerOf(state).undo())
    case 'undoRedo':
      return encode(managerOf(state).redo())
    case 'undoBeginBatch': {
      const manager = managerOf(state)
      manager.beginBatch(text(op, 'label'), optionalText(op, 'coalesceKey'))
      return encode(undefined)
    }
    case 'undoCommitBatch':
      managerOf(state).commitBatch()
      return encode(undefined)
    case 'undoRollbackBatch':
      managerOf(state).rollbackBatch()
      return encode(undefined)
    case 'undoDiscardBatches':
      managerOf(state).discardBatches()
      return encode(undefined)
    case 'undoRunBatch': {
      const manager = managerOf(state)
      const label = text(op, 'label')
      const ops = opList(op)
      const coalesceKey = optionalText(op, 'coalesceKey')
      manager.runBatch(label, () => run.runNested(ops), coalesceKey)
      return encode(undefined)
    }
    case 'undoClear':
      managerOf(state).clear()
      return encode(undefined)
    case 'undoTakeHistory': {
      const manager = managerOf(state)
      state.parked.set(text(op, 'name'), manager.takeHistory())
      return encode(undefined)
    }
    case 'undoAdoptHistory': {
      const manager = managerOf(state)
      const parked = op.name === undefined ? undefined : named(state.parked, op, 'history')
      manager.adoptHistory(parked)
      return encode(undefined)
    }
    case 'undoPushIntoParked': {
      const manager = managerOf(state)
      const parked = named(state.parked, op, 'history')
      state.parked.set(text(op, 'name'), manager.pushIntoParked(parked, entryOf(state, op, run)))
      return encode(undefined)
    }
    case 'undoParked': {
      const parked = named(state.parked, op, 'history')
      return encode([
        parked.undo.map((entry) => entry.label),
        parked.redo.map((entry) => entry.label)
      ])
    }
    case 'undoExtendLastStep': {
      const manager = managerOf(state)
      return encode(manager.extendLastStep(entryOf(state, op, run)))
    }
    case 'undoOpenEdit': {
      const manager = managerOf(state)
      const editName = text(op, 'name')
      if (state.edits.has(editName)) throw new InvalidOpError(`edit "${editName}" already exists`)
      state.edits.set(editName, manager.openEdit())
      return encode(undefined)
    }
    case 'undoCloseEdit':
      named(state.edits, op, 'edit')()
      return encode(undefined)
    case 'undoOnBeforeHistory': {
      const manager = managerOf(state)
      const hookName = text(op, 'name')
      const ops = opList(op)
      if (state.hooks.has(hookName)) throw new InvalidOpError(`hook "${hookName}" already exists`)
      state.hooks.set(
        hookName,
        manager.onBeforeHistory(() => run.runNested(ops))
      )
      return encode(undefined)
    }
    case 'undoOffBeforeHistory': {
      const off = named(state.hooks, op, 'hook')
      state.hooks.delete(text(op, 'name'))
      off()
      return encode(undefined)
    }
    case 'undoState': {
      const manager = managerOf(state)
      return `{"canRedo":${encode(manager.canRedo)},"canUndo":${encode(manager.canUndo)},"changes":${state.changes},"isBatching":${encode(manager.isBatching)},"isRecording":${encode(manager.isRecording)},"isReplaying":${encode(manager.isReplaying)},"redoLabel":${encode(manager.redoLabel)},"undoLabel":${encode(manager.undoLabel)}}`
    }
    case 'undoPeek': {
      const manager = managerOf(state)
      const depth = optionalNum(op, 'depth')
      const redo = optionalBool(op, 'redo') ?? false
      return peeked(state, redo ? manager.peekRedo(depth) : manager.peekUndo(depth))
    }
    case 'undoStateOf': {
      const manager = managerOf(state)
      return encode(manager.stateOf(named(state.names, op, 'entry')))
    }
    // mutation-impact.ts
    case 'impactStart': {
      const recorderName = text(op, 'name')
      if (state.recorders.has(recorderName))
        throw new InvalidOpError(`recorder "${recorderName}" already exists`)
      const recorder: Recorder = {
        impact: createSceneMutationImpact(),
        unbind: () => undefined,
        paused: false
      }
      recorder.unbind = recordSceneMutations(g, recorder.impact, () => !recorder.paused)
      state.recorders.set(recorderName, recorder)
      return encode(undefined)
    }
    case 'impactPause': {
      const recorder = named(state.recorders, op, 'recorder')
      recorder.paused = optionalBool(op, 'paused') ?? true
      return encode(undefined)
    }
    case 'impactStop':
      named(state.recorders, op, 'recorder').unbind()
      return encode(undefined)
    case 'impactRead':
      return recorderList(named(state.recorders, op, 'recorder').impact)
    case 'impactLayoutScope':
      return encode(mutationLayoutScopeIds(named(state.recorders, op, 'recorder').impact))
    // Document metadata, images, enabled libraries, and direct writes
    case 'setDocumentMeta': {
      if (op.documentKind !== undefined) g.documentKind = text(op, 'documentKind') as DocumentKind
      if (op.documentColorSpace !== undefined)
        g.documentColorSpace = text(op, 'documentColorSpace') as DocumentColorSpace
      if (op.figKiwiVersion !== undefined)
        g.figKiwiVersion = op.figKiwiVersion === null ? null : num(op, 'figKiwiVersion')
      if (op.figSchemaDeflated !== undefined)
        g.figSchemaDeflated =
          op.figSchemaDeflated === null ? null : byteArray(op, 'figSchemaDeflated')
      if (op.rootId !== undefined) g.rootId = text(op, 'rootId')
      return encode(undefined)
    }
    case 'getDocumentMeta':
      return encode({
        rootId: g.rootId,
        documentKind: g.documentKind,
        documentColorSpace: g.documentColorSpace,
        figKiwiVersion: g.figKiwiVersion,
        figSchemaDeflated: g.figSchemaDeflated ? [...g.figSchemaDeflated] : null
      })
    case 'setImage':
      g.images.set(text(op, 'hash'), byteArray(op, 'bytes'))
      return encode(undefined)
    case 'deleteImage':
      return encode(g.images.delete(text(op, 'hash')))
    case 'getImages':
      return encode([...g.images].map(([hash, bytes]) => [hash, [...bytes]]))
    case 'setEnabledLibrary':
      g.enabledLibraries.set(
        text(op, 'id'),
        text(op, 'value') as unknown as SceneGraph['enabledLibraries'] extends Map<string, infer V>
          ? V
          : never
      )
      return encode(undefined)
    case 'deleteEnabledLibrary':
      return encode(g.enabledLibraries.delete(text(op, 'id')))
    case 'mutateNodeDirect': {
      const node = g.getNode(text(op, 'id'))
      if (!node) throw new InvalidOpError('no such node')
      const field = text(op, 'field')
      switch (field) {
        case 'opacity':
          node.opacity = num(op, 'value')
          break
        case 'x':
          node.x = num(op, 'value')
          break
        case 'name':
          node.name = text(op, 'value')
          break
        case 'id':
          node.id = text(op, 'value')
          break
        case 'type':
          node.type = text(op, 'value') as NodeType
          break
        case 'parentId':
          node.parentId = textOrNull(op, 'value')
          break
        case 'componentId':
          node.componentId = textOrNull(op, 'value')
          break
        case 'sourceId':
          node.source.id = textOrNull(op, 'value')
          break
        default:
          throw new InvalidOpError(`unsupported direct field "${field}"`)
      }
      return encode(undefined)
    }
    case 'mutateVariableDirect': {
      const variable = g.variables.get(text(op, 'id'))
      if (!variable) throw new InvalidOpError('no such variable')
      const field = text(op, 'field')
      switch (field) {
        case 'id':
          variable.id = text(op, 'value')
          break
        case 'collectionId':
          variable.collectionId = text(op, 'value')
          break
        case 'type':
          variable.type = text(op, 'value') as VariableType
          break
        case 'name':
          variable.name = text(op, 'value')
          break
        default:
          throw new InvalidOpError(`unsupported direct variable field "${field}"`)
      }
      return encode(undefined)
    }
    case 'replaceNodeObject': {
      const id = text(op, 'id')
      const node = g.nodes.get(id)
      if (!node) return encode(false)
      g.nodes.set(id, structuredClone(node))
      return encode(true)
    }
    case 'replaceVariableObject': {
      const id = text(op, 'id')
      const variable = g.variables.get(id)
      if (!variable) return encode(false)
      g.variables.set(id, structuredClone(variable))
      return encode(true)
    }
    // checkpoint.ts
    case 'checkpointCapture': {
      const cpName = text(op, 'name')
      const kind = optionalText(op, 'kind') ?? 'graph'
      if (state.checkpoints.has(cpName))
        throw new InvalidOpError(`checkpoint "${cpName}" already exists`)
      if (kind === 'graph')
        state.checkpoints.set(cpName, { kind: 'graph', cp: captureGraphCheckpoint(g) })
      else if (kind === 'edit')
        state.checkpoints.set(cpName, { kind: 'edit', cp: captureEditCheckpoint(g) })
      else throw new InvalidOpError(`unknown checkpoint kind "${kind}"`)
      return encode(undefined)
    }
    case 'checkpointAssertPropertiesOnly': {
      const stored = named(state.checkpoints, op, 'checkpoint')
      if (stored.kind === 'graph') {
        stored.cp.assertPropertiesOnly()
        return encode(undefined)
      }
      return encodeNodeMap(stored.cp.assertPropertiesOnly())
    }
    case 'checkpointChangedNodes': {
      const stored = named(state.checkpoints, op, 'checkpoint')
      if (stored.kind !== 'edit') throw new InvalidOpError('not an edit checkpoint')
      return encodeNodeMap(stored.cp.changedNodes())
    }
    case 'checkpointRestore': {
      named(state.checkpoints, op, 'checkpoint').cp.restore()
      return encode(undefined)
    }
    case 'checkpointRelease': {
      const stored = named(state.checkpoints, op, 'checkpoint')
      if (stored.kind !== 'edit') throw new InvalidOpError('not an edit checkpoint')
      stored.cp.release()
      return encode(undefined)
    }
    case 'checkpointSnapshot': {
      const stored = named(state.checkpoints, op, 'checkpoint')
      if (stored.kind === 'graph') {
        return `{"nodes":${encodeNodeMap(stored.cp.nodes)},"variables":${encode([...stored.cp.variables.keys()])}}`
      }
      return `{"variables":${encode([...stored.cp.variables.keys()])}}`
    }
    // transfer/
    case 'transferSourceCreate': {
      const srcName = text(op, 'name')
      const ops = opList(op)
      let captured: SceneGraph | null = null
      runGraphScriptWith(JSON.stringify([...ops, { op: '__captureSource' }]), (n, o, r) => {
        if (n === '__captureSource') {
          captured = r.graph
          return 'null'
        }
        return historyOps(n, o, r)
      })
      if (!captured) throw new InvalidOpError('failed to capture source graph')
      state.sources.set(srcName, captured)
      return encode(undefined)
    }
    case 'transferPrepare': {
      const planName = text(op, 'name')
      const source = named(state.sources, op, 'source', 'source')
      const rootIds = textList(op, 'rootIds')
      const dependencyPageIds = textList(op, 'dependencyPageIds')
      const parentId = text(op, 'parentId')
      const namespace = optionalText(op, 'namespace') ?? `xfer-${++state.nextTransfer}`
      const plan = withNamespace(namespace, () =>
        prepareGraphTransfer({ source, rootIds, dependencyPageIds, target: g, parentId })
      )
      state.plans.set(planName, plan)
      return encodePlan(plan)
    }
    case 'transferTamper': {
      const plan = named(state.plans, op, 'plan', 'plan')
      tamperPlan(plan, op)
      return encode(undefined)
    }
    case 'transferApply': {
      const plan = named(state.plans, op, 'plan', 'plan')
      applyGraphTransfer(g, plan)
      return encode(undefined)
    }
    case 'transferRemove': {
      const plan = named(state.plans, op, 'plan', 'plan')
      removeGraphTransfer(g, plan)
      return encode(undefined)
    }
    case 'transferCaptureState': {
      const outName = text(op, 'name')
      const plan = named(state.plans, op, 'plan', 'plan')
      const snap = captureTransferredState(g, plan)
      state.plans.set(outName, snap)
      return encodePlan(snap)
    }
    case 'transferPrepareVariables': {
      const source = named(state.sources, op, 'source', 'source')
      const res = prepareVariableTransfer(
        [...source.variables.values()],
        [...source.variableCollections.values()],
        {
          variables: new Map(stringPairs(op, 'variablesMap')),
          collections: new Map(stringPairs(op, 'collectionsMap')),
          modes: new Map(stringPairs(op, 'modesMap'))
        }
      )
      return encode({
        variables: res.variables.map((item) => [
          item.id,
          item.collectionId,
          Object.keys(item.valuesByMode)
        ]),
        collections: res.collections.map((c) => [
          c.id,
          c.defaultModeId,
          c.modes.map((m) => m.modeId),
          c.variableIds
        ])
      })
    }
    case 'transferPrepareNode': {
      const node = g.getNode(text(op, 'id'))
      if (!node) throw new InvalidOpError('no such node')
      const propertyTypes = new Map<string, ComponentPropertyType>(
        stringPairs(op, 'propertyTypesMap').map(([k, t]) => [k, t as ComponentPropertyType])
      )
      const res = prepareNodeTransfer(node, {
        nodes: new Map(stringPairs(op, 'nodesMap')),
        variables: new Map(stringPairs(op, 'variablesMap')),
        collections: new Map(stringPairs(op, 'collectionsMap')),
        modes: new Map(stringPairs(op, 'modesMap')),
        styles: new Map(stringPairs(op, 'stylesMap')),
        properties: new Map(stringPairs(op, 'propertiesMap')),
        propertyTypes
      })
      return encode({
        componentId: res.componentId ?? null,
        boundVariables: res.boundVariables ?? {},
        variableModes: res.variableModes ?? {},
        fillStyleId: res.fillStyleId ?? null
      })
    }
    case 'remapCopiedReferences': {
      remapCopiedReferences(g, new Map(stringPairs(op, 'mappedIds')))
      return encode(undefined)
    }
    default:
      return variableOps(name, op, run)
  }
}

/** Runs `script` with the S1, S3 and S7 operations on a fresh graph; see the file comment. */
export function runHistoryScript(script: string): string {
  return runGraphScriptWith(script, historyOps)
}

const scriptSchema = v.pipe(v.string(), v.parseJson(), v.array(v.unknown()))

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

/**
 * Runs an async script of S1, S3, S7 and `collectSceneMutation` operations on a fresh graph,
 * awaiting each `collectSceneMutation` call so its `finally { unbind() }` runs before later ops.
 */
export async function runCollectSceneMutation(script: string): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  let captured: ScriptRun | null = null
  runGraphScriptWith('[{"op":"__grab"}]', (n, o, r) => {
    if (n === '__grab') {
      captured = r
      return 'null'
    }
    return historyOps(n, o, r)
  })
  if (!captured) return '{"error":"failed to initialize script run"}'
  const run: ScriptRun = captured
  const results: string[] = []
  for (const item of parsed.output) {
    if (isRecord(item) && item.op === 'collectSceneMutation') {
      try {
        const ops = opList(item)
        const resultValue = optionalText(item, 'result') ?? null
        const asyncOp = optionalBool(item, 'asyncOp') ?? false
        const reject = optionalText(item, 'reject')
        const collected = await collectSceneMutation(
          run.graph,
          asyncOp
            ? async () => {
                await Promise.resolve()
                run.runNested(ops)
                if (reject !== undefined) rejectWith(reject)
                return resultValue
              }
            : () => {
                run.runNested(ops)
                if (reject !== undefined) rejectWith(reject)
                return resultValue
              }
        )
        results.push(
          `{"ok":{"result":${encode(collected.result)},"impact":${recorderList(collected.impact)},"layoutScope":${encode(mutationLayoutScopeIds(collected.impact))}}}`
        )
      } catch (error) {
        results.push(`{"err":${encode(errorText(error))}}`)
      }
    } else {
      try {
        run.runNested([item])
        results.push('{"ok":true}')
      } catch (error) {
        results.push(`{"err":${encode(errorText(error))}}`)
      }
    }
  }
  const nodes = [...run.graph.nodes.values()].map(encodeNode)
  return `{"results":[${results.join(',')}],"nodes":[${nodes.join(',')}]}`
}
