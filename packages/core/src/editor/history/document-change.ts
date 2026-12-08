import { compact, isEqual, isPlainObject, uniq, xor } from 'es-toolkit'

import type {
  FigmaSourcePayload,
  SceneGraph,
  SceneNode,
  SourceMetadata,
  Variable,
  VariableCollection
} from '@pairdraw/scene-graph'
import { withLiveComments } from '@pairdraw/scene-graph/comments'
import {
  createSceneMutationImpact,
  recordSceneMutations
} from '@pairdraw/scene-graph/mutation-impact'

import type { EditorContext } from '#core/editor/types'
import { computeAllLayouts } from '#core/layout'

import { captureNode } from './capture'
import { diffFields, type FieldChanges } from './diff'

type Side = 'before' | 'after'

/**
 * The fields an edit changed on a layer that exists on both sides. Source metadata is compared
 * a level down and its `.fig` payload a level below that, so marking a field edited keeps that
 * change rather than the layer's whole `.fig` record.
 */
interface LayerUpdate {
  id: string
  fields: FieldChanges<SceneNode> | null
  source: FieldChanges<SourceMetadata> | null
  fig: FieldChanges<FigmaSourcePayload> | null
}

/** A parent's children in one state, listed parents first. */
interface ChildList {
  id: string
  childIds: string[]
}

/** A variable or collection on each side of an edit; `null` on the side it does not exist. */
interface RecordChange<T> {
  id: string
  before: T | null
  after: T | null
}

/**
 * What one edit did to the document: copies of only the layers, variables, and collections it
 * created, deleted, or changed, on any page, so an undo step costs what the edit touched rather
 * than a copy of the document. Comments on the document node are left out, as undo never takes
 * them back.
 */
export interface DocumentChange {
  /** The page the edit ran on, which a review of it shows. */
  pageId: string
  /** Pages whose layers the edit changed, laid out again when it is undone or redone. */
  pageIds: string[]
  /** Layers as the edit left them, parents first. */
  created: SceneNode[]
  /** Layers as they were before the edit removed them, parents first. */
  deleted: SceneNode[]
  /** Fields the edit changed on layers that exist in both states, children aside. */
  updated: LayerUpdate[]
  /** Child lists that differ between the states, each side's parents first. */
  children: Record<Side, ChildList[]>
  variables: RecordChange<Variable>[]
  collections: RecordChange<VariableCollection>[]
}

/** Layers by id: the live graph's, or those captured before the edit. */
type Lookup = Pick<ReadonlyMap<string, SceneNode>, 'get' | 'size'>

const NESTED_FIELDS: ReadonlySet<keyof SceneNode> = new Set(['childIds', 'parentId', 'source'])
const SOURCE_PAYLOAD: ReadonlySet<keyof SourceMetadata> = new Set(['fig'])

function diffLayer(id: string, previous: SceneNode, current: SceneNode): LayerUpdate | null {
  const update: LayerUpdate = {
    id,
    fields: diffFields(id, previous, current, NESTED_FIELDS),
    source: diffFields(id, previous.source, current.source, SOURCE_PAYLOAD),
    fig: diffFields(id, previous.source.fig, current.source.fig)
  }
  return update.fields || update.source || update.fig ? update : null
}

function withChanges<T extends object>(value: T, changes: FieldChanges<T> | null, side: Side): T {
  if (!changes) return value
  const result = { ...value, ...structuredClone(changes[side]) }
  for (const key of changes.absent[side]) Reflect.deleteProperty(result, key)
  return result
}

/**
 * `editedFields` marking plugin data edited as `live` does. The mark makes `.fig` export write
 * the document node's comments, so it follows them rather than undo.
 */
function markedLike(editedFields: string[], live: SceneNode): string[] {
  const marked = live.source.editedFields.includes('pluginData')
  if (editedFields.includes('pluginData') === marked) return editedFields
  return marked
    ? [...editedFields, 'pluginData']
    : editedFields.filter((field) => field !== 'pluginData')
}

