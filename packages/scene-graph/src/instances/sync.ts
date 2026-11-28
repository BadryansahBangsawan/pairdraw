import { uniq } from 'es-toolkit/array'
// Child cloning and property synchronization shared by instance creation, swap, and sync.
import { pick } from 'es-toolkit/object'
import { isEqual } from 'es-toolkit/predicate'

import { cloneNodeProps, copyEffects, copyFills, copyStrokes, copyStyleRuns } from '../copy'
import type { NodeCloneMode } from '../copy'
import type { SceneGraph } from '../graph'
import { scaleNodeChanges } from '../scaling/node'
import { ownsSlotContent, slotPropertyId } from '../slots/frames'
import {
  STROKE_LINE_FIELDS,
  STROKE_LINE_KEYS,
  strokeLine,
  type StrokeLines,
  withStrokeLines
} from '../strokes'
import type { SceneNode } from '../types'
import { resolvedEffectColorBindings, resolvedNumericBindings } from '../variables/bindings'
import {
  effectBindingTarget,
  effectColorBindingTarget,
  isNumericVariableBindingField,
  layoutGridBindingTarget,
  paintBindingTarget
} from '../variables/fields'
import {
  applyBoundPaintColorsIn,
  copyAppliedBoundPaints,
  keepCopyBoundPaints
} from '../variables/paints'
import { createVariableResolver, type VariableResolver } from '../variables/resolver'
import { scaleVariableBindingUnits } from '../variables/units'
import { applyEnclosingAssignments, assignedFieldValues, propertyDrivenFields } from './assignments'
import { keepOwnContentSize, remeasureChangedText, type SyncedPlacement } from './content-size'
import {
  createInstanceSyncContext,
  hasUnplacedCopiesBelow,
  restoreRemovedCopy,
  unplacedCopy,
  type InstanceSyncContext
} from './copies'
import { INSTANCE_SYNC_FIELD_OWNERS, INSTANCE_SYNC_FIELDS } from './fields'
import { ownsSelfFillField, sourceWithEffectiveFill } from './main-component'
import { syncedVariableModes } from './modes'
import {
  bindingOverrideField,
  copiedComponentLayerId,
  hasInstanceOverride as hasNodeInstanceOverride,
  overriddenBindingField,
  setInstanceOverride,
  type InstanceOverrideState
} from './overrides'
import { PLACEMENT_FIELDS, placedByConstraints } from './placement'
import { replacedLayerIn, replacedLayerMatch } from './replacements'
import { followVectorGeometry } from './vector-geometry'

function setSceneProp<K extends keyof SceneNode>(
  target: Partial<SceneNode>,
  key: K,
  value: SceneNode[K]
): void {
  target[key] = value
}

export function copyProp(
  target: Partial<SceneNode> | SceneNode,
  source: SceneNode,
  key: keyof SceneNode
): void {
  if (key === 'fills') {
    setSceneProp(target, key, copyFills(source.fills))
  } else if (key === 'strokes') {
    setSceneProp(target, key, copyStrokes(source.strokes))
  } else if (key === 'effects') {
    setSceneProp(target, key, copyEffects(source.effects))
  } else if (key === 'styleRuns') {
    setSceneProp(target, key, copyStyleRuns(source.styleRuns))
  } else if (key === 'boundVariables') {
    // Shallow copy the binding map — values are variable IDs (strings), not objects
    setSceneProp(target, key, { ...source.boundVariables })
    setSceneProp(target, 'variableBindingScales', { ...source.variableBindingScales })
  } else if (key === 'variableModes') {
    setSceneProp(target, key, { ...source.variableModes })
  } else if (key === 'gridPosition') {
    // Shallow copy the grid position object — all fields are primitives
    setSceneProp(target, key, source.gridPosition ? { ...source.gridPosition } : null)
  } else if (key === 'targetAspectRatio') {
    setSceneProp(target, key, source.targetAspectRatio ? { ...source.targetAspectRatio } : null)
  } else {
    const value = source[key]
    setSceneProp(target, key, Array.isArray(value) ? structuredClone(value) : value)
  }
}

