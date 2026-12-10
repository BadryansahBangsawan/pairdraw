/**
 * Parity driver for slice S1 of the Rust SceneGraph (graph core, no variables): builds a fresh
 * `SceneGraph` with a counter id generator ("0:1", "0:2", ...), runs a JSON list of operations,
 * and returns one JSON text:
 *
 *     {"results":[...],"events":[...],"rootId":...,"state":{...},"nodes":[...]}
 *
 * - `results`: one `{"ok":value}` or `{"error":"Name: message"}` per operation, in the order the
 *   operations finish. A scope (`{"op":"withLayoutMutations","ops":[...]}`) runs its nested list
 *   inside the scope; a nested error is recorded and then thrown on, so it ends the scope, and the
 *   scope's own result follows its nested ones. A top-level error does not stop the script.
 * - `events`: every delivery to a listener the script holds, in order, as
 *   `[listener, event, flags, ...args]`; `flags` names the scope getters true at delivery
 *   (L layout, D derived layout, I imported state, C component derived, S source metadata).
 *   Before the first operation, "main" listens to every node event and "recorder" to every
 *   change hook; scripts add and remove listeners by name (one namespace for both kinds).
 * - `state`: the graph's public bookkeeping (`positionPreviewVersion`, `instanceIndex`,
 *   `connectorIds`); `nodes`: every node in map order.
 *
 * Values use the markers of `core/codec.ts` both ways. Members that forward into `Variables.*`,
 * `Instances.*` or `HitTest.*` belong to slices S3, S4 and S2 and fail with `InvalidOp`.
 *
 * A slice driver reuses all of this through `runGraphScriptWith(script, extraOps)`: its
 * `ExtraOps` function handles the slice's own operations and the op readers exported here parse
 * their arguments. The Rust counterpart is `sg_script::run_graph_script_with`.
 */
import * as v from 'valibot'

import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type {
  NodeChangeObserver,
  NodeType,
  SceneGraphEventHandlers,
  SceneNode
} from '../../../packages/scene-graph/src/types.ts'
import { decode, encode, isRecord } from './core/codec.ts'
import { canonicalNode, canonicalNodeFields, checkNode, checkNodeFields } from './types/check.ts'

// ---------------------------------------------------------------------------------------------
// Integration points: the typed node model of ADR-029 (`types/check.ts`).

/** One node as the output and the events show it: its canonical text (`canonicalNode`). */
export function encodeNode(node: SceneNode): string {
  return canonicalNode(node)
}

const INVALID_FIELD = 'InvalidField: '

/** The checker's error without its `InvalidField: ` prefix, which the thrown error's name adds. */
function fieldReason(problem: string | null): string {
  return (problem ?? '').slice(INVALID_FIELD.length)
}

/**
 * Why `fields` do not match `Partial<SceneNode>`'s TS types, or null when they do (ADR-029). The
 * op then fails with the checker's error, `InvalidField: <path>: <problem>`.
 */
function checkFields(fields: Record<string, unknown>): string | null {
  const problem = checkNodeFields(fields)
  return problem === null ? null : fieldReason(problem)
}

/** A `SceneNode` member name; `checkNodeFields` refuses any other key as an unknown field. */
function isNodeKey(name: string): name is keyof SceneNode {
  return checkNodeFields({ [name]: undefined }) === null
}

/** A whole node that `checkNode` accepts. */
function isSceneNode(value: unknown): value is SceneNode {
  return checkNode(value) === null
}

// ---------------------------------------------------------------------------------------------

export class InvalidOpError extends Error {
  override name = 'InvalidOp'
}

class FieldTypeError extends Error {
  override name = 'InvalidField'
}

const NODE_TYPES: ReadonlySet<string> = new Set<NodeType>([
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
])

function isNodeType(value: string): value is NodeType {
  return NODE_TYPES.has(value)
}