/** The document node holding the comments of `live`, as undo never takes them back. */
function withCommentsOf(root: SceneNode, live: SceneNode): SceneNode {
  return {
    ...root,
    pluginData: withLiveComments(root.pluginData, live.pluginData),
    source: { ...root.source, editedFields: markedLike(root.source.editedFields, live) }
  }
}

function restoreLayer(graph: SceneGraph, update: LayerUpdate, side: Side): void {
  const node = graph.getNode(update.id)
  if (!node) return
  const changes: Partial<SceneNode> = update.fields ? structuredClone(update.fields[side]) : {}
  if (update.source || update.fig) {
    changes.source = {
      ...withChanges(node.source, update.source, side),
      fig: withChanges(node.source.fig, update.fig, side)
    }
  }
  if (node.id === graph.rootId) {
    if (changes.pluginData)
      changes.pluginData = withLiveComments(changes.pluginData, node.pluginData)
    if (changes.source) {
      changes.source.editedFields = markedLike(changes.source.editedFields, node)
    }
  }
  graph.restoreNodeProperties(update.id, changes, update.fields?.absent[side] ?? [])
}

/** Copies a page's layers not copied yet; a layer moved in from another page keeps its copy. */
function capturePage(graph: SceneGraph, pageId: string, captured: Map<string, SceneNode>): void {
  const stack = [pageId]
  for (let id = stack.pop(); id !== undefined; id = stack.pop()) {
    const node = graph.getNode(id)
    if (!node) continue
    if (!captured.has(id)) captured.set(id, captureNode(node))
    stack.push(...node.childIds)
  }
}

/**
 * A layer and its ancestors, nearest first. Like `SceneGraph.closest`, the walk visits at most as
 * many layers as there are, so a parent cycle in bad data cannot hang it.
 */
function* lineage(nodes: Lookup, id: string): Generator<SceneNode> {
  let node = nodes.get(id)
  for (let steps = 0; node && steps < nodes.size; steps++) {
    yield node
    node = node.parentId ? nodes.get(node.parentId) : undefined
  }
}

function pageOf(nodes: Lookup, id: string): string | null {
  for (const node of lineage(nodes, id)) if (node.type === 'CANVAS') return node.id
  return null
}

function depthIn(nodes: Lookup, id: string): number {
  let depth = 0
  for (const node of lineage(nodes, id)) if (node.parentId) depth++
  return depth
}

/** Adds one touched layer to the change, given its state on each side, if it has one. */
function recordLayer(
  change: DocumentChange,
  id: string,
  previous: SceneNode | undefined,
  current: SceneNode | undefined
): void {
  if (previous && !isEqual(previous.childIds, current?.childIds ?? [])) {
    change.children.before.push({ id, childIds: previous.childIds })
  }
  if (current && !isEqual(current.childIds, previous?.childIds ?? [])) {
    change.children.after.push({ id, childIds: [...current.childIds] })
  }
  if (!previous) {
    // `captureNode` copies the mutable containers without deep-cloning every value tree; restoring
    // copies the layer again, so recording thousands of created layers avoids N structuredClones.
    if (current) change.created.push(captureNode(current))
  } else if (!current) {
    // `previous` is this edit's own copy, made before the layer changed (`captureNode`), and the
    // layer it copies is gone; restoring it copies it again, so the record stays as it is.
    // Copying it here too cost a deep clone per layer, which made deleting thousands slow.
    change.deleted.push(previous)
  } else {
    const update = diffLayer(id, previous, current)
    if (update) change.updated.push(update)
  }
}

function diffRecords<T>(previous: Map<string, T>, current: Map<string, T>): RecordChange<T>[] {
  const ids = new Set([...previous.keys(), ...current.keys()])
  return [...ids].flatMap((id) => {
    const before = previous.get(id) ?? null
    const after = current.get(id) ?? null
    return isEqual(before, after) ? [] : [{ id, before, after: structuredClone(after) }]
  })
}

