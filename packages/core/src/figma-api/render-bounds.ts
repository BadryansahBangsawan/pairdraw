import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { clipPolygon } from '@pairdraw/scene-graph/clipping'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import {
  geometryBlobBounds,
  strokeOverflow,
  unionVisualBounds,
  type VisualBounds
} from '@pairdraw/scene-graph/geometry'
import Matrix from '@pairdraw/scene-graph/matrix'
import type { Rect, Vector } from '@pairdraw/scene-graph/primitives'
import { textLinesReach } from '@pairdraw/scene-graph/text'

const INTRINSIC_CONTAINER_TYPES = new Set([
  'FRAME',
  'COMPONENT',
  'COMPONENT_SET',
  'INSTANCE',
  'SECTION'
])

const CLIPPING_CONTAINER_TYPES = new Set(['FRAME', 'COMPONENT', 'COMPONENT_SET', 'INSTANCE'])

const MIN_CLIPPED_AREA = 1e-9

interface UnclippedBounds {
  visual: VisualBounds
  polygon?: Vector[]
}

function aabbFromVectors(points: Vector[]): VisualBounds {
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  for (const point of points) {
    minX = Math.min(minX, point.x)
    minY = Math.min(minY, point.y)
    maxX = Math.max(maxX, point.x)
    maxY = Math.max(maxY, point.y)
  }
  return { minX, minY, maxX, maxY }
}

function polygonArea(points: Vector[]): number {
  let area = 0
  for (let i = 0; i < points.length; i++) {
    const a = points[i]
    const b = points[(i + 1) % points.length]
    area += a.x * b.y - b.x * a.y
  }
  return Math.abs(area) * 0.5
}

function transformedCorners(
  node: SceneNode,
  graph: SceneGraph,
  x: number,
  y: number,
  width: number,
  height: number
): Vector[] {
  const mapped = Matrix.mapPoints(getWorldMatrix(node, graph), [
    x,
    y,
    x + width,
    y,
    x + width,
    y + height,
    x,
    y + height
  ])
  return [
    { x: mapped[0], y: mapped[1] },
    { x: mapped[2], y: mapped[3] },
    { x: mapped[4], y: mapped[5] },
    { x: mapped[6], y: mapped[7] }
  ]
}

function transformedRect(
  node: SceneNode,
  graph: SceneGraph,
  x: number,
  y: number,
  width: number,
  height: number
): VisualBounds {
  return aabbFromVectors(transformedCorners(node, graph, x, y, width, height))
}

function hasRenderableGeometry(node: SceneNode): boolean {
  if (INTRINSIC_CONTAINER_TYPES.has(node.type)) return true
  if (node.type === 'GROUP') return false
  if (node.type === 'TEXT') return node.text.length > 0 && node.fills.some((fill) => fill.visible)
  // A vector without a path draws nothing, whatever its paints.
  if (
    node.type === 'VECTOR' &&
    !node.vectorNetwork?.vertices.length &&
    node.fillGeometry.length === 0 &&
    node.strokeGeometry.length === 0
  ) {
    return false
  }
  if (node.fills.some((fill) => fill.visible) || node.strokes.some((stroke) => stroke.visible)) {
    return true
  }
  return node.fillGeometry.length > 0 || node.strokeGeometry.length > 0
}

function translatedBounds(
  bounds: VisualBounds,
  offset: Vector,
  overflow: number
): VisualBounds | null {
  const minX = bounds.minX + offset.x - overflow
  const minY = bounds.minY + offset.y - overflow
  const maxX = bounds.maxX + offset.x + overflow
  const maxY = bounds.maxY + offset.y + overflow
  if (minX >= maxX || minY >= maxY) return null
  return { minX, minY, maxX, maxY }
}

function dropShadowBounds(
  base: VisualBounds,
  offset: Vector,
  radius: number,
  spread: number
): VisualBounds | null {
  const spreadBox = translatedBounds(base, offset, spread)
  if (!spreadBox) return null
  return translatedBounds(spreadBox, { x: 0, y: 0 }, radius * 3)
}

function applyEffects(
  bounds: VisualBounds,
  base: VisualBounds,
  effects: SceneNode['effects']
): { bounds: VisualBounds; applied: boolean } {
  let result = bounds
  let applied = false
  for (const effect of effects) {
    if (!effect.visible) continue
    if (effect.type === 'DROP_SHADOW') {
      const shadow = dropShadowBounds(base, effect.offset, effect.radius, effect.spread)
      if (shadow) {
        result = unionVisualBounds(result, shadow) ?? result
        applied = true
      }
    } else if (effect.type === 'LAYER_BLUR' || effect.type === 'FOREGROUND_BLUR') {
      const blurred = translatedBounds(result, { x: 0, y: 0 }, effect.radius + effect.spread)
      if (blurred) {
        result = blurred
        applied = true
      }
    }
  }
  return { bounds: result, applied }
}

function shouldIncludeChildren(node: SceneNode): boolean {
  if (node.type === 'GROUP' || node.type === 'SECTION') return true
  return CLIPPING_CONTAINER_TYPES.has(node.type) && !node.clipsContent
}

