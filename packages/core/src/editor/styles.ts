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

/**
 * Turns what the selected layers show into one shared style and binds every layer that supports
 * it, as one undo step. The style takes the first layer's own fields, so binding changes nothing
 * the person can see; a name may carry `/` groups.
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
  const first = layers.at(0)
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
      if (layer.type === 'CANVAS') continue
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
      createStyleFromSelection(ctx, nodes, kind, name)
  }
}
