import { isGeneratedFrame } from '../generated'
import type { SceneGraph } from '../graph'
import {
  cloneInstanceOverrideState,
  getInstanceOverride,
  ownInstanceOverrides,
  setInstanceOverride,
  type InstanceOverrideState
} from '../instances/overrides'
import { cloneChildrenWithMapping } from '../instances/sync'
import type { SceneNode } from '../types'
import { applyBoundPaintColorsIn } from '../variables/paints'
import { ownsSlotContent, slotPropertyId } from './frames'

/**
 * Where layers may be added, moved, or removed under a parent:
 * - `free`: outside any instance, or inside a component definition;
 * - `slot`: inside a slot of an instance, whose content the instance owns or can claim;
 * - `locked`: anywhere else inside an instance, whose layers come from its component, or inside a
 *   generated frame such as a sticky note, whose layers come from its template.
 */
export type SlotScope =
  | { kind: 'free' }
  | { kind: 'slot'; frame: SceneNode; instance: SceneNode; propertyId: string }
  | { kind: 'locked'; owner: SceneNode }

function nearestInstance(graph: SceneGraph, node: SceneNode): SceneNode | undefined {
  return node.parentId
    ? graph.closest(node.parentId, (current) => current.type === 'INSTANCE')
    : undefined
}

/**
 * Marks which component property an instance assigns, so a save writes the assignment rather than
 * the one the file held before the slot's content became the instance's own or its component's.
 */
function markAssignmentEdited(instance: SceneNode): void {
  if (instance.source.editedFields.includes('componentPropertyAssignments')) return
  instance.source.editedFields = [...instance.source.editedFields, 'componentPropertyAssignments']
}

export function slotScope(graph: SceneGraph, parentId: string): SlotScope {
  const owner = graph.closest(
    parentId,
    (current) =>
      !!slotPropertyId(current) || current.type === 'INSTANCE' || isGeneratedFrame(current)
  )
  if (!owner) return { kind: 'free' }
  const propertyId = slotPropertyId(owner)
  if (!propertyId) return { kind: 'locked', owner }
  const instance = nearestInstance(graph, owner)
  return instance ? { kind: 'slot', frame: owner, instance, propertyId } : { kind: 'free' }
}

/** Every layer below `node`; `enterInstances` also walks the layers of nested instances. */
function descendants(graph: SceneGraph, node: SceneNode, enterInstances: boolean): SceneNode[] {
  const result: SceneNode[] = []
  const visit = (parent: SceneNode): void => {
    for (const childId of parent.childIds) {
      const child = graph.nodes.get(childId)
      if (!child) continue
      result.push(child)
      if (enterInstances || child.type !== 'INSTANCE') visit(child)
    }
  }
  visit(node)
  return result
}

/**
 * Make the instance own its slot's content, as Figma does on the first edit: the layers
 * stay where they are, but stop following the component. Overrides the instance held for
 * them become their own values, or move to the nested instance they belong to.
 */
export function claimSlotContent(
  graph: SceneGraph,
  scope: Extract<SlotScope, { kind: 'slot' }>
): void {
  const { frame, instance, propertyId } = scope
  if (ownsSlotContent(graph, frame, propertyId)) return
  const overrides = ownInstanceOverrides(instance)
  for (const node of descendants(graph, frame, false)) {
    overrides.descendants.delete(node.id)
    if (node.type !== 'INSTANCE') {
      graph.updateNode(node.id, { componentId: null })
      continue
    }
    // A nested instance keeps the overrides its former owner applied inside it.
    for (const inner of descendants(graph, node, true)) {
      const fields = overrides.descendants.get(inner.id)
      if (!fields) continue
      for (const [field, value] of fields)
        if (field !== 'sourceComponentId')
          setInstanceOverride(ownInstanceOverrides(node), node.id, inner.id, field, value)
      overrides.descendants.delete(inner.id)
    }
    graph.updateNode(node.id, { instanceOverrides: ownInstanceOverrides(node) })
  }
  graph.updateNode(instance.id, {
    instanceOverrides: overrides,
    componentPropertyAssignments: { ...instance.componentPropertyAssignments, [propertyId]: '' }
  })
  const claimed = graph.getNode(instance.id)
  if (claimed) markAssignmentEdited(claimed)
}

/**
 * What claiming a slot changes besides the edited layer, so one undo step can put it all back:
 * the instance's assignment and override state, and the copies' component addresses.
 */
