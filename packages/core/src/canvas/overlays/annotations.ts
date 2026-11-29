import type { Canvas } from 'canvaskit-wasm'

import type {
  AnnotationCategoryColor,
  AnnotationMeasurementSide,
  SceneGraph
} from '@pairdraw/scene-graph'
import { getAxisAlignedWorldBounds } from '@pairdraw/scene-graph/coordinate'
import type { Rect, Vector } from '@pairdraw/scene-graph/primitives'

import type { RenderOverlays, SkiaRenderer } from '#core/canvas/renderer'

const CATEGORY_COLORS: Record<AnnotationCategoryColor, [number, number, number]> = {
  yellow: [0.96, 0.78, 0.2],
  orange: [0.95, 0.55, 0.2],
  red: [0.9, 0.3, 0.3],
  pink: [0.9, 0.45, 0.7],
  violet: [0.6, 0.45, 0.9],
  blue: [0.3, 0.55, 0.9],
  teal: [0.2, 0.7, 0.65],
  green: [0.35, 0.7, 0.35]
}

/** The square dot an annotated layer shows, in screen pixels, at the layer's top-left. */
export function annotationMarker(bounds: Rect, r: SkiaRenderer): Rect {
  const size = 8
  return {
    x: bounds.x * r.zoom + r.panX,
    y: bounds.y * r.zoom + r.panY,
    width: size,
    height: size
  }
}

/** The measured distance and the two endpoints of a measurement, in screen pixels. */
export function measurementLine(
  from: Rect,
  to: Rect,
  side: AnnotationMeasurementSide,
  toSameSide: boolean,
  r: SkiaRenderer
): { start: Vector; end: Vector; distance: number } {
  const towards = toSameSide ? side : oppositeSide(side)
  return {
    start: anchor(from, side, r),
    end: anchor(to, towards, r),
    distance: Math.round(
      side === 'LEFT' || side === 'RIGHT' ? Math.abs(to.x - from.x) : Math.abs(to.y - from.y)
    )
  }
}

function anchor(bounds: Rect, side: AnnotationMeasurementSide, r: SkiaRenderer): Vector {
  let x = bounds.x + bounds.width / 2
  if (side === 'LEFT') x = bounds.x
  if (side === 'RIGHT') x = bounds.x + bounds.width
  let y = bounds.y + bounds.height / 2
  if (side === 'TOP') y = bounds.y
  if (side === 'BOTTOM') y = bounds.y + bounds.height
  return { x: x * r.zoom + r.panX, y: y * r.zoom + r.panY }
}

function oppositeSide(side: AnnotationMeasurementSide): AnnotationMeasurementSide {
  if (side === 'TOP') return 'BOTTOM'
  if (side === 'BOTTOM') return 'TOP'
  if (side === 'LEFT') return 'RIGHT'
  return 'LEFT'
}

/** Draws the annotation dots and measurement lines Figma's View › Annotations shows. */
export function drawAnnotationOverlays(
  r: SkiaRenderer,
  canvas: Canvas,
  graph: SceneGraph,
  overlays: RenderOverlays
): void {
  if (!overlays.showAnnotations) return
  const annotated = [...graph.nodes.values()].filter(
    (node) => node.visible && node.annotations.length > 0
  )
  if (
    annotated.length === 0 &&
    ![...graph.nodes.values()].some((node) => node.measurements.length > 0)
  )
    return
  r.auxFill.setColor(r.ck.Color4f(0.96, 0.78, 0.2, 0.9))
  r.auxStroke.setStrokeWidth(1 / r.zoom)
  r.auxStroke.setColor(r.ck.Color4f(0.4, 0.4, 0.4, 0.9))
  for (const node of annotated) {
    const marker = annotationMarker(getAxisAlignedWorldBounds(node, graph), r)
    const color =
      CATEGORY_COLORS[categoryColorOf(node.annotations[0]?.categoryId, graph)] ??
      CATEGORY_COLORS.yellow
    r.auxFill.setColor(r.ck.Color4f(color[0], color[1], color[2], 0.9))
    canvas.drawRect(
      r.ck.LTRBRect(marker.x, marker.y, marker.x + marker.width, marker.y + marker.height),
      r.auxFill
    )
  }
  for (const node of graph.nodes.values()) {
    for (const measurement of node.measurements) {
      const fromNode = graph.getNode(measurement.fromNodeId)
      const toNode = graph.getNode(measurement.toNodeId)
      if (!fromNode || !toNode) continue
      const line = measurementLine(
        getAxisAlignedWorldBounds(fromNode, graph),
        getAxisAlignedWorldBounds(toNode, graph),
        measurement.fromNodeSide,
        measurement.toSameSide,
        r
      )
      canvas.drawLine(line.start.x, line.start.y, line.end.x, line.end.y, r.auxStroke)
    }
  }
}

function categoryColorOf(categoryId: string | null, graph: SceneGraph): AnnotationCategoryColor {
  return (categoryId && graph.annotationCategories.get(categoryId)?.color) || 'yellow'
}