export function bindingProtection(scopes: ReadonlySet<string>[]): (field: string) => boolean {
  const fields = new Set<string>()
  for (const scope of scopes) {
    const perField = [...scope].some((field) => overriddenBindingField(field) !== null)
    for (const field of scope) {
      if (field !== 'boundVariables' || !perField) fields.add(field)
    }
  }
  return (field) => {
    if (fields.has(field)) return true
    // Paints an instance set itself own their bindings too, bound or not.
    const binding = overriddenBindingField(field)
    if (binding === null) return false
    const paint = paintBindingTarget(binding)
    return paint !== null && fields.has(paint.list)
  }
}

export function syncBindingFields(
  target: SceneNode,
  source: SceneNode,
  updates: Partial<SceneNode>,
  protectedField: (field: string) => boolean
): void {
  if (protectedField('boundVariables')) return
  const bindings = { ...source.boundVariables }
  const scales = { ...source.variableBindingScales }
  for (const field of new Set([
    ...Object.keys(source.boundVariables),
    ...Object.keys(target.boundVariables),
    ...Object.keys(target.variableBindingScales)
  ])) {
    if (!protectedField(bindingOverrideField(field))) continue
    if (!Object.hasOwn(target.boundVariables, field)) Reflect.deleteProperty(bindings, field)
    else bindings[field] = target.boundVariables[field]
    if (target.variableBindingScales[field] === undefined) Reflect.deleteProperty(scales, field)
    else scales[field] = target.variableBindingScales[field]
  }
  updates.boundVariables = bindings
  updates.variableBindingScales = scales
}

/**
 * Takes the component layer's variable modes, but those the copy overrides, collection by
 * collection. A nested instance's own claims count too, as its enclosing component syncs it.
 */
export function syncVariableModeFields(
  target: SceneNode,
  source: SceneNode,
  updates: Partial<SceneNode>,
  protectedField: (field: string) => boolean
): void {
  const ownClaim = (field: string) =>
    target.type === 'INSTANCE' && target.instanceOverrides.self.has(field)
  const modes = syncedVariableModes(
    target,
    source,
    (field) => protectedField(field) || ownClaim(field)
  )
  if (modes) updates.variableModes = modes
}

export function isProtectedSyncField(
  node: SceneNode,
  key: string,
  protectedField: (field: string) => boolean
): boolean {
  return (
    protectedField(key) ||
    (key in node.boundVariables &&
      (protectedField('boundVariables') || protectedField(bindingOverrideField(key))))
  )
}

export function sourceInTargetCoordinates(source: SceneNode, targetScale: number): SceneNode {
  const factor = targetScale / source.componentScale
  if (!Number.isFinite(factor) || factor <= 0) throw new Error('Invalid component coordinate scale')
  if (factor === 1) return source
  const scaled = scaleNodeChanges(source, factor, true)
  return {
    ...source,
    ...scaled,
    ...scaleVariableBindingUnits(source, factor, scaled.styleRuns)
  }
}

interface SyncedFieldsInput {
  compParent: SceneNode
  instParent: SceneNode
  /** The component's coordinates in the copy's. */
  factor: number
  /** Fields the copy keeps: overridden, bound, or driven by a property. */
  skip: (key: string) => boolean
}

/** The fields a copy takes from its component's layer, placed in the copy's parent. */
function copySyncedFields(
  updates: Partial<SceneNode>,
  copy: SceneNode,
  source: SceneNode,
  { compParent, instParent, factor, skip }: SyncedFieldsInput
): SyncedPlacement {
  // In an auto layout flow the layout places the copy, as it placed the component's layer.
  const placedByLayout = instParent.layoutMode !== 'NONE' && source.layoutPositioning !== 'ABSOLUTE'
  const placed = placedByLayout
    ? source
    : placedByConstraints(source, compParent, instParent, factor)
  for (const key of INSTANCE_SYNC_FIELDS) {
    // Bindings and modes merge entry by entry, apart from this loop.
    if (key === 'boundVariables' || key === 'variableModes') continue
    if (placedByLayout && (key === 'x' || key === 'y')) continue
    if (skip(key)) continue
    const owner = INSTANCE_SYNC_FIELD_OWNERS[key]
    if (owner && skip(owner)) continue
    const from = PLACEMENT_FIELDS.has(key) ? placed : source
    // Most fields already match: comparing first spares cloning them for nothing.
    if (isEqual(copy[key], from[key])) continue
    copyProp(updates, from, key)
  }
  // New paints bring their style link, unless the copy keeps a style of its own.
  if (updates.fills)
    updates.fillStyleId = skip('fillStyleId') ? copy.fillStyleId : source.fillStyleId
  followVectorGeometry(updates, copy, source)
  remeasureChangedText(updates, copy)
  return { placed, x: !placedByLayout && !skip('x'), y: !placedByLayout && !skip('y') }
}