function childrenRenderBounds(node: SceneNode, graph: SceneGraph): VisualBounds | null {
  let bounds: VisualBounds | null = null
  for (const childId of node.childIds) {
    const child = graph.getNode(childId)
    if (!child) continue
    const childBounds = unclippedRenderBounds(child, graph)
    if (!childBounds) continue
    bounds = unionVisualBounds(bounds, childBounds.visual)
  }
  return bounds
}

function ownRenderBounds(node: SceneNode, graph: SceneGraph): UnclippedBounds | null {
  if (!hasRenderableGeometry(node)) return null

  // Text lines past a fixed-size box draw, and cast their shadow, as in Figma.
  const linesReach = textLinesReach(node)
  let base = transformedRect(
    node,
    graph,
    0,
    linesReach.minY,
    node.width,
    linesReach.maxY - linesReach.minY
  )
  const stroke = strokeOverflow(node.strokes, node.strokeCap, node.vectorNetwork, node)
  const strokeCorners = transformedCorners(
    node,
    graph,
    -stroke,
    -stroke,
    node.width + stroke * 2,
    node.height + stroke * 2
  )
  let bounds = aabbFromVectors(strokeCorners)
  let exactPolygon: Vector[] | undefined = strokeCorners

  const localGeometry = geometryBlobBounds([...node.fillGeometry, ...node.strokeGeometry])
  if (localGeometry) {
    bounds =
      unionVisualBounds(
        bounds,
        transformedRect(
          node,
          graph,
          localGeometry.x,
          localGeometry.y,
          localGeometry.width,
          localGeometry.height
        )
      ) ?? bounds
    exactPolygon = undefined
  }

  if (linesReach.minY < 0 || linesReach.maxY > node.height) {
    bounds = unionVisualBounds(bounds, base) ?? bounds
    exactPolygon = undefined
  }

  if (shouldIncludeChildren(node)) {
    const childBounds = childrenRenderBounds(node, graph)
    if (childBounds) {
      bounds = unionVisualBounds(bounds, childBounds) ?? bounds
      base = unionVisualBounds(base, childBounds) ?? base
      exactPolygon = undefined
    }
  }

  const withEffects = applyEffects(bounds, base, node.effects)
  if (withEffects.applied) {
    exactPolygon = undefined
  }
  return { visual: withEffects.bounds, polygon: exactPolygon }
}

function groupRenderBounds(node: SceneNode, graph: SceneGraph): UnclippedBounds | null {
  const childBounds = childrenRenderBounds(node, graph)
  if (!childBounds) return null
  const withEffects = applyEffects(childBounds, childBounds, node.effects)
  return { visual: withEffects.bounds }
}

function unclippedRenderBounds(node: SceneNode, graph: SceneGraph): UnclippedBounds | null {
  if (!node.visible || node.opacity <= 0) return null
  return node.type === 'GROUP' ? groupRenderBounds(node, graph) : ownRenderBounds(node, graph)
}

function effectiveClips(node: SceneNode, graph: SceneGraph): Vector[][] | null {
  const clips: Vector[][] = []
  let current: SceneNode | undefined = node
  while (current) {
    if (!current.visible || current.opacity <= 0) return null
    if (
      current.id !== node.id &&
      current.clipsContent &&
      CLIPPING_CONTAINER_TYPES.has(current.type)
    ) {
      if (current.width <= 0 || current.height <= 0) return null
      clips.push(transformedCorners(current, graph, 0, 0, current.width, current.height))
    }
    current = current.parentId ? graph.getNode(current.parentId) : undefined
  }
  return clips
}

function clipToAncestors(unclipped: UnclippedBounds, clips: Vector[][]): VisualBounds | null {
  if (clips.length === 0) return unclipped.visual

  let polygon: Vector[] | null = unclipped.polygon ?? [
    { x: unclipped.visual.minX, y: unclipped.visual.minY },
    { x: unclipped.visual.maxX, y: unclipped.visual.minY },
    { x: unclipped.visual.maxX, y: unclipped.visual.maxY },
    { x: unclipped.visual.minX, y: unclipped.visual.maxY }
  ]
  for (const clip of clips) {
    polygon = clipPolygon(polygon, clip)
    if (!polygon || polygon.length < 3) return null
  }
  if (polygonArea(polygon) <= MIN_CLIPPED_AREA) return null
  return aabbFromVectors(polygon)
}

/** Return Figma-compatible rendered bounds, or null when the node paints no visible pixels. */
export function computeAbsoluteRenderBounds(graph: SceneGraph, node: SceneNode): Rect | null {
  const clips = effectiveClips(node, graph)
  if (clips === null) return null

  const unclipped = unclippedRenderBounds(node, graph)
  if (!unclipped) return null

  const clipped = clipToAncestors(unclipped, clips)
  if (!clipped || clipped.maxX <= clipped.minX || clipped.maxY <= clipped.minY) return null
  return {
    x: clipped.minX,
    y: clipped.minY,
    width: clipped.maxX - clipped.minX,
    height: clipped.maxY - clipped.minY
  }
}