export interface SlotClaimSnapshot {
  instanceId: string
  assignments: SceneNode['componentPropertyAssignments']
  editedFields: string[]
  overrides: InstanceOverrideState
  componentIds: Map<string, string | null>
  nestedOverrides: Map<string, InstanceOverrideState>
}

/** The state `claimSlotContent` would replace, or null when the instance already owns the slot. */
export function snapshotSlotClaim(
  graph: SceneGraph,
  scope: Extract<SlotScope, { kind: 'slot' }>
): SlotClaimSnapshot | null {
  if (ownsSlotContent(graph, scope.frame, scope.propertyId)) return null
  const instance = graph.getNode(scope.instance.id)
  if (!instance) return null
  const componentIds = new Map<string, string | null>()
  const nestedOverrides = new Map<string, InstanceOverrideState>()
  for (const node of descendants(graph, scope.frame, false)) {
    componentIds.set(node.id, node.componentId)
    if (node.type === 'INSTANCE') {
      nestedOverrides.set(node.id, cloneInstanceOverrideState(node.instanceOverrides))
    }
  }
  return {
    instanceId: instance.id,
    assignments: { ...instance.componentPropertyAssignments },
    editedFields: [...instance.source.editedFields],
    overrides: cloneInstanceOverrideState(instance.instanceOverrides),
    componentIds,
    nestedOverrides
  }
}

/** Undo a claim: the instance stops owning the slot and its copies follow the component again. */
export function restoreSlotClaim(graph: SceneGraph, snapshot: SlotClaimSnapshot): void {
  for (const [id, componentId] of snapshot.componentIds) {
    if (graph.nodes.has(id)) graph.updateNode(id, { componentId })
  }
  for (const [id, overrides] of snapshot.nestedOverrides) {
    if (graph.nodes.has(id)) {
      graph.updateNode(id, { instanceOverrides: cloneInstanceOverrideState(overrides) })
    }
  }
  const instance = graph.getNode(snapshot.instanceId)
  if (!instance) return
  graph.updateNode(snapshot.instanceId, {
    componentPropertyAssignments: { ...snapshot.assignments },
    instanceOverrides: cloneInstanceOverrideState(snapshot.overrides),
    source: { ...instance.source, editedFields: [...snapshot.editedFields] }
  })
}

/**
 * The instance guard's refusal. Commands catch this one class to explain the refusal; every other
 * error keeps propagating as a real failure.
 */
export class InstanceGuardError extends Error {
  constructor(
    readonly method: string,
    refusal: string
  ) {
    super(refusal)
    this.name = 'InstanceGuardError'
  }
}

function lockedOwnerLabel(owner: SceneNode): string {
  return owner.type === 'INSTANCE'
    ? `Instance "${owner.name}" keeps its own layers; put content in one of its slots, or detach it first.`
    : `"${owner.name}" keeps its own layers.`
}

/**
 * Why a new child under `parentId` would be refused, or null when it is allowed. Pure: a caller
 * that only asks (a menu greying a command) never claims a slot.
 */
function sliceParentRefusal(graph: SceneGraph, parentId: string, method: string): string | null {
  if (graph.getNode(parentId)?.type !== 'SLICE') return null
  return `in ${method}: Cannot add a layer to a slice: a slice is an export region.`
}

export function childPlacementRefusal(
  graph: SceneGraph,
  parentId: string,
  method: string
): string | null {
  const sliceRefusal = sliceParentRefusal(graph, parentId, method)
  if (sliceRefusal) return sliceRefusal
  const scope = slotScope(graph, parentId)
  if (scope.kind !== 'locked') return null
  return `in ${method}: Cannot move node. New parent is an instance or is inside of an instance. ${lockedOwnerLabel(scope.owner)}`
}

/** Refuse a new child under the locked part of an instance, as Figma's appendChild does. */
export function assertChildPlacement(graph: SceneGraph, parentId: string, method: string): void {
  const refusal = childPlacementRefusal(graph, parentId, method)
  if (refusal) throw new InstanceGuardError(method, refusal)
  const scope = slotScope(graph, parentId)
  if (scope.kind === 'slot') claimSlotContent(graph, scope)
}