export function updateSyncedProps(
  graph: SceneGraph,
  target: SceneNode,
  updates: Partial<SceneNode>,
  /** A field the copy keeps as its own, which the sync leaves as it is. */
  kept: (field: string) => boolean = () => false
): void {
  const resolver = createVariableResolver(graph)
  resolveBoundNumbersInPlace(graph, target, updates, kept, resolver)
  if (updates.fills || updates.strokes || updates.boundVariables) {
    applySyncedModes(graph, target, updates)
    keepCopyBoundPaints(graph, target, updates, resolver)
  }
  // After the copy's own bound paints, which can bring its strokes into the write.
  applySyncedStrokeLines(graph, target, updates, kept, resolver)
  const changed = Object.fromEntries(
    Object.entries(updates).filter(
      ([key, value]) => !isEqual(target[key as keyof SceneNode], value)
    )
  ) as Partial<SceneNode>
  if (changed.fills && updates.fillStyleId !== undefined) changed.fillStyleId = updates.fillStyleId
  if (Object.keys(changed).length) graph.updateNode(target.id, changed)
}

/**
 * A bound number the sync writes takes the value it resolves to where the copy sits, not the
 * one its component holds: an instance that sets another mode, or sits in one that does, shows
 * that mode's value, as Figma draws it. A field the sync leaves alone, such as one an instance
 * overrides, keeps its own value.
 */
function resolveBoundNumbersInPlace(
  graph: SceneGraph,
  target: SceneNode,
  updates: Partial<SceneNode>,
  kept: (field: string) => boolean,
  resolver: VariableResolver
): void {
  const bound = updates.boundVariables ?? target.boundVariables
  // The fields the sync writes, and the ones it binds anew, which keep an equal value only in
  // the component's mode.
  const rebound = updates.boundVariables
    ? Object.keys(bound).filter((field) => bound[field] !== target.boundVariables[field])
    : []
  // A list binding (`effects/0/radius`) resolves into the whole list, so the list is what a sync
  // copies when it writes that list and the resolved value would change.
  const lists = Object.keys(bound).flatMap((field) => {
    let list: 'effects' | 'layoutGrids' | null = null
    if (effectBindingTarget(field) || effectColorBindingTarget(field)) list = 'effects'
    else if (layoutGridBindingTarget(field)) list = 'layoutGrids'
    return list && list in updates ? [list] : []
  })
  const hasBinding = (field: string) =>
    field === 'effects' || field === 'layoutGrids'
      ? Object.keys(bound).some((key) => key.startsWith(`${field}/`))
      : Boolean(bound[field])
  const synced = uniq([...Object.keys(updates), ...rebound, ...lists]).filter(
    (field) =>
      (isNumericVariableBindingField(field) || field === 'effects' || field === 'layoutGrids') &&
      hasBinding(field) &&
      !kept(field)
  )
  if (synced.length === 0) return
  applySyncedModes(graph, target, updates)
  const merged = { ...target, ...updates }
  const resolved = resolvedNumericBindings(graph, merged, 'active', resolver)
  Object.assign(updates, pick(resolved, synced as (keyof SceneNode)[]))
  if (synced.includes('effects')) {
    const colors = resolvedEffectColorBindings(
      graph,
      {
        ...merged,
        ...(updates.effects ? { effects: updates.effects } : {})
      },
      resolver
    )
    if (colors) updates.effects = colors
  }
}

