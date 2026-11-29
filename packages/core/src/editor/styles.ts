import { isNil } from 'es-toolkit'

import type { SceneNode, SharedStyleKind, SharedStyleType } from '@pairdraw/scene-graph'
import { hasInstanceOverride } from '@pairdraw/scene-graph/instances'
import {
  SHARED_STYLE_FIELDS,
  sharedStyleLayers,
  sharedStyleRefKey,
  sharedStyleTypeForKind
} from '@pairdraw/scene-graph/shared-styles'

import { styleNodeProps, styleNodeType } from '#core/io/formats/design-tokens/apply'

import type { NodeActions } from './nodes'
import type { EditorContext } from './types'

/**
 * A new style node, which redo makes again with the same ids so layers stay attached. The one
 * creator the token import and the style picker share.
 */
export function createStyleNode(
  ctx: EditorContext,
  type: SharedStyleType,
  fields: Partial<SceneNode>
): SceneNode {
  const node = ctx.graph.createNode(
    styleNodeType({ kind: type }),
    ctx.state.currentPageId,
    styleNodeProps({ kind: type }, fields)
  )
  node.source.id = crypto.randomUUID()
  const snapshot = structuredClone(node)
  const parentId = node.parentId
  ctx.undo.push({
    label: 'Add style',
    forward: () => {
      ctx.graph.createNodeWithId(snapshot.id, snapshot.type, parentId, structuredClone(snapshot))
      ctx.requestRender()
    },
    inverse: () => {
      ctx.graph.deleteNode(snapshot.id)
      ctx.requestRender()
    }
  })
  return node
}

const GRID_KINDS = new Set(['FRAME', 'COMPONENT', 'COMPONENT_SET', 'INSTANCE'])

/** Whether a layer can carry this kind of style at all, as the picker's own fields say. */
export function supportsStyleKind(node: SceneNode, kind: SharedStyleKind): boolean {
  if (node.type === 'CANVAS') return false
  if (kind === 'text') return node.type === 'TEXT'
  if (kind === 'grid') return GRID_KINDS.has(node.type)
  return true
}

/** Whether the layer shows something of this kind, such as a fill or an effect to save. */
function carriesStyleKind(node: SceneNode, kind: SharedStyleKind): boolean {
  return SHARED_STYLE_FIELDS[kind].some((field) => {
    const value = node[field]
    return Array.isArray(value) ? value.length > 0 : !isNil(value)
  })
}

/** The layer a created style takes its fields from: the first selected one that shows the kind. */
function styleSource(layers: readonly SceneNode[], kind: SharedStyleKind): SceneNode | undefined {
  return layers.find((layer) => supportsStyleKind(layer, kind) && carriesStyleKind(layer, kind))
}

/**
 * Turns what the selected layers show into one shared style and binds every layer that supports
 * it, as one undo step. The style takes the first layer that shows the kind, so binding changes
 * nothing the person can see; a name may carry `/` groups. Without such a layer nothing is made,
 * as Figma hides creation without paints.
 */
function createStyleFromSelection(
  ctx: EditorContext,
  nodes: NodeActions,
  kind: SharedStyleKind,
  name: string
): SceneNode | null {
  const layers = [...ctx.state.selectedIds]
    .map((id) => ctx.graph.getNode(id))
    .filter((node): node is SceneNode => node !== undefined)
  const first = styleSource(layers, kind)
  if (!first) return null

  const fields: Partial<SceneNode> = {}
  for (const key of SHARED_STYLE_FIELDS[kind]) {
    Object.assign(fields, { [key]: structuredClone(first[key]) })
  }

  return ctx.undo.runBatch('Create style', () => {
    const style = createStyleNode(ctx, sharedStyleTypeForKind(kind), {
      ...fields,
      name: name.trim() || first.name
    })
    const styleId = style.source.id
    const refKey = sharedStyleRefKey(kind)
    for (const layer of layers) {
      if (!supportsStyleKind(layer, kind)) continue
      nodes.updateNodeWithUndo(layer.id, { [refKey]: styleId }, `Apply ${kind} style`)
    }
    ctx.requestRender()
    return style
  })
}

