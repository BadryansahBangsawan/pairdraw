import type { SceneNode } from '@pairdraw/scene-graph'

import { canMakeBooleanSourceNode } from '#core/canvas/boolean'
import { flattenNodesToVectorProps } from '#core/canvas/flatten'
import { restoreSubtree, snapshotSubtree } from '#core/editor/history/subtree'
import type { EditorContext } from '#core/editor/types'

import { selectedNodesInSharedParent } from './selection'

type VectorPropsFactory = typeof flattenNodesToVectorProps

type FlattenOptions = {
  label?: string
  canFlattenNode?: (node: SceneNode) => boolean
  vectorPropsFactory?: VectorPropsFactory
}

/** A boolean can flatten when every visible operand it draws can; unsupported operands (text, an
 * unresolved image fill) refuse the whole command instead of dropping them from the outline. */
function booleanFlattens(node: SceneNode, graph: SceneGraph): boolean {
  if (node.type !== 'BOOLEAN_OPERATION') return canMakeBooleanSourceNode(node, graph)
  return node.childIds.every((childId) => {
    const child = graph.getNode(childId)
    return !child || !child.visible || booleanFlattens(child, graph)
  })
}

export function flattenSelected(
  ctx: EditorContext,
  selectedNodes: SceneNode[],
  options: FlattenOptions = {}
) {
  const label = options.label ?? 'Flatten'
  const canFlattenNode =
    options.canFlattenNode ?? ((node: SceneNode) => booleanFlattens(node, ctx.graph))
  const vectorPropsFactory = options.vectorPropsFactory ?? flattenNodesToVectorProps
  const renderer = ctx.getRenderer()
  if (!renderer) return null

  const selection = selectedNodesInSharedParent(ctx, selectedNodes)
  if (!selection) return null
  const { topLevel, parentId, parent } = selection
  if (topLevel.some((node) => !canFlattenNode(node))) return null

  const childIds = topLevel.map((node) => node.id)
  const childSnapshots = childIds.map((id) => ({ id, subtree: snapshotSubtree(ctx.graph, id) }))
  const prevSelection = new Set(ctx.state.selectedIds)
  const firstIndex = Math.min(...childIds.map((id) => parent.childIds.indexOf(id)))
  const vectorProps = vectorPropsFactory(renderer, ctx.graph, topLevel)
  if (!vectorProps) return null

  const vector = ctx.graph.createNode('VECTOR', parentId, {
    ...vectorProps,
    name: label,
    strokes: []
  })
  const vectorSnapshot = structuredClone(vector)
  ctx.graph.insertChildAt(vector.id, parentId, firstIndex)
  for (const id of childIds) ctx.graph.deleteNode(id)
  ctx.setSelectedIds(new Set([vector.id]))

  ctx.undo.push({
    label,
    forward: () => {
      const restored = ctx.graph.createNode('VECTOR', parentId, vectorSnapshot)
      ctx.graph.insertChildAt(restored.id, parentId, firstIndex)
      for (const id of childIds) ctx.graph.deleteNode(id)
      ctx.setSelectedIds(new Set([restored.id]))
    },
    inverse: () => {
      ctx.graph.deleteNode(vector.id)
      for (let i = 0; i < childSnapshots.length; i++) {
        const { id, subtree } = childSnapshots[i]
        const root = subtree.get(id)
        if (!root) continue
        restoreSubtree(ctx.graph, root, parentId, subtree)
        ctx.graph.insertChildAt(id, parentId, firstIndex + i)
      }
      ctx.setSelectedIds(prevSelection)
    }
  })

  return vector.id
}