/** The modes the copy takes in this sync decide what its bindings resolve to. */
function applySyncedModes(graph: SceneGraph, target: SceneNode, updates: Partial<SceneNode>): void {
  if (updates.variableModes && !isEqual(updates.variableModes, target.variableModes))
    graph.updateNode(target.id, { variableModes: updates.variableModes })
}

/**
 * Strokes a sync or swap gives a copy draw with the copy's own line fields: the weight,
 * alignment, cap, join, or dash it overrides, and a bound weight resolved in its modes. Figma
 * keeps a stroke weight override when the component's color changes (live).
 */
export function applySyncedStrokeLines(
  graph: SceneGraph,
  target: SceneNode,
  updates: Partial<SceneNode>,
  kept: (field: string) => boolean,
  resolver: VariableResolver = createVariableResolver(graph)
): void {
  const strokes = updates.strokes
  const first = strokes?.at(0)
  if (!strokes || !first) return
  const boundWeight = kept('strokeWeight')
    ? undefined
    : (updates.boundVariables ?? target.boundVariables).strokeWeight
  const weightScale =
    (updates.variableBindingScales ?? target.variableBindingScales).strokeWeight ?? 1
  const resolvedWeight = boundWeight
    ? resolver.forNode(target.id, 'active').number(boundWeight)
    : undefined
  const lines: StrokeLines = {}
  let set = false
  for (const key of STROKE_LINE_KEYS) {
    const field = STROKE_LINE_FIELDS[key]
    const own = kept(field)
    // A bound weight takes the value it resolves to where the copy sits, not its component's.
    const synced = own ? target[field] : updates[field]
    const value =
      field === 'strokeWeight' && resolvedWeight !== undefined
        ? resolvedWeight * weightScale
        : synced
    if (value === undefined) continue
    // A field the copy overrides holds for every stroke; the component's own values keep its
    // strokes' differences unless a binding resolved the first one apart.
    const differs = own
      ? strokes.some((stroke) => !isEqual(value, strokeLine(stroke, key)))
      : !isEqual(value, strokeLine(first, key))
    if (!differs) continue
    Reflect.set(lines, key, value)
    set = true
  }
  if (set) updates.strokes = withStrokeLines(strokes, lines)
}

function cloneChildInCoordinates(
  graph: SceneGraph,
  src: SceneNode,
  sourceParent: SceneNode,
  targetParent: SceneNode,
  mode: NodeCloneMode = 'deep'
): SceneNode {
  const componentScale =
    (src.componentScale * targetParent.componentScale) / sourceParent.componentScale
  const clone = graph.createNode(src.type, targetParent.id, {
    ...cloneNodeProps(sourceInTargetCoordinates(src, componentScale), src.id, mode),
    componentScale
  })
  copyAppliedBoundPaints(src, clone)
  return clone
}

export function cloneChildrenWithMapping(
  graph: SceneGraph,
  sourceParentId: string,
  destParentId: string,
  mode: NodeCloneMode = 'deep'
): void {
  // A cyclic component, such as an instance of an ancestor, would clone itself without end.
  if (sourceParentId === destParentId || graph.isDescendant(destParentId, sourceParentId)) return

  const sourceParent = graph.nodes.get(sourceParentId)
  const targetParent = graph.nodes.get(destParentId)
  if (!sourceParent || !targetParent) return

  for (const childId of sourceParent.childIds) {
    const src = graph.nodes.get(childId)
    if (!src) continue

    const clone = cloneChildInCoordinates(graph, src, sourceParent, targetParent, mode)

    if (src.childIds.length > 0) {
      cloneChildrenWithMapping(graph, childId, clone.id, mode)
    }
  }
}

export function enclosingInstanceOverrideFields(graph: SceneGraph, node: SceneNode): Set<string>[] {
  const fields: Set<string>[] = []
  let parent = node.parentId ? graph.nodes.get(node.parentId) : undefined
  while (parent) {
    if (parent.type === 'INSTANCE') {
      fields.push(new Set(parent.instanceOverrides.descendants.get(node.id)?.keys()))
    }
    parent = parent.parentId ? graph.nodes.get(parent.parentId) : undefined
  }
  return fields
}

