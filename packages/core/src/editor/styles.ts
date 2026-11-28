import { isNil } from 'es-toolkit'

import type { SceneNode, SharedStyleKind, SharedStyleType } from '@pairdraw/scene-graph'
import {
  SHARED_STYLE_FIELDS,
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
    canCreateStyle: (kind: SharedStyleKind) => {
      const layers = [...ctx.state.selectedIds]
        .map((id) => ctx.graph.getNode(id))
        .filter((node): node is SceneNode => node !== undefined)
      return styleSource(layers, kind) !== undefined
    }
  }
}
