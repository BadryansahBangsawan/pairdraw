// Where a point lies against a layer's box and a mask's outline, in the layer's own coordinates.
import { getWorldMatrix } from '../coordinate'
import { geometryBlobPolylines, polygonVertices } from '../geometry'
import type { SceneGraph } from '../graph'
import Matrix from '../matrix'
import type { Vector } from '../primitives'
import type { SceneNode } from '../types'

/**
 * How far from a zero-width or zero-height layer, in canvas units, a point still lands on it, so
 * a flat line or an empty box stays clickable; matches a connector line's slop (`connectors/hit.ts`).
 */
const DEGENERATE_AXIS_SLOP = 4

function hasTransformedAncestor(
  node: SceneNode,
  graph: SceneGraph,
  cache: Map<string, boolean>
): boolean {
  const cached = cache.get(node.id)
  if (cached !== undefined) return cached
  const parent = node.parentId ? graph.getNode(node.parentId) : undefined
  const transformed =
    node.rotation !== 0 ||
    node.flipX ||
    node.flipY ||
    (parent ? hasTransformedAncestor(parent, graph, cache) : false)
  cache.set(node.id, transformed)
  return transformed
}

/**
 * Where the point lies in the node's own coordinates: its offset from the position when nothing
 * above it is turned, else through the inverse world matrix. Null when that cannot be inverted.
 */
export function localPoint(
  px: number,
  py: number,
  node: SceneNode,
  graph: SceneGraph,
  transformCache: Map<string, boolean>
): Vector | null {
  if (!hasTransformedAncestor(node, graph, transformCache)) {
    const absolute = graph.getAbsolutePosition(node.id)
    return { x: px - absolute.x, y: py - absolute.y }
  }
  const inv = Matrix.invert(getWorldMatrix(node, graph))
  if (!inv) return null
  const [x, y] = Matrix.mapPoints(inv, [px, py])
  return { x, y }
}

/** Whether the point lies in the node's box, grown by `pad` canvas units on every side. */
export function containsPoint(
  px: number,
  py: number,
  node: SceneNode,
  graph: SceneGraph,
  transformCache: Map<string, boolean>,
  pad = 0
): boolean {
  const local = localPoint(px, py, node, graph, transformCache)
  if (!local) return false
  const padX = node.width > 0 ? pad : Math.max(pad, DEGENERATE_AXIS_SLOP)
  const padY = node.height > 0 ? pad : Math.max(pad, DEGENERATE_AXIS_SLOP)
  return (
    local.x >= -padX &&
    local.x <= node.width + padX &&
    local.y >= -padY &&
    local.y <= node.height + padY
  )
}

function maskCornerRadii(mask: SceneNode): [number, number, number, number] {
  if (mask.independentCorners) {
    return [
      Math.max(0, mask.topLeftRadius),
      Math.max(0, mask.topRightRadius),
      Math.max(0, mask.bottomRightRadius),
      Math.max(0, mask.bottomLeftRadius)
    ]
  }
  const r = Math.max(0, mask.cornerRadius)
  return [r, r, r, r]
}

function hasCornerRadius(mask: SceneNode): boolean {
  if (mask.independentCorners) {
    return (
      mask.topLeftRadius > 0 ||
      mask.topRightRadius > 0 ||
      mask.bottomRightRadius > 0 ||
      mask.bottomLeftRadius > 0
    )
  }
  return mask.cornerRadius > 0
}

function scaleCornerRadii(
  width: number,
  height: number,
  radii: readonly [number, number, number, number]
): [number, number, number, number] {
  const [tl, tr, br, bl] = radii
  const scale = Math.min(
    1,
    tl + tr > width ? width / (tl + tr) : 1,
    bl + br > width ? width / (bl + br) : 1,
    tl + bl > height ? height / (tl + bl) : 1,
    tr + br > height ? height / (tr + br) : 1
  )
  return [tl * scale, tr * scale, br * scale, bl * scale]
}

/** Whether a rounded rectangle of `width` × `height` with per-corner radii holds the point. */
function roundedRectContains(
  point: Vector,
  width: number,
  height: number,
  radii: readonly [number, number, number, number]
): boolean {
  if (point.x < 0 || point.y < 0 || point.x > width || point.y > height) return false
  const [tl, tr, br, bl] = scaleCornerRadii(width, height, radii)
  if (tl > 0 && point.x < tl && point.y < tl) return Math.hypot(point.x - tl, point.y - tl) <= tl
  if (tr > 0 && point.x > width - tr && point.y < tr)
    return Math.hypot(point.x - (width - tr), point.y - tr) <= tr
  if (br > 0 && point.x > width - br && point.y > height - br)
    return Math.hypot(point.x - (width - br), point.y - (height - br)) <= br
  if (bl > 0 && point.x < bl && point.y > height - bl)
    return Math.hypot(point.x - bl, point.y - (height - bl)) <= bl
  return true
}

/** Whether the point is inside a closed polyline, by the even-odd rule. */
function insidePolyline(polyline: readonly Vector[], x: number, y: number): boolean {
  let inside = false
  for (let i = 0, j = polyline.length - 1; i < polyline.length; j = i++) {
    const a = polyline[i]
    const b = polyline[j]
    if (a.y > y === b.y > y) continue
    if (x < ((b.x - a.x) * (y - a.y)) / (b.y - a.y) + a.x) inside = !inside
  }
  return inside
}

/**
 * Whether a mask lets the point through, by the outline it draws: an ellipse's curve, a rounded
 * rectangle's corners, a polygon or star's vertices, or a vector's filled path. Other shapes clip
 * by their box.
 */
export function maskContainsPoint(
  px: number,
  py: number,
  mask: SceneNode,
  graph: SceneGraph,
  transformCache: Map<string, boolean>
): boolean {
  const isRoundedRect =
    (mask.type === 'RECTANGLE' || mask.type === 'ROUNDED_RECTANGLE') &&
    mask.width > 0 &&
    mask.height > 0 &&
    hasCornerRadius(mask)
  const isPolygon =
    (mask.type === 'POLYGON' || mask.type === 'STAR') && mask.width > 0 && mask.height > 0
  const outlined =
    (mask.type === 'ELLIPSE' && mask.width > 0 && mask.height > 0) ||
    isRoundedRect ||
    isPolygon ||
    (mask.type === 'VECTOR' && mask.fillGeometry.length > 0)
  if (!outlined) return containsPoint(px, py, mask, graph, transformCache)
  const local = localPoint(px, py, mask, graph, transformCache)
  if (!local) return false
  if (mask.type === 'ELLIPSE') {
    const rx = mask.width / 2
    const ry = mask.height / 2
    const dx = (local.x - rx) / rx
    const dy = (local.y - ry) / ry
    return dx * dx + dy * dy <= 1
  }
  if (isRoundedRect) {
    return roundedRectContains(local, mask.width, mask.height, maskCornerRadii(mask))
  }
  if (isPolygon) {
    return insidePolyline(polygonVertices(mask), local.x, local.y)
  }
  return geometryBlobPolylines(mask.fillGeometry).some((points) =>
    insidePolyline(points, local.x, local.y)
  )
}