/** Restores records in place where they exist, as views may hold them, as atomic tools do. */
/** Make `target` hold `value` under `id`, or nothing; an existing record is kept and rewritten. */
export function writeRecord<T extends object>(
  target: Map<string, T>,
  id: string,
  value: T | null
): void {
  const existing = target.get(id)
  if (!value) {
    target.delete(id)
  } else if (existing) {
    for (const key of Object.keys(existing)) {
      if (!Object.hasOwn(value, key)) Reflect.deleteProperty(existing, key)
    }
    Object.assign(existing, structuredClone(value))
  } else {
    target.set(id, structuredClone(value))
  }
}

function restoreRecords<T extends object>(
  target: Map<string, T>,
  changes: RecordChange<T>[],
  side: Side
): void {
  for (const change of changes) writeRecord(target, change.id, change[side])
}

/**
 * A layer or record as it was before an edit, with what someone else changed on it while the edit
 * waited, field by field: a field the edit had left alone takes the other writer's value, and one
 * the edit had changed keeps the edit's, so its undo restores what it changed. Fields that map
 * keys to values, such as variable bindings or a variable's values by mode, are adopted one level
 * in, so independent entries of one field both survive.
 */
function adoptChanges<T extends object>(baseline: T, atPause: T, live: T, depth = 1): T {
  const adopted = { ...baseline }
  for (const key of new Set([...Object.keys(atPause), ...Object.keys(live)])) {
    const paused: unknown = Reflect.get(atPause, key)
    const now: unknown = Reflect.get(live, key)
    const base: unknown = Reflect.get(baseline, key)
    const pausedHas = Object.hasOwn(atPause, key)
    const liveHas = Object.hasOwn(live, key)
    if (pausedHas === liveHas && isEqual(paused, now)) continue
    if (Object.hasOwn(baseline, key) === pausedHas && isEqual(base, paused)) {
      if (liveHas) Reflect.set(adopted, key, structuredClone(now))
      else Reflect.deleteProperty(adopted, key)
    } else if (depth > 0 && isPlainObject(base) && isPlainObject(paused) && isPlainObject(now)) {
      Reflect.set(adopted, key, adoptChanges(base, paused, now, depth - 1))
    }
  }
  return adopted
}

/** As `adoptChanges` for a map of records, dropping a record someone else removed meanwhile. */
function adoptRecords<T extends object>(
  baseline: Map<string, T>,
  atPause: Map<string, T>,
  live: ReadonlyMap<string, T>
): void {
  for (const [id, paused] of atPause) {
    const before = baseline.get(id)
    if (!before) continue
    const now = live.get(id)
    if (!now) baseline.delete(id)
    else if (isEqual(paused, now)) continue
    else if (isEqual(before, paused)) baseline.set(id, structuredClone(now))
    else baseline.set(id, adoptChanges(before, paused, now))
  }
}

/** What an edit changed in the document, once it is done; see `recordDocumentChange`. */
export interface DocumentChangeRecorder {
  /** Stops recording and returns what the edit changed. */
  finish: () => DocumentChange
  /** Treats what changes until `resume` as someone else's, as when the edit waits. */
  pause: () => void
  /** The wait ended: what changed meanwhile stays out of the edit's step. */
  resume: () => void
}

/**
 * Starts recording an edit made from `pageId`. Call `finish` once the edit is done, also when it
 * failed, to stop recording and get what the edit changed.
 *
 * The page is copied up front, so values written into its layers in place are kept too. Another
 * page, or the document node, is copied the first time the edit is about to change it.
 *
 * While the edit waits (`pause`/`resume`, or `SceneGraph.waitOutsideEdit`), what changes is
 * someone else's: a layer first touched meanwhile is not recorded, and one the edit had already
 * copied is taken in from its new state field by field on resume, so an undo of the edit leaves
 * the other writer's change alone.
 */
