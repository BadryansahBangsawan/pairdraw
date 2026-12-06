import type { CanvasKit, Path } from 'canvaskit-wasm'

import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'

import type { SkiaRenderer } from '#core/canvas'
import { baseShapePath, makeBooleanOperationPath, strokeAreaPath } from '#core/canvas/boolean'

import { headlessRenderer } from './raster/headless'

/** A node's visible strokes as filled path data in its own box, and the rule that fills it. */
export interface StrokeOutlinePath {
  d: string
  /** Path operations that take an area out leave holes that only the even-odd rule keeps. */
  evenOdd: boolean
}

/** A node's visible strokes as a filled outline, or null when they cover nothing. */
export type StrokeOutlineResolver = (graph: SceneGraph, node: SceneNode) => StrokeOutlinePath | null

/** One resolver per renderer: a host's live one, or the offscreen renderer built for a CanvasKit. */
const resolvers = new WeakMap<SkiaRenderer, StrokeOutlineResolver>()
const pendingByCanvasKit = new WeakMap<CanvasKit, Promise<StrokeOutlineResolver>>()
let pending: Promise<StrokeOutlineResolver> | null = null

/** The shape a node's strokes follow: a boolean's result path, a line's own paint, or its outline. */
function strokeSource(renderer: SkiaRenderer, graph: SceneGraph, node: SceneNode): Path | null {
  if (node.type === 'BOOLEAN_OPERATION') return makeBooleanOperationPath(renderer, node, graph)
  return baseShapePath(renderer, node)
}

function resolverFor(renderer: SkiaRenderer): StrokeOutlineResolver {
  const cached = resolvers.get(renderer)
  if (cached) return cached
  const resolver: StrokeOutlineResolver = (graph, node) => {
    const source = strokeSource(renderer, graph, node)
    if (!source) return null
    try {
      // A line's source is already the area its stroke paints; every other layer strokes it.
      const area = node.type === 'LINE' ? source.copy() : strokeAreaPath(renderer, source, node)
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
  }
  resolvers.set(renderer, resolver)
  return resolver
}

/**
 * A resolver that turns a layer's visible strokes into filled path data through the same Skia
 * path operation the canvas draws, so an exported clip covers a stroke band instead of dropping
 * it. A host that already draws the document passes its CanvasKit and renderer, so the export
 * never loads a second CanvasKit; without them the offscreen renderer loads its own.
 */
export function strokeOutlineResolver(
  canvasKit?: CanvasKit,
  renderer?: SkiaRenderer
): Promise<StrokeOutlineResolver> {
  if (renderer) return Promise.resolve(resolverFor(renderer))
  if (canvasKit) {
    let forKit = pendingByCanvasKit.get(canvasKit)
    if (!forKit) {
      forKit = headlessRenderer(canvasKit).then(({ renderer }) => resolverFor(renderer))
      pendingByCanvasKit.set(canvasKit, forKit)
    }
    return forKit
  }
  pending ??= headlessRenderer().then(({ renderer }) => resolverFor(renderer))
  return pending
}

function hasDrawnStroke(node: SceneNode): boolean {
  return node.strokes.some((stroke) => stroke.visible && stroke.weight > 0 && stroke.opacity > 0)
}

function subtreeHasDrawnStroke(graph: SceneGraph, node: SceneNode): boolean {
  if (hasDrawnStroke(node)) return true
  return graph.getChildren(node.id).some((child) => subtreeHasDrawnStroke(graph, child))
}

/** Whether an export has a visible vector mask whose clip path would drop a stroke band. */
export function needsStrokeOutlines(graph: SceneGraph): boolean {
  return [...graph.getAllNodes()].some(
    (node) =>
      node.visible &&
      node.isMask &&
      node.maskType === 'VECTOR' &&
      node.opacity > 0 &&
      subtreeHasDrawnStroke(graph, node)
  )
}
