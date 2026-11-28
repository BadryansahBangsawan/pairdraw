import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { getAxisAlignedWorldBounds, getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import { canCreateInstance, INSTANCE_SYNC_FIELD_OWNERS } from '@pairdraw/scene-graph/instances'
import {
  clearInstanceOverrides,
  cloneInstanceOverrideState,
  type InstanceOverrideState
} from '@pairdraw/scene-graph/instances/overrides'
import Matrix from '@pairdraw/scene-graph/matrix'
import type { Vector } from '@pairdraw/scene-graph/primitives'
import { slotScope } from '@pairdraw/scene-graph/slots'

import { getNodeEditCapability } from '#core/editor/capabilities'
import { prepareSlotEdits } from '#core/editor/components/slots'
import { recordSubtreeEdit } from '#core/editor/components/slots/history'
import { recordEdit } from '#core/editor/history/edit'
import { restoreSubtree, snapshotSubtree } from '#core/editor/history/subtree'
import type { EditorContext } from '#core/editor/types'
import {
  canPushInstanceOverrides as canPushInstanceOverridesInGraph,
  instanceOverrides,
  pushInstanceOverrides as pushInstanceOverridesInGraph,
  resetInstanceOverrides as resetInstanceOverridesInGraph
} from '#core/figma-api/overrides'

/**
 * The overrides of the instances an instance holds, down to the first instance on each branch:
 * the ones detaching it hands their layers' overrides to.
 */
function nestedInstanceOverrides(
  ctx: EditorContext,
  instanceId: string
): Map<string, InstanceOverrideState> {
  const states = new Map<string, InstanceOverrideState>()
  const visit = (parentId: string): void => {
    for (const child of ctx.graph.getChildren(parentId)) {
      if (child.type === 'INSTANCE')
        states.set(child.id, cloneInstanceOverrideState(child.instanceOverrides))
      else visit(child.id)
    }
  }
  visit(instanceId)
  return states
}
type DefaultInstancePlacement = {
  local: Vector
  world: Vector
}

function defaultInstancePlacement(
  ctx: EditorContext,
  component: SceneNode,
  parentId: string
): DefaultInstancePlacement {
  const bounds = getAxisAlignedWorldBounds(component, ctx.graph)
  const world = { x: bounds.x + bounds.width + 40, y: bounds.y }
  const parent = ctx.graph.getNode(parentId)
  if (!parent) return { local: world, world }
  const inverse = Matrix.invert(getWorldMatrix(parent, ctx.graph))
  return { local: inverse ? Matrix.mapPoint(inverse, world) : world, world }
}

function alignInstanceWorldBounds(
  ctx: EditorContext,
  instance: SceneNode,
  parentId: string,
  target: Vector
): void {
  const bounds = getAxisAlignedWorldBounds(instance, ctx.graph)
  const worldDelta = { x: target.x - bounds.x, y: target.y - bounds.y }
  const parent = ctx.graph.getNode(parentId)
  const inverse = parent ? Matrix.invert(getWorldMatrix(parent, ctx.graph)) : null
  if (!inverse) {
    ctx.graph.updateNode(instance.id, {
      x: instance.x + worldDelta.x,
      y: instance.y + worldDelta.y
    })
    return
  }
  const origin = Matrix.mapPoint(inverse, { x: 0, y: 0 })
  const delta = Matrix.mapPoint(inverse, worldDelta)
  ctx.graph.updateNode(instance.id, {
    x: instance.x + delta.x - origin.x,
    y: instance.y + delta.y - origin.y
  })
}

export function createComponentInstanceActions(ctx: EditorContext) {
  function createInstance(
    componentId: string,
    x?: number,
    y?: number,
    parentId = ctx.state.currentPageId
  ) {
    const component = ctx.graph.getNode(componentId)
    if (component?.type !== 'COMPONENT') return null
    if (!canCreateInstance(ctx.graph, componentId, parentId)) return null
    if (!prepareSlotEdits(ctx, [parentId])) return null

    const previousSelection = new Set(ctx.state.selectedIds)
    const defaultPlacement = defaultInstancePlacement(ctx, component, parentId)
    const instance = ctx.graph.createInstance(componentId, parentId, {
      x: x ?? defaultPlacement.local.x,
      y: y ?? defaultPlacement.local.y
    })
    if (!instance) return null
    if (x === undefined && y === undefined) {
      alignInstanceWorldBounds(ctx, instance, parentId, defaultPlacement.world)
    }

    const instanceId = instance.id
    ctx.setSelectedIds(new Set([instanceId]))
    // Redo restores the layers the instance had, ids included, so overrides and links it took
    // keep their targets; creating an instance again would make new ones.
    const subtree = snapshotSubtree(ctx.graph, instanceId)

    ctx.undo.push({
      label: 'Create instance',
      forward: () => {
        if (!ctx.graph.getNode(instanceId)) {
          const root = subtree.get(instanceId)
          if (root) restoreSubtree(ctx.graph, root, parentId, subtree)
        }
        ctx.setSelectedIds(new Set([instanceId]))
      },
      inverse: () => {
        ctx.graph.deleteNode(instanceId)
        ctx.setSelectedIds(new Set(previousSelection))
      }
    })
    return instanceId
  }

  /** Place an instance of a component; claiming a slot it lands in is part of the same undo step. */
  function createInstanceFromComponent(
    componentId: string,
    x?: number,
    y?: number,
    parentId = ctx.state.currentPageId
  ) {
    return ctx.undo.runBatch('Create instance', () => createInstance(componentId, x, y, parentId))
  }

  function detachInstance(selectedNode: SceneNode | undefined) {
    if (selectedNode?.type !== 'INSTANCE') return

    const prevComponentId = selectedNode.componentId
    const previousOverrides = cloneInstanceOverrideState(selectedNode.instanceOverrides)
    const previousNestedOverrides = nestedInstanceOverrides(ctx, selectedNode.id)

    ctx.graph.detachInstance(selectedNode.id)
    ctx.setSelectedIds(new Set([selectedNode.id]))

    ctx.undo.push({
      label: 'Detach instance',
      forward: () => {
        ctx.graph.detachInstance(selectedNode.id)
        ctx.requestRender()
      },
      inverse: () => {
        ctx.graph.updateNode(selectedNode.id, {
          type: 'INSTANCE',
          componentId: prevComponentId,
          instanceOverrides: cloneInstanceOverrideState(previousOverrides)
        })
        // Detaching gave the instances it holds their layers' overrides; undoing takes them back.
        for (const [id, overrides] of previousNestedOverrides)
          ctx.graph.updateNode(id, { instanceOverrides: cloneInstanceOverrideState(overrides) })
      }
    })
  }

  /**
   * Whether `id` is an instance holding any edit of its own, so Reset all changes has work. An
   * older file may have saved an edit inside a slot as an override; slot content is the instance's
   * own and its reset does nothing, so it does not count.
   */
  function instanceHasOverrides(id: string): boolean {
    const node = ctx.graph.getNode(id)
    if (node?.type !== 'INSTANCE') return false
    return instanceOverrides(ctx.graph, node).some((entry) => !isSlotContent(ctx.graph, entry.id))
  }

  /** Figma's Reset all changes: the instance and the ones inside it go back to their components. */
  function resetInstanceOverridesFromSelection(id: string): void {
    const node = ctx.graph.getNode(id)
    if (node?.type !== 'INSTANCE') return
    recordSubtreeEdit(ctx, 'Reset all changes', id, () =>
      resetInstanceOverridesInGraph(ctx.graph, node)
    )
  }

  /** Whether a layer is the content an instance put inside its slot. */
  function isSlotContent(graph: SceneGraph, id: string): boolean {
    const parentId = graph.getNode(id)?.parentId
    return !!parentId && slotScope(graph, parentId).kind === 'slot'
  }

  /** The instance a layer's own edits are recorded on: the layer itself, or its nearest instance. */
  function overrideOwner(id: string): SceneNode | undefined {
    const node = ctx.graph.getNode(id)
    if (!node) return undefined
    if (node.type === 'INSTANCE') return node
    return node.parentId
      ? ctx.graph.closest(node.parentId, (current) => current.type === 'INSTANCE')
      : undefined
  }

  /**
   * Whether this layer differs from its component: its own fields, or for an instance, the state
   * of the layers it holds (resetting it clears all of them, as the review found). Content inside
   * a slot is never an override, even when an older file recorded one.
   */
  function layerHasOverrides(id: string): boolean {
    const node = ctx.graph.getNode(id)
    if (!node || isSlotContent(ctx.graph, id)) return false
    if (node.type === 'INSTANCE')
      return node.instanceOverrides.self.size > 0 || node.instanceOverrides.descendants.size > 0
    const owner = overrideOwner(id)
    return (owner?.instanceOverrides.descendants.get(id)?.size ?? 0) > 0
  }

  /**
   * The fields this layer changes relative to its component, read from the instance's own override
   * state rather than by comparing the two layers. Slot content changes nothing: it is the
   * instance's content, not an override.
   */
  function overriddenFields(id: string): ReadonlySet<string> {
    const node = ctx.graph.getNode(id)
    if (!node || isSlotContent(ctx.graph, id)) return new Set()
    const entry =
      node.type === 'INSTANCE'
        ? node.instanceOverrides.self
        : overrideOwner(id)?.instanceOverrides.descendants.get(id)
    const fields = new Set<string>()
    for (const field of entry?.keys() ?? []) fields.add(INSTANCE_SYNC_FIELD_OWNERS[field] ?? field)
    return fields
  }

  /**
   * The recorded keys a panel row's fields stand for: the names themselves plus every field the
   * table says belongs to one of them, so resetting the typography row also clears a styled range.
   */
  function recordedOverrideKeys(fields: readonly string[]): string[] {
    const keys = new Set<string>(fields)
    for (const [recorded, owner] of Object.entries(INSTANCE_SYNC_FIELD_OWNERS)) {
      if (owner && fields.includes(owner)) keys.add(recorded)
    }
    return [...keys]
  }

  /** Whether this layer can differ from a component at all, so a row may reserve a marker slot. */
  function canOverrideFields(id: string): boolean {
    return !!ctx.graph.getNode(id) && !isSlotContent(ctx.graph, id) && !!overrideOwner(id)
  }

  /** The outermost instance holding `instance`, which is the one that syncs its whole tree. */
  function outermostInstance(instance: SceneNode): SceneNode {
    let outermost = instance
    for (
      let parent = instance.parentId
        ? ctx.graph.closest(instance.parentId, (current) => current.type === 'INSTANCE')
        : undefined;
      parent;
      parent = parent.parentId
        ? ctx.graph.closest(parent.parentId, (current) => current.type === 'INSTANCE')
        : undefined
    )
      outermost = parent
    return outermost
  }

  /**
   * Figma's reset on one layer of an instance: the layer goes back to its component's value while
   * the rest of the instance keeps its changes, over one undo step.
   */
  function resetLayerOverridesFromSelection(id: string, fields?: readonly string[]): void {
    const node = ctx.graph.getNode(id)
    const owner = node ? overrideOwner(id) : undefined
    if (!node || !owner) return
    // Slot content is not an override, so resetting its row would revert the instance's own copy.
    if (isSlotContent(ctx.graph, id)) return
    // A row's names stand for the keys they are mapped from, such as `text` for a styled range.
    const keys = fields ? recordedOverrideKeys(fields) : undefined
    recordSubtreeEdit(
      ctx,
      keys ? 'Reset property changes' : 'Reset layer changes',
      owner.id,
      () => {
        const without = (
          state: InstanceOverrideState,
          targetId: string,
          keys?: readonly string[]
        ) => {
          if (!keys) {
            state.descendants.delete(targetId)
            return
          }
          const entry = state.descendants.get(targetId)
          if (!entry) return
          for (const key of keys) entry.delete(key)
          if (entry.size === 0) state.descendants.delete(targetId)
        }
        if (node.type === 'INSTANCE') {
          const state = cloneInstanceOverrideState(node.instanceOverrides)
          if (keys) {
            // A row on the instance edits `self`; its descendants keep their own fields.
            for (const field of keys) state.self.delete(field)
          } else {
            clearInstanceOverrides(state)
          }
          ctx.graph.updateNode(node.id, { instanceOverrides: state })
          if (node.id !== owner.id) {
            const holding = cloneInstanceOverrideState(owner.instanceOverrides)
            without(holding, node.id, keys)
            ctx.graph.updateNode(owner.id, { instanceOverrides: holding })
          }
        } else {
          const state = cloneInstanceOverrideState(owner.instanceOverrides)
          without(state, node.id, keys)
          ctx.graph.updateNode(owner.id, { instanceOverrides: state })
        }
        ctx.graph.syncInstance(outermostInstance(owner).id)
      }
    )
  }

  /** Whether a library owns the main component, whose changes only its library can take. */
  function mainComponentEditable(componentId: string): boolean {
    return getNodeEditCapability(ctx.graph, componentId).editable
  }

  /**
   * Figma's Push changes to main component: the instance's edits move to its main component,
   * and the instance follows them. A library's main component cannot take them.
   */
  function canPushInstanceOverrides(id: string): boolean {
    const node = ctx.graph.getNode(id)
    return (
      node?.type === 'INSTANCE' &&
      canPushInstanceOverridesInGraph(ctx.graph, node, mainComponentEditable)
    )
  }

  function pushInstanceOverridesFromSelection(id: string): boolean {
    const node = ctx.graph.getNode(id)
    if (node?.type !== 'INSTANCE' || !canPushInstanceOverrides(id)) return false
    return recordEdit(ctx, { label: 'Push changes to main component' }, () =>
      pushInstanceOverridesInGraph(ctx.graph, node, mainComponentEditable)
    )
  }

  return {
    createInstanceFromComponent,
    detachInstance,
    instanceHasOverrides,
    layerHasOverrides,
    canOverrideFields,
    overriddenFields,
    resetLayerOverrides: resetLayerOverridesFromSelection,
    resetLayerOverrideFields: (id: string, fields: readonly string[]) =>
      resetLayerOverridesFromSelection(id, fields),
    canPushInstanceOverrides,
    pushInstanceOverrides: pushInstanceOverridesFromSelection,
    resetInstanceOverrides: resetInstanceOverridesFromSelection
  }
}
