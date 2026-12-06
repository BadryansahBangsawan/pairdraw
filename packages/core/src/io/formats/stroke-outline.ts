import type { CanvasKit, Path } from 'canvaskit-wasm'

import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'

import type { SkiaRenderer } from '#core/canvas'
import { baseShapePath, makeBooleanOperationPath, strokeAreaPath } from '#core/canvas/boolean'

import { offscreenRendererResolver } from './offscreen-resolver'

/** A node's visible strokes as filled path data in its own box, and the rule that fills it. */
export interface StrokeOutlinePath {
  d: string
  /** Path operations that take an area out leave holes that only the even-odd rule keeps. */
  evenOdd: boolean
}

/** A node's visible strokes as a filled outline, or null when they cover nothing. */
export type StrokeOutlineResolver = (graph: SceneGraph, node: SceneNode) => StrokeOutlinePath | null

/** The shape a node's strokes follow: a boolean's result path or its own outline. */
function strokeSource(renderer: SkiaRenderer, graph: SceneGraph, node: SceneNode): Path | null {
  if (node.type === 'BOOLEAN_OPERATION') return makeBooleanOperationPath(renderer, node, graph)
  return baseShapePath(renderer, node)
}

/**
 * A resolver that turns a layer's visible strokes into filled path data through the same Skia
 * path operation the canvas draws, so an exported clip covers a stroke band instead of dropping
 * it. A host that already draws the document passes its CanvasKit and renderer, so the export
 * never loads a second CanvasKit; without them the offscreen renderer loads its own.
 */
export const strokeOutlineResolver: (
  canvasKit?: CanvasKit,
  renderer?: SkiaRenderer
) => Promise<StrokeOutlineResolver> = offscreenRendererResolver((renderer) => (graph, node) => {
  if (!hasDrawnStroke(node)) return null
  const source = strokeSource(renderer, graph, node)
  if (!source) return null
  try {
    // A line's source is already the area its stroke paints; every other layer strokes it.
    const area = node.type === 'LINE' ? source.copy() : strokeAreaPath(renderer, source, node, true)
    if (!area) return null
    try {
      if (area.isEmpty()) return null
      return { d: area.toSVGString(), evenOdd: area.getFillType().value === 1 }
    } finally {
      area.delete()
    }
  } finally {
    source.delete()
  }
})

function hasDrawnStroke(node: SceneNode): boolean {
  return node.strokes.some((stroke) => stroke.visible && stroke.weight > 0 && stroke.opacity > 0)
}

function subtreeHasDrawnStroke(graph: SceneGraph, node: SceneNode): boolean {
  if (hasDrawnStroke(node)) return true
  return graph.getChildren(node.id).some((child) => subtreeHasDrawnStroke(graph, child))
}

/** Whether a node or anything under it is a visible vector mask with a stroke band to keep. */
function subtreeNeedsStrokeOutline(graph: SceneGraph, node: SceneNode): boolean {
  if (
    node.visible &&
    node.isMask &&
    node.maskType === 'VECTOR' &&
    node.opacity > 0 &&
    subtreeHasDrawnStroke(graph, node)
  ) {
    return true
  }
  return graph.getChildren(node.id).some((child) => subtreeNeedsStrokeOutline(graph, child))
}

/** Whether exporting these layers has a visible vector mask whose clip path would drop a band. */
export function needsStrokeOutlines(graph: SceneGraph, nodeIds: readonly string[]): boolean {
  return nodeIds.some((id) => {
    const node = graph.getNode(id)
    return node ? subtreeNeedsStrokeOutline(graph, node) : false
  })
}