function childBindingProtection(
  graph: SceneGraph,
  child: SceneNode,
  overrides: InstanceOverrideState
) {
  const fields = enclosingInstanceOverrideFields(graph, child)
  fields.push(new Set(overrides.descendants.get(child.id)?.keys()))
  const protectedField = bindingProtection(fields)
  return (field: string) => protectedField(field) || ownsSelfFillField(child, field)
}

/** Links a copy to the component layer it matched, reporting each changed node and its owner. */
function linkMatchedChild(
  graph: SceneGraph,
  context: InstanceSyncContext,
  instParentId: string,
  instChild: SceneNode,
  compChildId: string
): void {
  const { overrides } = context
  const recorded = hasNodeInstanceOverride(
    overrides,
    instParentId,
    instChild.id,
    'sourceComponentId'
  )
  if (instChild.type === 'INSTANCE' || recorded) {
    const owner = graph.nodes.get(context.instanceId)
    graph.willChangeNode(owner)
    setInstanceOverride(overrides, instParentId, instChild.id, 'sourceComponentId', compChildId)
    if (owner) graph.updateNode(owner.id, { instanceOverrides: owner.instanceOverrides })
  }
  if (instChild.type !== 'INSTANCE') graph.updateNode(instChild.id, { componentId: compChildId })
}

function matchFallbackChildren(
  graph: SceneGraph,
  compParent: SceneNode,
  instParent: SceneNode,
  instParentId: string,
  context: InstanceSyncContext,
  instChildMap: Map<string, SceneNode>,
  usedInstChildIds: Set<string>
): void {
  const fallbackByType = new Map<SceneNode['type'], Map<string, SceneNode[]>>()
  const remainingCandidateCount = new Map<SceneNode['type'], number>()
  const unmatchedComponentCount = new Map<SceneNode['type'], number>()
  for (const compChildId of compParent.childIds) {
    if (instChildMap.has(compChildId)) continue
    const child = graph.nodes.get(compChildId)
    if (child) {
      unmatchedComponentCount.set(child.type, (unmatchedComponentCount.get(child.type) ?? 0) + 1)
    }
  }
  for (const childId of instParent.childIds) {
    const child = graph.nodes.get(childId)
    if (!child || usedInstChildIds.has(child.id)) continue
    remainingCandidateCount.set(child.type, (remainingCandidateCount.get(child.type) ?? 0) + 1)
    let byName = fallbackByType.get(child.type)
    if (!byName) {
      byName = new Map()
      fallbackByType.set(child.type, byName)
    }
    const queue = byName.get(child.name)
    if (queue) queue.push(child)
    else byName.set(child.name, [child])
  }

  // Match by name and type with FIFO queues to preserve sibling order in linear time.
  for (const compChildId of compParent.childIds) {
    if (instChildMap.has(compChildId)) continue
    const compChild = graph.nodes.get(compChildId)
    if (!compChild) continue
    const candidatesByName = fallbackByType.get(compChild.type)
    const candidateCount = remainingCandidateCount.get(compChild.type) ?? 0
    if (candidateCount > (unmatchedComponentCount.get(compChild.type) ?? 0)) continue
    const match = candidatesByName?.get(compChild.name)?.shift()
    if (!match) continue
    remainingCandidateCount.set(compChild.type, candidateCount - 1)
    instChildMap.set(compChildId, match)
    usedInstChildIds.add(match.id)
    linkMatchedChild(graph, context, instParentId, match, compChildId)
  }
}

