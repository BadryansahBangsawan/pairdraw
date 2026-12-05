import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import TransformMatrix, { type Mat3 } from '@pairdraw/scene-graph/matrix'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import { computeContentBounds, selectionRenderGraph } from '#core/io/formats/raster/render'

import { clampRot, round2 } from './style'
import type { PPTXRasterizeOptions } from './types'

const MIN_SIZE_IN = 0.01
const MATRIX_EPSILON = 1e-6

export interface PPTXGeometryContext {
  graph: SceneGraph
  pxPerInch: number
  toSlideSpace: Mat3
  offsetX: number
  offsetY: number
}

export interface SlideBox {
  x: number
  y: number
  w: number
  h: number
  rotate: number
  flipH: boolean
}

interface NodeTransform {
  matrix: Mat3
  scaleX: number
  scaleY: number
  mirrored: boolean
  radians: number
}

export function inch(ctx: PPTXGeometryContext, px: number): number {
  return px / ctx.pxPerInch
}

/** px → pt. 1in = 96px (scene units) = 72pt. */
export function pt(ctx: PPTXGeometryContext, px: number): number {
  return (px * 72) / ctx.pxPerInch
}

export function nodeBox(ctx: PPTXGeometryContext, node: SceneNode): SlideBox {
  const transform = getNodeTransform(ctx, node)
  const [centerX, centerY] = TransformMatrix.mapPoints(transform.matrix, [
    node.width / 2,
    node.height / 2
  ])
  const w = Math.max(inch(ctx, node.width * transform.scaleX), MIN_SIZE_IN)
  const h = Math.max(inch(ctx, node.height * transform.scaleY), MIN_SIZE_IN)
  return {
    x: ctx.offsetX + inch(ctx, centerX) - w / 2,
    y: ctx.offsetY + inch(ctx, centerY) - h / 2,
    w,
    h,
    rotate: clampRot(round2((transform.radians * 180) / Math.PI)),
    flipH: transform.mirrored
  }
}

/**
 * Slide placement for a rasterized fallback image. `renderNodesToImage` renders
 * the node's world-space visual bounds (already rotated and flipped with its
 * ancestors, and padded for strokes, shadows, and descendants), so the picture
 * measures the node the same way and maps those world bounds through
 * `ctx.toSlideSpace` without re-applying the node's own rotation or flip.
 */
export function visualBox(
  ctx: PPTXGeometryContext,
  node: SceneNode,
  options?: PPTXRasterizeOptions
): SlideBox {
  const prepared = selectionRenderGraph(ctx.graph, [node.id])
  const measured = prepared?.graph.getNode(node.id)
  // A paint-only render draws the node without its children, so they add nothing to its box.
  if (measured && options?.paintOnly) measured.childIds = []
  const bounds = prepared ? computeContentBounds(prepared.graph, [node.id]) : null
  if (!bounds) return nodeBox(ctx, node)

  const transform = decomposeTransform(ctx.toSlideSpace)
  const [centerX, centerY] = TransformMatrix.mapPoints(transform.matrix, [
    (bounds.minX + bounds.maxX) / 2,
    (bounds.minY + bounds.maxY) / 2
  ])
  const w = Math.max(inch(ctx, (bounds.maxX - bounds.minX) * transform.scaleX), MIN_SIZE_IN)
  const h = Math.max(inch(ctx, (bounds.maxY - bounds.minY) * transform.scaleY), MIN_SIZE_IN)
  const rotate = clampRot(round2((transform.radians * 180) / Math.PI))
  return {
    x: ctx.offsetX + inch(ctx, centerX) - w / 2,
    y: ctx.offsetY + inch(ctx, centerY) - h / 2,
    w,
    h,
    rotate: rotate === 0 ? 0 : rotate,
    flipH: transform.mirrored
  }
}

export function hasUnsupportedTransform(ctx: PPTXGeometryContext, node: SceneNode): boolean {
  const { matrix, scaleX, scaleY } = getNodeTransform(ctx, node)
  if (scaleX <= MATRIX_EPSILON || scaleY <= MATRIX_EPSILON) return true
  if (
    Math.abs(matrix[6]) > MATRIX_EPSILON ||
    Math.abs(matrix[7]) > MATRIX_EPSILON ||
    Math.abs(matrix[8] - 1) > MATRIX_EPSILON
  ) {
    return true
  }
  const basisDot = matrix[0] * matrix[1] + matrix[3] * matrix[4]
  return Math.abs(basisDot) > MATRIX_EPSILON * scaleX * scaleY
}

export function transformNodeVector(
  ctx: PPTXGeometryContext,
  node: SceneNode,
  vector: Vector
): Vector {
  const { matrix } = getNodeTransform(ctx, node)
  return {
    x: inch(ctx, matrix[0] * vector.x + matrix[1] * vector.y),
    y: inch(ctx, matrix[3] * vector.x + matrix[4] * vector.y)
  }
}

export function nodeScale(ctx: PPTXGeometryContext, node: SceneNode): Vector {
  const { scaleX, scaleY } = getNodeTransform(ctx, node)
  return { x: scaleX, y: scaleY }
}

function getNodeTransform(ctx: PPTXGeometryContext, node: SceneNode): NodeTransform {
  return decomposeTransform(
    TransformMatrix.multiply(ctx.toSlideSpace, getWorldMatrix(node, ctx.graph))
  )
}

function decomposeTransform(matrix: Mat3): NodeTransform {
  const scaleX = Math.hypot(matrix[0], matrix[3])
  const scaleY = Math.hypot(matrix[1], matrix[4])
  const mirrored = matrix[0] * matrix[4] - matrix[1] * matrix[3] < 0
  const radians = mirrored ? Math.atan2(-matrix[3], matrix[4]) : Math.atan2(matrix[3], matrix[0])
  return { matrix, scaleX, scaleY, mirrored, radians }
}