export function recordDocumentChange(graph: SceneGraph, pageId: string): DocumentChangeRecorder {
  const captured = new Map<string, SceneNode>()
  const capturedPages = new Set([pageId])
  const created = new Set<string>()
  capturePage(graph, pageId, captured)
  const variables = structuredClone(graph.variables)
  const collections = structuredClone(graph.variableCollections)
  const impact = createSceneMutationImpact()
  const unbindEvents = recordSceneMutations(graph, impact)
  let pausedDepth = 0
  let layersAtPause = new Map<string, SceneNode>()
  let variablesAtPause: Map<string, Variable> | null = null
  let collectionsAtPause: Map<string, VariableCollection> | null = null

  function pause(): void {
    pausedDepth += 1
    if (pausedDepth > 1) return
    layersAtPause = new Map()
    variablesAtPause = null
    collectionsAtPause = null
  }

  function resume(): void {
    if (pausedDepth === 0) return
    pausedDepth -= 1
    if (pausedDepth > 0) return
    for (const [id, atPause] of layersAtPause) {
      const before = captured.get(id)
      if (!before) continue
      const live = graph.getNode(id)
      // A layer someone else removed meanwhile is not the edit's to put back.
      if (!live) captured.delete(id)
      else captured.set(id, adoptChanges(before, atPause, live))
    }
    if (variablesAtPause) adoptRecords(variables, variablesAtPause, graph.variables)
    if (collectionsAtPause) adoptRecords(collections, collectionsAtPause, graph.variableCollections)
    layersAtPause = new Map()
    variablesAtPause = null
    collectionsAtPause = null
  }

  const unobserve = graph.observeNodeChanges({
    created: (node) => {
      if (pausedDepth === 0) created.add(node.id)
    },
    before: (node) => {
      // While the edit waits, layers belong to whoever else changes them.
      if (pausedDepth > 0) {
        const before = captured.get(node.id)
        if (before && !layersAtPause.has(node.id)) layersAtPause.set(node.id, captureNode(node))
        return
      }
      if (captured.has(node.id) || created.has(node.id)) return
      const page = pageOf(graph.nodes, node.id)
      if (page && !capturedPages.has(page)) {
        capturedPages.add(page)
        capturePage(graph, page, captured)
      }
      if (!captured.has(node.id)) captured.set(node.id, captureNode(node))
    },
    beforeVariables: () => {
      if (pausedDepth > 0 && !variablesAtPause) {
        variablesAtPause = structuredClone(graph.variables)
        collectionsAtPause = structuredClone(graph.variableCollections)
      }
    },
    pause,
    resume
  })

  const finish = (): DocumentChange => {
    resume()
    pausedDepth = 0
    unobserve()
    unbindEvents()
    const change: DocumentChange = {
      pageId,
      pageIds: [],
      created: [],
      deleted: [],
      updated: [],
      children: { before: [], after: [] },
      variables: diffRecords(variables, graph.variables),
      collections: diffRecords(collections, graph.variableCollections)
    }
    const pageIds = new Set<string>()
    const touched = new Set([
      ...impact.changedNodeIds,
      ...impact.previousParentIds,
      ...impact.currentParentIds
    ])
    for (const id of touched) {
      const previous = captured.get(id)
      // A layer changed without telling observers has no state to go back to.
      if (!previous && !created.has(id)) continue
      const current = graph.getNode(id)
      // Comments are never part of an undo step.
      const kept =
        previous && current && id === graph.rootId ? withCommentsOf(previous, current) : previous
      recordLayer(change, id, kept, current)
      for (const page of [pageOf(captured, id), pageOf(graph.nodes, id)])
        if (page) pageIds.add(page)
    }
    change.pageIds = [...pageIds]
    const byDepth = (nodes: Lookup) => {
      const depths = new Map<string, number>()
      const of = (id: string) => {
        let depth = depths.get(id)
        if (depth === undefined) {
          depth = depthIn(nodes, id)
          depths.set(id, depth)
        }
        return depth
      }
      return (a: { id: string }, b: { id: string }) => of(a.id) - of(b.id)
    }
    change.created.sort(byDepth(graph.nodes))
    change.children.after.sort(byDepth(graph.nodes))
    change.deleted.sort(byDepth(captured))
    change.children.before.sort(byDepth(captured))
    return change
  }

  return { finish, pause, resume }
}

/** The change of one edit; `recordDocumentChange` when the edit can also wait. */
export function captureDocumentChange(graph: SceneGraph, pageId: string): () => DocumentChange {
  return recordDocumentChange(graph, pageId).finish
}