/** Members of `SceneGraph` this driver leaves to a later slice. */
const LATER_SLICES: Record<string, string> = {
  addVariable: 'S3',
  removeVariable: 'S3',
  updateVariable: 'S3',
  updateVariableCollection: 'S3',
  addCollection: 'S3',
  createVariable: 'S3',
  createCollection: 'S3',
  createMode: 'S3',
  removeCollection: 'S3',
  getActiveModeId: 'S3',
  getNodeVariableModeId: 'S3',
  setActiveMode: 'S3',
  addMode: 'S3',
  removeMode: 'S3',
  renameMode: 'S3',
  setDefaultMode: 'S3',
  resolveVariable: 'S3',
  resolveColorVariable: 'S3',
  resolveNumberVariable: 'S3',
  resolveColorVariableForNode: 'S3',
  resolveNumberVariableForNode: 'S3',
  resolveVariableForNode: 'S3',
  resolveStringVariableForNode: 'S3',
  getVariablesForCollection: 'S3',
  getVariablesByType: 'S3',
  getLiveVariables: 'S3',
  getLiveCollections: 'S3',
  bindVariable: 'S3',
  unbindVariable: 'S3',
  hitTest: 'S2',
  hitTestDeep: 'S2',
  hitTestSelectable: 'S2',
  hitTestOpenContainer: 'S2',
  isOpenContainer: 'S2',
  isPointInNode: 'S2',
  hitTestDropTarget: 'S2',
  createInstance: 'S4',
  populateInstanceChildren: 'S4',
  swapInstanceComponent: 'S4',
  syncInstances: 'S4',
  syncInstancesTogether: 'S4',
  syncInstance: 'S4',
  detachInstance: 'S4',
  getMainComponent: 'S4',
  getInstances: 'S4'
}

const NODE_EVENTS = [
  'created',
  'updated',
  'previewUpdated',
  'deleted',
  'reparented',
  'reordered'
] as const
type NodeEvent = (typeof NODE_EVENTS)[number]

const CHANGE_HOOKS = ['before', 'created', 'beforeVariables', 'pause', 'resume'] as const
type ChangeHook = (typeof CHANGE_HOOKS)[number]

export type Op = Record<string, unknown>

// ---------------------------------------------------------------------------------------------
// Reading operation fields.

export function text(op: Op, key: string): string {
  const value = op[key]
  if (typeof value !== 'string') throw new InvalidOpError(`"${key}" must be a string`)
  return value
}

export function optionalText(op: Op, key: string): string | undefined {
  return op[key] === undefined ? undefined : text(op, key)
}

export function textOrNull(op: Op, key: string): string | null {
  return op[key] === null ? null : text(op, key)
}

/** A number, with the `$num` markers for NaN, the infinities and -0. */
export function num(op: Op, key: string): number {
  const value = decode(op[key])
  if (typeof value !== 'number') throw new InvalidOpError(`"${key}" must be a number`)
  return value
}

export function optionalNum(op: Op, key: string): number | undefined {
  return op[key] === undefined ? undefined : num(op, key)
}

export function optionalBool(op: Op, key: string): boolean | undefined {
  const value = op[key]
  if (value === undefined) return undefined
  if (typeof value !== 'boolean') throw new InvalidOpError(`"${key}" must be a boolean`)
  return value
}

export function textList(op: Op, key: string): string[] {
  const value = op[key] ?? []
  if (!Array.isArray(value) || !value.every((item) => typeof item === 'string'))
    throw new InvalidOpError(`"${key}" must be a list of strings`)
  return value
}

/**
 * Refuses copying `id` under `parent` when `parent` is `id` or inside its subtree (ADR-030): TS
 * recurses there until the stack overflows, at a depth that changes between runs.
 */
export function refuseCloneIntoOwnSubtree(graph: SceneGraph, id: string, parent: string): void {
  if (graph.isDescendant(parent, id)) throw new InvalidOpError('cannot clone a layer into its own subtree')
}

export function opList(op: Op): unknown[] {
  const value = op.ops ?? []
  if (!Array.isArray(value)) throw new InvalidOpError('"ops" must be a list')
  return value
}

/** Node fields from a script, checked against the TS types (`checkFields`). */
export function nodeFields(op: Op, key: string): Partial<SceneNode> {
  const value = decode(op[key] ?? {})
  if (!isRecord(value)) throw new InvalidOpError(`"${key}" must be an object`)
  const problem = checkFields(value)
  if (problem !== null) throw new FieldTypeError(problem)
  // The fields are checked above, once `checkFields` checks them.
  return value as Partial<SceneNode>
}