/** Why grouping or moving these layers there would be refused, or null when it is allowed. */
export function groupPlacementRefusal(
  graph: SceneGraph,
  parentId: string,
  memberIds: readonly string[],
  method: string
): string | null {
  const sliceRefusal = sliceParentRefusal(graph, parentId, method)
  if (sliceRefusal) return sliceRefusal
  const destination = slotScope(graph, parentId)
  if (destination.kind === 'locked')
    return `in ${method}: Cannot move node. New parent is an instance or is inside of an instance. ${lockedOwnerLabel(destination.owner)}`
  for (const id of memberIds) {
    const parent = graph.getNode(id)?.parentId
    if (!parent) continue
    const source = slotScope(graph, parent)
    if (source.kind === 'locked')
      return `in ${method}: Cannot move node. Node is inside of an instance. ${lockedOwnerLabel(source.owner)}`
  }
  return null
}

/** Refuse grouping layers under the locked part, or pulling locked layers out of it. */
export function assertGroupPlacement(
  graph: SceneGraph,
  parentId: string,
  memberIds: readonly string[],
  method: string
): void {
  const refusal = groupPlacementRefusal(graph, parentId, memberIds, method)
  if (refusal) throw new InstanceGuardError(method, refusal)
  const destination = slotScope(graph, parentId)
  if (destination.kind === 'slot') claimSlotContent(graph, destination)
  for (const id of memberIds) {
    const parent = graph.getNode(id)?.parentId
    if (!parent) continue
    const source = slotScope(graph, parent)
    if (source.kind === 'slot') claimSlotContent(graph, source)
  }
}

/** Why moving this layer out of its parent would be refused, or null when it is allowed. */
export function nodeMovementRefusal(
  graph: SceneGraph,
  nodeId: string,
  method: string
): string | null {
  const parentId = graph.getNode(nodeId)?.parentId
  if (!parentId) return null
  const scope = slotScope(graph, parentId)
  if (scope.kind !== 'locked') return null
  return `in ${method}: Cannot move node. Node is inside of an instance. ${lockedOwnerLabel(scope.owner)}`
}

/** Refuse moving a layer out of the locked part of an instance, as Figma does. */
export function assertNodeMovable(graph: SceneGraph, nodeId: string, method: string): void {
  const refusal = nodeMovementRefusal(graph, nodeId, method)
  if (refusal) throw new InstanceGuardError(method, refusal)
  const parentId = graph.getNode(nodeId)?.parentId
  if (!parentId) return
  const scope = slotScope(graph, parentId)
  if (scope.kind === 'slot') claimSlotContent(graph, scope)
}

/**
 * The slot scope a layer sits inside, walking out past a locked frame such as a nested instance:
 * an edit anywhere below the slot is still content the instance put there.
 */
export function enclosingSlotScope(
  graph: SceneGraph,
  fromId: string
): Extract<SlotScope, { kind: 'slot' }> | null {
  let currentId: string | undefined = fromId
  while (currentId) {
    const scope = slotScope(graph, currentId)
    if (scope.kind === 'slot') return scope
    if (scope.kind === 'free') return null
    const node = graph.getNode(currentId)
    // A locked frame of unknown kind (a generated frame) has no enclosing slot to claim.
    if (node?.type !== 'INSTANCE') return null
    currentId = node.parentId ?? undefined
  }
  return null
}

/** The component layer an instance layer was cloned from. */
function componentSource(instance: SceneNode, node: SceneNode): string | null {
  const mapped = getInstanceOverride(
    instance.instanceOverrides,
    instance.id,
    node.id,
    'sourceComponentId'
  )
  return typeof mapped === 'string' ? mapped : node.componentId
}

/** Return the slot to its component's content: the instance stops owning it. */
export function resetSlotContent(
  graph: SceneGraph,
  scope: Extract<SlotScope, { kind: 'slot' }>
): void {
  const { frame, instance, propertyId } = scope
  for (const childId of Array.from(frame.childIds)) graph.deleteNode(childId)
  const assignments = { ...instance.componentPropertyAssignments }
  Reflect.deleteProperty(assignments, propertyId)
  graph.updateNode(instance.id, { componentPropertyAssignments: assignments })
  const released = graph.getNode(instance.id)
  if (released) markAssignmentEdited(released)
  const source = componentSource(instance, frame)
  if (!source || !graph.nodes.has(source)) return
  cloneChildrenWithMapping(graph, source, frame.id)
  for (const childId of frame.childIds) applyBoundPaintColorsIn(graph, childId)
}

/** Remove everything from the slot; the instance keeps owning it, now empty. */
export function clearSlotContent(
  graph: SceneGraph,
  scope: Extract<SlotScope, { kind: 'slot' }>
): void {
  claimSlotContent(graph, scope)
  for (const childId of Array.from(scope.frame.childIds)) graph.deleteNode(childId)
}