/** Where a layer sits: its page and the page's child holding it, null for a page or the root. */
interface Placement {
  pageId: string | null
  layerId: string | null
}

/** `undefined` when the layer's parents cannot be followed to a page or the root. */
function placement(nodes: Lookup, id: string): Placement | undefined {
  let child: SceneNode | null = null
  for (const node of lineage(nodes, id)) {
    if (node.type === 'CANVAS') return { pageId: node.id, layerId: child?.id ?? null }
    if (!node.parentId) return { pageId: null, layerId: null }
    child = node
  }
  return undefined
}

/**
 * Layers as they were before the edit, read from the live graph: removed ones from their copies,
 * and moved ones under the parent whose old child list held them.
 */
function layersBefore(graph: SceneGraph, change: DocumentChange): Lookup {
  const created = new Set(change.created.map((node) => node.id))
  const deleted = new Map(change.deleted.map((node) => [node.id, node]))
  const parents = new Map<string, string>()
  for (const { id, childIds } of change.children.before) {
    for (const childId of childIds) parents.set(childId, id)
  }
  return {
    size: graph.nodes.size + deleted.size,
    get(id) {
      if (created.has(id)) return undefined
      const node = deleted.get(id) ?? graph.getNode(id)
      const parentId = parents.get(id)
      return node && parentId !== undefined && parentId !== node.parentId
        ? { ...node, parentId }
        : node
    }
  }
}

/** Layers the edit created, removed, changed, or moved, and the parents whose children changed. */
function touchedLayerIds(change: DocumentChange): string[] {
  const lists = (side: Side) =>
    new Map(change.children[side].map(({ id, childIds }) => [id, childIds]))
  const before = lists('before')
  const after = lists('after')
  // A reorder changes only its parent; a move also touches the layers that came or went.
  const moved = uniq([...before.keys(), ...after.keys()]).flatMap((id) => [
    id,
    ...xor(before.get(id) ?? [], after.get(id) ?? [])
  ])
  return uniq([
    ...change.created.map((node) => node.id),
    ...change.deleted.map((node) => node.id),
    ...change.updated.map((update) => update.id),
    ...moved
  ])
}

/** The ends of the connectors in the graph or removed by the edit, on either side of it. */
function connectorEnds(graph: SceneGraph, change: DocumentChange): Map<string, string[]> {
  const ends = new Map<string, string[]>()
  const add = (id: string, nodes: Partial<SceneNode>[]) => {
    const nodeIds = nodes.flatMap((node) => [
      node.connectorStart?.nodeId,
      node.connectorEnd?.nodeId
    ])
    ends.set(id, uniq([...(ends.get(id) ?? []), ...compact(nodeIds)]))
  }
  for (const id of graph.connectorIds) add(id, compact([graph.getNode(id)]))
  for (const node of change.deleted) if (node.type === 'CONNECTOR') add(node.id, [node])
  for (const update of change.updated) {
    if (update.fields && ends.has(update.id)) add(update.id, [update.fields.before])
  }
  return ends
}

/**
 * The page children holding what an edit touched, on either side of it, for diffing and drawing
 * just those instead of whole pages (`graphsFromDocumentChange`). A layer whose connector draws
 * to a layer elsewhere brings that layer too, as JSX writes the end by it. `null` when part of
 * the page cannot be told apart this way: the edit changed variables, which any layer may show,
 * moved a layer to another page, or left a layer whose parents cannot be followed.
 */