function nodeType(op: Op): NodeType {
  const type = text(op, 'type')
  if (!isNodeType(type)) throw new InvalidOpError('unsupported node type')
  return type
}

function nodeId(node: SceneNode | null | undefined): string {
  return encode(node?.id ?? node)
}

// ---------------------------------------------------------------------------------------------

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

/** The run a slice driver's extra ops see: its graph, and nested lists run as a scope runs them. */
export interface ScriptRun {
  readonly graph: SceneGraph
  /** Runs nested `ops`: each records its result, and the first error ends the list and is thrown. */
  runNested(ops: unknown[]): void
}

/**
 * A slice driver's own operations: the encoded result (`encode`, `encodeNode`) when it handles the
 * op named `name`, or `undefined` to leave the op to S1. It sees each op before S1 does, so it may
 * also take an op S1 leaves to a later slice. Errors it throws become the op's error result.
 */
export type ExtraOps = (name: string, op: Op, run: ScriptRun) => string | undefined

const noExtraOps: ExtraOps = () => undefined

class Run implements ScriptRun {
  readonly graph: SceneGraph
  readonly results: string[] = []
  readonly events: string[] = []
  private readonly unbinds = new Map<string, () => void>()
  private importedCounter = 0

  private readonly extraOps: ExtraOps

  constructor(extraOps: ExtraOps) {
    this.extraOps = extraOps
    let counter = 0
    this.graph = new SceneGraph(() => `0:${++counter}`)
    this.subscribeEvents('main', NODE_EVENTS, undefined)
    this.subscribeChanges('recorder', CHANGE_HOOKS, undefined)
  }

  private flags(): string {
    const g = this.graph
    return [
      g.isApplyingLayout ? 'L' : '',
      g.isApplyingDerivedLayout ? 'D' : '',
      g.isApplyingImportedState ? 'I' : '',
      g.isApplyingComponentDerived ? 'C' : '',
      g.isPreservingSourceMetadata ? 'S' : ''
    ].join('')
  }

  private deliver(listener: string, event: string, args: string[], throws: boolean): void {
    this.events.push(`[${[encode(listener), encode(event), encode(this.flags()), ...args].join(',')}]`)
    if (throws) throw new Error(`listener ${listener} threw on ${event}`)
  }

  private claim(name: string): void {
    if (this.unbinds.has(name)) throw new InvalidOpError(`listener "${name}" already exists`)
  }

  subscribeEvents(name: string, events: readonly string[], throwsOn: string | undefined): void {
    this.claim(name)
    const on = (event: NodeEvent) => events.includes(event)
    const send = (event: NodeEvent, args: string[]) =>
      this.deliver(name, event, args, throwsOn === event)
    const handlers: SceneGraphEventHandlers = {}
    if (on('created')) handlers.created = (node) => send('created', [encodeNode(node)])
    if (on('updated'))
      handlers.updated = (id, changes) => send('updated', [encode(id), canonicalNodeFields(changes)])
    if (on('previewUpdated'))
      handlers.previewUpdated = (id, changes) =>
        send('previewUpdated', [encode(id), canonicalNodeFields(changes)])
    if (on('deleted'))
      handlers.deleted = (id, parentId) => send('deleted', [encode(id), encode(parentId)])
    if (on('reparented'))
      handlers.reparented = (id, oldParent, newParent) =>
        send('reparented', [encode(id), encode(oldParent), encode(newParent)])
    if (on('reordered'))
      handlers.reordered = (id, parentId, index, previousParent) =>
        send('reordered', [encode(id), encode(parentId), encode(index), encode(previousParent)])
    this.unbinds.set(name, this.graph.onNodeEvents(handlers))
  }

  subscribeChanges(name: string, hooks: readonly string[], throwsOn: string | undefined): void {
    this.claim(name)
    const on = (hook: ChangeHook) => hooks.includes(hook)
    const send = (hook: ChangeHook, args: string[]) =>
      this.deliver(name, hook, args, throwsOn === hook)
    const observer: NodeChangeObserver = {
      before: (node) => {
        if (on('before')) send('before', [encodeNode(node)])
      },
      created: (node) => {
        if (on('created')) send('created', [encode(node.id)])
      }
    }
    if (on('beforeVariables')) observer.beforeVariables = () => send('beforeVariables', [])
    if (on('pause')) observer.pause = () => send('pause', [])
    if (on('resume')) observer.resume = () => send('resume', [])
    this.unbinds.set(name, this.graph.observeNodeChanges(observer))
  }