function sortInstanceChildren(
  graph: SceneGraph,
  instParent: SceneNode,
  instParentId: string,
  compChildOrder: string[],
  overrides: InstanceOverrideState,
  matched: ReadonlyMap<string, SceneNode>
): void {
  // A replaced layer copies nothing, so its place comes from the layer it was matched to.
  const matchedLayer = new Map([...matched].map(([layerId, child]) => [child.id, layerId]))
  const orderMap = new Map<string, number>()
  for (let i = 0; i < compChildOrder.length; i++) orderMap.set(compChildOrder[i], i)

  const ranks = new Map<string, number>()
  for (let index = 0; index < instParent.childIds.length; index++) {
    const childId = instParent.childIds[index]
    const node = graph.nodes.get(childId)
    const mapped =
      matchedLayer.get(childId) ?? (node && copiedComponentLayerId(overrides, instParentId, node))
    const componentIndex = mapped ? orderMap.get(mapped) : undefined
    ranks.set(childId, componentIndex ?? compChildOrder.length + index)
  }
  const sorted = instParent.childIds.toSorted(
    (left, right) => (ranks.get(left) ?? 0) - (ranks.get(right) ?? 0)
  )
  // Move through the graph so the reorder is reported, as collaboration syncs it.
  sorted.forEach((childId, index) => {
    if (instParent.childIds[index] !== childId) graph.insertChildAt(childId, instParentId, index)
  })
}

/** True when syncing `compParentId` into `instParentId` would form a cycle. */
function isCyclicSync(graph: SceneGraph, compParentId: string, instParentId: string): boolean {
  return compParentId === instParentId || graph.isDescendant(instParentId, compParentId)
}

/**
 * Children already linked to a component child: a layer an instance put in place of one, or a
 * copy by sourceComponentId or componentId.
 */
function matchLinkedChildren(
  graph: SceneGraph,
  instParent: SceneNode,
  instParentId: string,
  overrides: InstanceOverrideState,
  owner: SceneNode | undefined,
  compParent: SceneNode,
  instChildMap: Map<string, SceneNode>,
  usedInstChildIds: Set<string>
): void {
  const compChildIdSet = new Set(compParent.childIds)
  const replacements = new Set<string>()
  // Replaced layers first: each keeps the place it took, whatever else claims it.
  for (const childId of instParent.childIds) {
    const replaced = replacedLayerIn(owner, childId)
    const layerId = replaced && replacedLayerMatch(graph, replaced, compParent.childIds)
    const child = graph.nodes.get(childId)
    if (!layerId || !child || instChildMap.has(layerId)) continue
    instChildMap.set(layerId, child)
    usedInstChildIds.add(child.id)
    replacements.add(child.id)
  }
  for (const childId of instParent.childIds) {
    const child = graph.nodes.get(childId)
    if (!child || replacements.has(child.id)) continue
    const mappedComponentId = copiedComponentLayerId(overrides, instParentId, child)
    if (mappedComponentId && compChildIdSet.has(mappedComponentId)) {
      // The first copy of a layer keeps it; a duplicate stays unmatched for the sync to remove.
      if (instChildMap.has(mappedComponentId)) continue
      instChildMap.set(mappedComponentId, child)
      usedInstChildIds.add(child.id)
    }
  }
}

/**
 * Pass 3 of a sync: bring along the copy of a layer moved here inside the component, bring back
 * one the sync removed when its layer returns, or clone a layer the instance has no copy of. A
 * clone takes its own subtree unless copies the instance has belong in it, which the recursion
 * moves in instead. Children left unmatched are the sync's to remove once it finishes.
 */
function placeMissingChildren(
  graph: SceneGraph,
  compParent: SceneNode,
  instParent: SceneNode,
  instChildMap: Map<string, SceneNode>,
  usedInstChildIds: Set<string>,
  context: InstanceSyncContext
): void {
  for (const child of instChildMap.values()) context.matched.add(child.id)

  for (const compChildId of compParent.childIds) {
    if (instChildMap.has(compChildId)) continue
    const moved =
      unplacedCopy(graph, context, compChildId, instParent.id) ??
      restoreRemovedCopy(graph, context, compChildId, instParent.id)
    if (moved) {
      graph.insertChildAt(moved.id, instParent.id, instParent.childIds.length)
      instChildMap.set(compChildId, moved)
      usedInstChildIds.add(moved.id)
      context.matched.add(moved.id)
      continue
    }
    const src = graph.nodes.get(compChildId)
    if (!src) continue
    const clone = cloneChildInCoordinates(graph, src, compParent, instParent)
    if (src.childIds.length > 0 && !hasUnplacedCopiesBelow(graph, context, compChildId)) {
      cloneChildrenWithMapping(graph, compChildId, clone.id)
    }
    applyEnclosingAssignments(graph, clone)
    applyBoundPaintColorsIn(graph, clone.id)
    instChildMap.set(compChildId, clone)
    usedInstChildIds.add(clone.id)
    context.matched.add(clone.id)
  }
  for (const childId of instParent.childIds) {
    if (!usedInstChildIds.has(childId)) context.leftovers.add(childId)
  }
}