export function touchedTopLevelIds(graph: SceneGraph, change: DocumentChange): string[] | null {
  if (change.variables.length > 0 || change.collections.length > 0) return null
  const before = layersBefore(graph, change)
  const sides = [before, graph.nodes]
  const holders = (id: string): (string | null)[] | null => {
    const placements = sides.map((nodes) => (nodes.get(id) ? placement(nodes, id) : null))
    if (placements.includes(undefined)) return null
    const [was, is] = placements
    if (was?.pageId && is?.pageId && was.pageId !== is.pageId) return null
    return placements.map((place) => place?.layerId ?? null)
  }
  const layers = new Set<string>()
  for (const id of touchedLayerIds(change)) {
    const held = holders(id)
    if (!held) return null
    for (const layerId of compact(held)) layers.add(layerId)
  }
  const ends = connectorEnds(graph, change)
  for (let grew = true; grew;) {
    grew = false
    for (const [connectorId, endIds] of ends) {
      if (!holders(connectorId)?.some((layerId) => layerId && layers.has(layerId))) continue
      for (const layerId of compact(endIds.flatMap((id) => holders(id) ?? []))) {
        grew ||= !layers.has(layerId)
        layers.add(layerId)
      }
    }
  }
  return [...layers]
}

export function isEmptyDocumentChange(change: DocumentChange): boolean {
  return (
    change.created.length === 0 &&
    change.deleted.length === 0 &&
    change.updated.length === 0 &&
    change.children.before.length === 0 &&
    change.children.after.length === 0 &&
    change.variables.length === 0 &&
    change.collections.length === 0
  )
}

/**
 * Puts what an edit touched back as it was on one side of it. The graph must be as the other
 * side left it; what the edit did not touch is left alone, and so are comments. A graph that
 * holds only part of the document, such as one page, gets the part of the change it has room
 * for.
 */
export function applyDocumentChange(graph: SceneGraph, change: DocumentChange, side: Side): void {
  const restored = side === 'before' ? change.deleted : change.created
  const removed = side === 'before' ? change.created : change.deleted
  if (change.collections.length > 0 || change.variables.length > 0) graph.willChangeVariables()
  restoreRecords(graph.variableCollections, change.collections, side)
  restoreRecords(graph.variables, change.variables, side)
  graph.preserveSourceMetadataDuring(() => {
    for (const node of restored) {
      const { parentId, childIds: _childIds, ...fields } = structuredClone(node)
      if (!parentId || !graph.getNode(parentId)) continue
      graph.createNode(node.type, parentId, { ...fields, childIds: [] })
    }
    // Parents come first, so a layer never moves under one of its own descendants.
    for (const { id, childIds } of change.children[side]) {
      for (const [index, childId] of childIds.entries()) {
        if (graph.getNode(id)?.childIds[index] !== childId) graph.insertChildAt(childId, id, index)
      }
    }
    // Layers that survive have moved out of the removed ones by now.
    for (const node of removed) graph.deleteNode(node.id)
    for (const update of change.updated) restoreLayer(graph, update, side)
  })
  graph.clearAbsPosCache()
}

/** Drops the selected and hovered layers that no longer exist, and keeps the rest. */
function keepLiveSelection(ctx: EditorContext): void {
  const live = [...ctx.state.selectedIds].filter((id) => ctx.graph.getNode(id))
  if (live.length !== ctx.state.selectedIds.size) ctx.setSelectedIds(new Set(live))
  const hovered = ctx.state.hoveredNodeId
  if (hovered !== null && !ctx.graph.getNode(hovered)) ctx.state.hoveredNodeId = null
}

/**
 * Undoes or redoes an edit in the editor, whichever page is on screen. Undo and redo clear the
 * selection on that page; `keepSelection`, for an edit put back that the person did not ask to
 * undo, keeps the selected layers that still exist.
 */
export function restoreDocumentChange(
  ctx: EditorContext,
  change: DocumentChange,
  side: Side,
  options: { keepSelection?: boolean } = {}
): void {
  applyDocumentChange(ctx.graph, change, side)
  const pageIds = new Set(change.pageIds)
  // Bound values follow their variables, so the page on screen is laid out again.
  if (change.variables.length > 0) pageIds.add(ctx.state.currentPageId)
  for (const pageId of pageIds) {
    if (ctx.graph.getNode(pageId)) computeAllLayouts(ctx.graph, pageId)
  }
  if (options.keepSelection) {
    keepLiveSelection(ctx)
  } else if (pageIds.has(ctx.state.currentPageId)) {
    ctx.setSelectedIds(new Set())
    ctx.state.hoveredNodeId = null
  }
  ctx.requestRender()
}