/** Makes shared styles from what a layer shows, as the style picker asks. */
export function createStyleActions(ctx: EditorContext, nodes: NodeActions) {
  return {
    createStyleFromSelection: (kind: SharedStyleKind, name: string) =>
      createStyleFromSelection(ctx, nodes, kind, name),
    /** Whether the selection holds something to save for this kind, so the picker can offer it. */
    updateSharedStyle: (
      styleId: string,
      kind: SharedStyleKind,
      changes: SharedStyleDefinitionChanges
    ) => updateSharedStyle(ctx, nodes, styleId, kind, changes),
    canCreateStyle: (kind: SharedStyleKind) => {
      const layers = [...ctx.state.selectedIds]
        .map((id) => ctx.graph.getNode(id))
        .filter((node): node is SceneNode => node !== undefined)
      return styleSource(layers, kind) !== undefined
    }
  }
}

/** The fields an edit of a shared definition writes for its kind. */
export type SharedStyleDefinitionChanges = Partial<
  Pick<
    SceneNode,
    | 'name'
    | 'symbolDescription'
    | 'fills'
    | 'strokes'
    | 'effects'
    | 'layoutGrids'
    | 'fontFamily'
    | 'fontWeight'
    | 'italic'
    | 'fontStyle'
    | 'fontSize'
    | 'lineHeight'
    | 'letterSpacing'
    | 'textDecoration'
    | 'textCase'
    | 'fontFeatures'
    | 'paragraphSpacing'
    | 'paragraphIndent'
    | 'listSpacing'
  >
>

/**
 * Writes a shared style's definition and re-applies its fields to every layer linked to that style,
 * as one undo step. A layer's own name and description never follow the style. A layer that detached
 * (its reference cleared) is not touched. An instance field the person overrode keeps its value, as
 * in Figma; the other fields still follow.
 */
function updateSharedStyle(
  ctx: EditorContext,
  nodes: NodeActions,
  styleId: string,
  kind: SharedStyleKind,
  changes: SharedStyleDefinitionChanges
): { styleId: string; layerIds: string[] } | null {
  const style = [...sharedStyleLayers(ctx.graph).values()].find(
    (node) => node.source.id === styleId && node.sharedStyleType === sharedStyleTypeForKind(kind)
  )
  if (!style) return null

  const fields = SHARED_STYLE_FIELDS[kind]
  const patch: Partial<SceneNode> = {}
  for (const field of fields) {
    if (field in changes) Object.assign(patch, { [field]: structuredClone(changes[field]) })
  }
  if (changes.name !== undefined) patch.name = changes.name.trim() || style.name
  if (changes.symbolDescription !== undefined) patch.symbolDescription = changes.symbolDescription

  const reference = sharedStyleRefKey(kind)
  const linked = [...ctx.graph.getAllNodes()].filter(
    (node) => node.id !== style.id && node[reference] === styleId
  )
  ctx.undo.runBatch('Edit style', () => {
    for (const layer of linked) {
      // Naming the same reference keeps the node action from treating a definition reapply as a
      // local paint edit.
      const layerPatch: Partial<SceneNode> = { [reference]: styleId }
      for (const field of fields) {
        if (!(field in patch) || hasInstanceOverride(ctx.graph, layer.id, field)) continue
        Object.assign(layerPatch, { [field]: structuredClone(patch[field]) })
      }
      // A rename or description edit changes no linked layer.
      if (Object.keys(layerPatch).length === 1) continue
      nodes.updateNodeWithUndo(layer.id, layerPatch, 'Update style layer')
    }
    nodes.updateNodeWithUndo(style.id, patch, 'Edit style')
  })
  ctx.requestRender()
  return { styleId, layerIds: linked.map((node) => node.id) }
}