  unsubscribe(name: string): void {
    const unbind = this.unbinds.get(name)
    if (!unbind) throw new InvalidOpError(`no listener "${name}"`)
    this.unbinds.delete(name)
    unbind()
  }

  /** The generator `applyImportedStateDuring` takes, by name. */
  private idGenerator(name: string | undefined): (() => string) | undefined {
    switch (name) {
      case undefined:
        return undefined
      case 'imported':
        return () => `i:${++this.importedCounter}`
      case 'taken':
        // Always an id the graph holds, so the graph runs out of tries.
        return () => this.graph.rootId
      default:
        throw new InvalidOpError(`unknown id generator "${name}"`)
    }
  }

  /** The predicate `closest` takes, by name. */
  private match(name: string): (node: SceneNode) => boolean {
    switch (name) {
      case 'page':
        return (node) => node.type === 'CANVAS'
      case 'frame':
        return (node) => node.type === 'FRAME'
      case 'container':
        return (node) => this.graph.isContainer(node.id)
      case 'root':
        return (node) => node.id === this.graph.rootId
      case 'always':
        return () => true
      case 'never':
        return () => false
      case 'throws':
        return () => {
          throw new Error('match threw')
        }
      default:
        throw new InvalidOpError(`unknown match "${name}"`)
    }
  }

  /** Runs nested `ops` inside a scope: a nested error ends the scope. */
  private nested(ops: unknown[]): () => void {
    return () => {
      for (const op of ops) this.runOne(op, true)
    }
  }

  runNested(ops: unknown[]): void {
    this.nested(ops)()
  }

  runOne(op: unknown, rethrow: boolean): void {
    try {
      this.results.push(`{"ok":${this.apply(op)}}`)
    } catch (error) {
      this.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
      if (rethrow) throw error
    }
  }

  private loadSnapshot(op: Op): void {
    const nodes = op.nodes
    if (!Array.isArray(nodes)) throw new InvalidOpError('"nodes" must be a list')
    const table = new Map<string, SceneNode>()
    const instances = new Map<string, Set<string>>()
    const connectors = new Set<string>()
    for (const item of nodes) {
      // A full node from a `.fig`/`.pen` import, checked whole (`checkNode`).
      const full = decode(item)
      if (!isSceneNode(full)) throw new FieldTypeError(fieldReason(checkNode(full)))
      // A node's own keys admit `undefined`, so a checked node can still lack a usable id or type.
      if (typeof full.id !== 'string' || typeof full.type !== 'string')
        throw new InvalidOpError('a snapshot node needs an id and a type')
      table.set(full.id, full)
      if (full.type === 'CONNECTOR') connectors.add(full.id)
      if (full.type === 'INSTANCE' && full.componentId) {
        const set = instances.get(full.componentId) ?? new Set<string>()
        set.add(full.id)
        instances.set(full.componentId, set)
      }
    }
    const rootId = text(op, 'rootId')
    if (!table.has(rootId)) throw new InvalidOpError('the snapshot has no root node')
    const g = this.graph
    g.nodes = table
    g.rootId = rootId
    g.instanceIndex = instances
    g.connectorIds = connectors
    g.clearAbsPosCache()
  }

