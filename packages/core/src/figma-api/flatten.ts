import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { copyFills } from '@pairdraw/scene-graph/copy'

import type { SkiaRenderer } from '#core/canvas'
import { canContainFlattenableChildren, canMakeBooleanSourceNode } from '#core/canvas/boolean'
import { flattenLayerToVectorProps, flattenNodesToVectorProps } from '#core/canvas/flatten'

/** Without a renderer there are no outlines to merge: the first layer's box stands in. */
function flattenPlaceholder(graph: SceneGraph, nodes: SceneNode[], parentId: string): SceneNode {
  const first = nodes[0]
  return graph.createNode('VECTOR', parentId, {
    name: 'Flatten',
    x: first.x,
    y: first.y,
    width: first.width,
    height: first.height,
    fills: copyFills(first.fills)
  })
}

/** The vector `flatten` makes from `nodes` in `parentId`, before the sources are removed. */
export function flattenSceneNodes(
  graph: SceneGraph,
  renderer: SkiaRenderer | null,
  nodes: SceneNode[],
  parentId: string
): SceneNode {
  if (!renderer) return flattenPlaceholder(graph, nodes, parentId)
  if (nodes.some((node) => !canMakeBooleanSourceNode(node, graph))) {
    throw new Error('Cannot flatten unsupported node type')
  }
  // One non-container layer keeps its appearance here too, so the plugin API and Flatten agree.
  const vectorProps =
    nodes.length === 1 && !canContainFlattenableChildren(nodes[0])
      ? flattenLayerToVectorProps(renderer, graph, nodes[0])
      : flattenNodesToVectorProps(renderer, graph, nodes)
  if (!vectorProps) throw new Error('Cannot flatten empty node path')
  return graph.createNode('VECTOR', parentId, vectorProps)
}
