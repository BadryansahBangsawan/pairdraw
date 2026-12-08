import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { getAxisAlignedBoundsInParent } from '@pairdraw/scene-graph/coordinate'
import { applyGraphTransfer, prepareGraphTransfer } from '@pairdraw/scene-graph/transfer'

import type { FigmaAPI } from '#core/figma-api'
import { computeLayout, layoutAuthoredNodes } from '#core/layout'
import { spaceBesideContent } from '#core/tools/read/space'

export interface ImportPosition {
  x?: number
  y?: number
}

export type PlacedLayer = Pick<SceneNode, 'id' | 'name' | 'type'>

export interface PlacedLayers {
  ids: string[]
  layers: PlacedLayer[]
  x: number
  y: number
  width: number
  height: number
}

/** The graph and parent an import places into, before the parent is checked. */
export function insertionParent(figma: FigmaAPI, requestedId: string | undefined) {
  const graph = figma.graph
  return { graph, parentId: requestedId ?? figma.currentPage.id }
}

/**
 * Copies a source graph's roots into `graph` under `parentId`, beside the parent's content when
 * no position is given, and lays the new layers out. Returns null when the source draws nothing.
 * `afterTransfer` runs after the copy and before layout, for callers that bind tokens.
 */
export function placeGraphLayers(
  graph: SceneGraph,
  parentId: string,
  source: SceneGraph,
  position: ImportPosition,
  afterTransfer?: (ids: string[]) => void,
  laidOut = false
): PlacedLayers | null {
  const page = source.getPages().at(0)
  const roots = page ? page.childIds.flatMap((id) => source.getNode(id) ?? []) : []
  if (!page || roots.length === 0) return null
  const bounds = getAxisAlignedBoundsInParent(roots, page.id, source)
  let topLeft = { x: position.x ?? 0, y: position.y ?? 0 }
  if (position.x === undefined || position.y === undefined) {
    const beside = spaceBesideContent(graph, parentId, bounds)
    topLeft = { x: position.x ?? beside.x, y: position.y ?? beside.y }
  }
  const plan = prepareGraphTransfer({
    source,
    rootIds: roots.map((root) => root.id),
    dependencyPageIds: [],
    target: graph,
    parentId
  })
  const rootIds = new Set(plan.rootIds)
  for (const node of plan.nodes) {
    if (!rootIds.has(node.id)) continue
    node.props.x = (node.props.x ?? 0) - bounds.x + topLeft.x
    node.props.y = (node.props.y ?? 0) - bounds.y + topLeft.y
  }
  applyGraphTransfer(graph, plan)
  afterTransfer?.(plan.rootIds)
  if (laidOut && !afterTransfer) {
    // `source` was already laid out before transfer; only auto-layout ancestors of `parentId`
    // need reflowing so a large HTML import does not pay for a second full-tree Yoga pass.
    let ancestorId: string | null = parentId
    while (ancestorId) {
      const ancestor = graph.getNode(ancestorId)
      if (!ancestor) break
      if (ancestor.layoutMode !== 'NONE') computeLayout(graph, ancestor.id)
      ancestorId = ancestor.parentId
    }
  } else {
    layoutAuthoredNodes(graph, plan.rootIds)
  }
  const layers = plan.rootIds.flatMap((id) => {
    const node = graph.getNode(id)
    return node ? [{ id: node.id, name: node.name, type: node.type }] : []
  })
  return {
    ids: layers.map((layer) => layer.id),
    layers,
    x: topLeft.x,
    y: topLeft.y,
    width: bounds.width,
    height: bounds.height
  }
}