  // eslint-disable-next-line complexity -- one case per operation
  private apply(raw: unknown): string {
    if (!isRecord(raw)) throw new InvalidOpError('an operation must be an object')
    const op: Op = raw
    const g = this.graph
    const name = op.op
    if (typeof name === 'string') {
      const result = this.extraOps(name, op, this)
      if (result !== undefined) return result
    }
    if (typeof name === 'string' && name in LATER_SLICES)
      throw new InvalidOpError(`${name} belongs to slice ${LATER_SLICES[name]}`)
    switch (name) {
      // Tree reads
      case 'getPages':
        return encode(g.getPages(optionalBool(op, 'includeInternal')).map((n) => n.id))
      case 'getAllNodes':
        return encode([...g.getAllNodes()].map((n) => n.id))
      case 'getNode': {
        const node = g.getNode(text(op, 'id'))
        return node ? encodeNode(node) : encode(undefined)
      }
      case 'countDescendants':
        return encode(g.countDescendants(text(op, 'id')))
      case 'getChildren':
        return encode(g.getChildren(text(op, 'id')).map((n) => n.id))
      case 'isContainer':
        return encode(g.isContainer(text(op, 'id')))
      case 'isDescendant':
        return encode(g.isDescendant(text(op, 'id'), text(op, 'ancestor')))
      case 'closest':
        return nodeId(g.closest(text(op, 'id'), this.match(text(op, 'match'))))
      case 'pageOf':
        return encode(g.pageOf(text(op, 'id')))
      case 'getAbsolutePosition':
        return encode(g.getAbsolutePosition(text(op, 'id')))
      case 'getAbsoluteBounds':
        return encode(g.getAbsoluteBounds(text(op, 'id')))
      case 'isEntityIdTaken':
        return encode(g.isEntityIdTaken(text(op, 'id')))
      case 'flattenTree':
        return encode(
          g
            .flattenTree(optionalText(op, 'parentId'), optionalNum(op, 'depth'))
            .map(({ node, depth }) => ({ id: node.id, depth }))
        )
      case 'clearAbsPosCache':
        g.clearAbsPosCache()
        return encode(undefined)
      // Scope getters
      case 'isPreservingSourceMetadata':
        return encode(g.isPreservingSourceMetadata)
      case 'isApplyingImportedState':
        return encode(g.isApplyingImportedState)
      case 'isApplyingComponentDerived':
        return encode(g.isApplyingComponentDerived)
      case 'isApplyingDerivedLayout':
        return encode(g.isApplyingDerivedLayout)
      case 'isApplyingLayout':
        return encode(g.isApplyingLayout)
      // Creation
      case 'addPage':
        return nodeId(g.addPage(text(op, 'name')))
      case 'createNode':
        return nodeId(g.createNode(nodeType(op), text(op, 'parent'), nodeFields(op, 'overrides')))
      case 'createNodeWithId':
        return nodeId(
          g.createNodeWithId(
            text(op, 'id'),
            nodeType(op),
            textOrNull(op, 'parent'),
            nodeFields(op, 'overrides')
          )
        )
      case 'cloneTree': {
        const id = text(op, 'id')
        const parent = text(op, 'parent')
        const overrides = nodeFields(op, 'overrides')
        refuseCloneIntoOwnSubtree(g, id, parent)
        return nodeId(g.cloneTree(id, parent, overrides))
      }
      case 'entityIdMinter': {
        const count = num(op, 'count')
        if (!Number.isInteger(count) || count < 0 || count > 100)
          throw new InvalidOpError('"count" must be an integer from 0 to 100')
        const mint = g.entityIdMinter()
        return encode(Array.from({ length: count }, () => mint()))
      }
      // Changes
      case 'updateNode':
        g.updateNode(text(op, 'id'), nodeFields(op, 'changes'))
        return encode(undefined)
      case 'updateNodePreview':
        g.updateNodePreview(text(op, 'id'), nodeFields(op, 'changes'))
        return encode(undefined)
      case 'updateNodePositionPreview':
        g.updateNodePositionPreview(text(op, 'id'), num(op, 'x'), num(op, 'y'))
        return encode(undefined)
      case 'restoreNodeProperties': {
        // `absent` names node fields: the first name that is not a `SceneNode` key fails the op with
        // the checker's error.
        const absent: Array<keyof SceneNode> = []
        for (const name of textList(op, 'absent')) {
          if (!isNodeKey(name)) throw new FieldTypeError(checkFields({ [name]: undefined }) ?? '')
          absent.push(name)
        }
        g.restoreNodeProperties(text(op, 'id'), nodeFields(op, 'changes'), absent)
        return encode(undefined)
      }
      case 'reparentNode':
        g.reparentNode(text(op, 'id'), text(op, 'parent'))
        return encode(undefined)
      case 'insertChildAt':
        g.insertChildAt(text(op, 'id'), text(op, 'parent'), num(op, 'index'))
        return encode(undefined)
      case 'deleteNode':
        g.deleteNode(text(op, 'id'))
        return encode(undefined)
      case 'loadSnapshot':
        this.loadSnapshot(op)
        return encode(undefined)
      // Source marks
      case 'takeSourceMarks':
        return encode(g.takeSourceMarks())
      case 'addSourceMarks':
        g.addSourceMarks(text(op, 'id'), textList(op, 'fields'))
        return encode(undefined)
      case 'removeSourceMarks':
        g.removeSourceMarks(text(op, 'id'), textList(op, 'fields'))
        return encode(undefined)
      // Observers
      case 'onNodeEvents':
        this.subscribeEvents(
          text(op, 'name'),
          op.events === undefined ? NODE_EVENTS : textList(op, 'events'),
          optionalText(op, 'throws')
        )
        return encode(undefined)
      case 'observeNodeChanges':
        this.subscribeChanges(
          text(op, 'name'),
          op.hooks === undefined ? CHANGE_HOOKS : textList(op, 'hooks'),
          optionalText(op, 'throws')
        )
        return encode(undefined)
      case 'unsubscribe':
        this.unsubscribe(text(op, 'name'))
        return encode(undefined)
      case 'willChangeNode':
        g.willChangeNode(g.getNode(text(op, 'id')))
        return encode(undefined)
      case 'willChangeVariables':
        g.willChangeVariables()
        return encode(undefined)
      // Scopes
      case 'withLayoutMutations':
        g.withLayoutMutations(this.nested(opList(op)))
        return encode(undefined)
      case 'applyDerivedLayoutDuring':
        g.applyDerivedLayoutDuring(this.nested(opList(op)))
        return encode(undefined)
      case 'applyComponentDerivedDuring':
        g.applyComponentDerivedDuring(this.nested(opList(op)))
        return encode(undefined)
      case 'preserveSourceMetadataDuring':
        return encode(g.preserveSourceMetadataDuring(this.nested(opList(op))))
      case 'applyImportedStateDuring':
        return encode(
          g.applyImportedStateDuring(
            this.nested(opList(op)),
            this.idGenerator(optionalText(op, 'generator'))
          )
        )
      case 'withBufferedEvents':
        return encode(g.withBufferedEvents(this.nested(opList(op))))
      case 'runOutsideEdits':
        return encode(g.runOutsideEdits(this.nested(opList(op))))
      case 'runPreviewUpdates': {
        const observer = optionalText(op, 'observer')
        if (observer !== undefined && observer !== 'record')
          throw new InvalidOpError(`unknown preview observer "${observer}"`)
        g.runPreviewUpdates(
          this.nested(opList(op)),
          observer === undefined
            ? undefined
            : (node, changes) =>
                this.deliver('preview', 'beforeUpdate', [encode(node.id), canonicalNodeFields(changes)], false)
        )
        return encode(undefined)
      }
      // A failure inside a scope, for the scopes' own error paths.
      case 'throw':
        throw new Error(text(op, 'message'))
      case 'waitOutsideEdit':
        throw new InvalidOpError('waitOutsideEdit is async and has no synchronous driver op')
      default:
        throw new InvalidOpError('unknown operation')
    }
  }

  output(): string {
    const g = this.graph
    const state = encode({
      positionPreviewVersion: g.positionPreviewVersion,
      instanceIndex: g.instanceIndex,
      connectorIds: g.connectorIds
    })
    const nodes = [...g.nodes.values()].map(encodeNode)
    return `{"results":[${this.results.join(',')}],"events":[${this.events.join(',')}],"rootId":${encode(g.rootId)},"state":${state},"nodes":[${nodes.join(',')}]}`
  }
}

const scriptSchema = v.pipe(v.string(), v.parseJson(), v.array(v.unknown()))

/**
 * Runs `script` with every S1 operation plus the ones `extraOps` handles: the entry a slice
 * driver (S2, S3, S5) calls instead of copying this file.
 */
export function runGraphScriptWith(script: string, extraOps: ExtraOps): string {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  const run = new Run(extraOps)
  for (const op of parsed.output) run.runOne(op, false)
  return run.output()
}

/** Runs `script`, a JSON array of operations, on a fresh graph; see the file comment. */
export function runGraphScript(script: string): string {
  return runGraphScriptWith(script, noExtraOps)
}