export function syncChildren(
  graph: SceneGraph,
  compParentId: string,
  instParentId: string,
  overrides: InstanceOverrideState,
  context: InstanceSyncContext = createInstanceSyncContext(instParentId, overrides)
): void {
  // An instance inside its own component would clone the component into itself without end.
  if (isCyclicSync(graph, compParentId, instParentId)) return

  const compParent = graph.nodes.get(compParentId)
  const instParent = graph.nodes.get(instParentId)
  if (!compParent || !instParent) return

  const instChildMap = new Map<string, SceneNode>()
  const usedInstChildIds = new Set<string>()

  // The instance that records overrides of these children is the same for all of them.
  const owner =
    instParent.type === 'INSTANCE'
      ? instParent
      : graph.closest(instParent.id, (node) => node.type === 'INSTANCE')

  // Pass 1: Direct matching via a replacement, sourceComponentId, or componentId
  matchLinkedChildren(
    graph,
    instParent,
    instParentId,
    overrides,
    owner,
    compParent,
    instChildMap,
    usedInstChildIds
  )

  // Pass 2: Fallback matching for unmatched children (e.g. from Figma imports)
  matchFallbackChildren(
    graph,
    compParent,
    instParent,
    instParentId,
    context,
    instChildMap,
    usedInstChildIds
  )

  placeMissingChildren(graph, compParent, instParent, instChildMap, usedInstChildIds, context)

  // Pass 4: Synchronize properties and recurse
  for (const compChildId of compParent.childIds) {
    const compChild = graph.nodes.get(compChildId)
    const instChild = instChildMap.get(compChildId)
    if (!compChild || !instChild) continue
    // A replaced layer is the instance's own: nothing of the layer it replaced reaches it, also
    // when it followed that layer here from elsewhere in the component.
    if (replacedLayerIn(owner, instChild.id) !== undefined) continue

    const protectedField = childBindingProtection(graph, instChild, overrides)
    const driven = propertyDrivenFields(graph, instChild, compChild)
    const kept = (key: string) =>
      driven.has(key) || isProtectedSyncField(instChild, key, protectedField)
    const componentScale =
      (compChild.componentScale * instParent.componentScale) / compParent.componentScale
    const effectiveSource = sourceWithEffectiveFill(graph, compChild, instChild)
    const source = sourceInTargetCoordinates(effectiveSource, componentScale)
    // Which properties a layer serves is the component's to say; a slot or exposed layer
    // created on the component becomes one in every instance.
    const updates: Partial<SceneNode> = {
      componentScale,
      componentPropertyReferences: structuredClone(compChild.componentPropertyReferences)
    }
    syncBindingFields(instChild, source, updates, protectedField)
    syncVariableModeFields(
      instChild,
      source,
      updates,
      (field) => driven.has(field) || protectedField(field)
    )
    const placement = copySyncedFields(updates, instChild, source, {
      compParent,
      instParent,
      factor: componentScale / compChild.componentScale,
      skip: kept
    })
    Object.assign(updates, assignedFieldValues(graph, instChild, compChild))
    keepOwnContentSize(graph, updates, instChild, source, placement)
    updateSyncedProps(graph, instChild, updates, kept)

    if (
      compChild.childIds.length > 0 &&
      !hasNodeInstanceOverride(overrides, instParentId, instChild.id, 'componentId') &&
      // The component's frame is the authority on which slot this is; instance copies of
      // its bindings are not synced.
      !ownsSlotContent(graph, instChild, slotPropertyId(compChild))
    ) {
      syncChildren(graph, compChildId, instChild.id, overrides, context)
    }
  }

  // Pass 5: Sort instance children to match component child order
  sortInstanceChildren(
    graph,
    instParent,
    instParentId,
    compParent.childIds,
    overrides,
    instChildMap
  )
}
