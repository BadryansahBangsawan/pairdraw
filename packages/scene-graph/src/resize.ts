import {
  copyDerivedGlyphs,
  copyGeometryPaths,
  copyStroke,
  copyStrokes,
  scaleGeometryPaths
} from './copy'
import { enforcedAspectRatio } from './layout/aspect-ratio'
import type { Rect } from './primitives'
import { followsPath } from './text/path'
import type { ConstraintType, DerivedTextGlyph, SceneNode, Stroke, VectorNetwork } from './types'
import { cloneVectorNetwork } from './vector-network'

/**
 * Drag-start state a live resize re-scales from. Path text needs more than the
 * layout rect: its OUTSIDE stroke silhouettes and glyph outlines are baked
 * geometry that must scale with the node, and textPathBox is the layout box the
 * glyphs were reflowed against.
 */
export type ResizeSnapshot = Pick<
  SceneNode,
  | 'type'
  | 'x'
  | 'y'
  | 'width'
  | 'height'
  | 'flipX'
  | 'flipY'
  | 'vectorNetwork'
  | 'fillGeometry'
  | 'strokeGeometry'
  | 'derivedTextGlyphs'
  | 'strokes'
  | 'textPathData'
  | 'textPathBox'
>

interface ResizeGraph {
  getNode(id: string): SceneNode | undefined
}

const CONSTRAINT_CONTAINER_TYPES = new Set([
  'FRAME',
  'COMPONENT',
  'COMPONENT_SET',
  'INSTANCE',
  'GROUP',
  'BOOLEAN_OPERATION'
])

type AxisPlacement = { position: number; size: number; flipped?: boolean }

/** A child's box after its parent resizes, and the axes on which it turned over. */
export type ConstrainedRect = Rect & { flipsX?: boolean; flipsY?: boolean }

/**
 * Where a constraint places a child on one axis when its parent goes from `parentBefore` to
 * `parentAfter`, as Figma does: Right and Left & right move or grow it by the change in the
 * parent's size rounded to whole pixels, Center by the change in its rounded half, and Scale by
 * the exact ratio. The child's own box is never rounded, so a resize to the same size changes
 * nothing. Left & right that would leave no size keeps the axis as it was; past zero, the child
 * turns over and its box runs back from the edge it was pinned to, as the layer is mirrored in
 * Figma. `scaleStep` snaps a scaled position to that fraction of a pixel.
 */
function constrainedAxis(
  position: number,
  size: number,
  parentBefore: number,
  parentAfter: number,
  constraint: ConstraintType,
  scaleStep = 0,
  allowFlips = true
): AxisPlacement {
  const delta = Math.round(parentAfter) - Math.round(parentBefore)
  if (constraint === 'MAX') return { position: position + delta, size }
  if (constraint === 'CENTER') {
    return { position: position + Math.round(parentAfter / 2) - Math.round(parentBefore / 2), size }
  }
  if (constraint === 'STRETCH') {
    const stretched = size + delta
    if (!allowFlips) return { position, size: Math.abs(stretched) }
    if (stretched === 0) return { position, size }
    if (stretched > 0) return { position, size: stretched }
    return { position: position + stretched, size: -stretched, flipped: true }
  }
  if (constraint === 'SCALE' && parentBefore > 0) {
    const scale = parentAfter / parentBefore
    const scaled = position * scale
    return {
      position: scaleStep > 0 ? Math.round(scaled / scaleStep) * scaleStep : scaled,
      size: size * scale
    }
  }
  return { position, size }
}

const FLEXIBLE_CONSTRAINTS: ReadonlySet<ConstraintType> = new Set(['STRETCH', 'SCALE'])

/** The axis at `size`, keeping the edge or centre its constraint pins where it was placed. */
function resizedInPlace(
  placed: AxisPlacement,
  size: number,
  constraint: ConstraintType
): AxisPlacement {
  if (constraint === 'MAX') return { position: placed.position + placed.size - size, size }
  if (constraint === 'CENTER') return { position: placed.position + (placed.size - size) / 2, size }
  return { position: placed.position, size }
}

/** Keep a placed box's constrained edges or center when its content determines its size. */
export function resizedChildRect(
  placed: Rect,
  size: Pick<Rect, 'width' | 'height'>,
  horizontal: ConstraintType,
  vertical: ConstraintType
): Rect {
  const x = resizedInPlace({ position: placed.x, size: placed.width }, size.width, horizontal)
  const y = resizedInPlace({ position: placed.y, size: placed.height }, size.height, vertical)
  return { x: x.position, y: y.position, width: x.size, height: y.size }
}

/**
 * A locked aspect ratio holds when exactly one axis follows the parent, as in Figma: that axis
 * sizes the other. With both axes following the parent, or neither, the ratio gives way.
 */
function keepLockedRatio(
  x: AxisPlacement,
  y: AxisPlacement,
  horizontal: ConstraintType,
  vertical: ConstraintType,
  aspectRatio: number | null
): { x: AxisPlacement; y: AxisPlacement } {
  const flexibleX = FLEXIBLE_CONSTRAINTS.has(horizontal)
  if (aspectRatio === null || flexibleX === FLEXIBLE_CONSTRAINTS.has(vertical)) return { x, y }
  return flexibleX
    ? { x, y: resizedInPlace(y, x.size / aspectRatio, vertical) }
    : { x: resizedInPlace(x, y.size * aspectRatio, horizontal), y }
}

/** The limits a layer's own size fields put on an automatic resize. */
export interface ConstraintLimits {
  minWidth?: number | null
  maxWidth?: number | null
  minHeight?: number | null
  maxHeight?: number | null
}

type ChildRectPlacer = (
  child: Rect,
  parentBefore: Pick<Rect, 'width' | 'height'>,
  parentAfter: Pick<Rect, 'width' | 'height'>,
  horizontal: ConstraintType,
  vertical: ConstraintType,
  aspectRatio?: number | null,
  limits?: ConstraintLimits
) => ConstrainedRect

/** A placed axis stopped at the layer's own min or max, its constraint's edge kept in place. */
function limitedAxis(
  placed: AxisPlacement,
  constraint: ConstraintType,
  min: number | null | undefined,
  max: number | null | undefined
): AxisPlacement {
  const size = Math.min(max ?? Infinity, Math.max(min ?? -Infinity, placed.size))
  if (size === placed.size) return placed
  const limited = resizedInPlace(placed, size, constraint)
  return placed.flipped ? { ...limited, flipped: true } : limited
}

/** Places a child by its constraints, snapping a scaled position to `scaleStep` when it is set. */
function childRectPlacer(scaleStep: number, allowFlips = true): ChildRectPlacer {
  return (
    child,
    parentBefore,
    parentAfter,
    horizontal,
    vertical,
    aspectRatio = null,
    limits = {}
  ) => {
    const { x, y } = keepLockedRatio(
      constrainedAxis(
        child.x,
        child.width,
        parentBefore.width,
        parentAfter.width,
        horizontal,
        scaleStep,
        allowFlips
      ),
      constrainedAxis(
        child.y,
        child.height,
        parentBefore.height,
        parentAfter.height,
        vertical,
        scaleStep,
        allowFlips
      ),
      horizontal,
      vertical,
      aspectRatio
    )
    const limitedX = limitedAxis(x, horizontal, limits.minWidth, limits.maxWidth)
    const limitedY = limitedAxis(y, vertical, limits.minHeight, limits.maxHeight)
    const rect: ConstrainedRect = {
      x: limitedX.position,
      y: limitedY.position,
      width: limitedX.size,
      height: limitedY.size
    }
    if (limitedX.flipped) rect.flipsX = true
    if (limitedY.flipped) rect.flipsY = true
    return rect
  }
}

/**
 * A child's box after its parent is resized, by a handle or `resize()`, keeping a locked aspect
 * ratio as Figma does.
 */
export const constrainedChildRect = childRectPlacer(0)

/**
 * Where a child goes when layout resizes its parent, as Figma places a layer that ignores auto
 * layout when its Hug frame grows (measured on desktop 126): as `constrainedChildRect`, except
 * that a scaled position lands on 1/128 of a pixel.
 */
export const layoutConstrainedChildRect = childRectPlacer(1 / 128, false)

export function scaledChildRect(
  child: Rect,
  parentBefore: Pick<Rect, 'width' | 'height'>,
  parentAfter: Pick<Rect, 'width' | 'height'>
): Rect {
  return constrainedChildRect(child, parentBefore, parentAfter, 'SCALE', 'SCALE')
}

export function scaleVectorNetworkForResize(
  vectorNetwork: VectorNetwork | null,
  originalWidth: number,
  originalHeight: number,
  width: number,
  height: number
): VectorNetwork | null {
  if (!vectorNetwork || (originalWidth <= 0 && originalHeight <= 0)) return null

  // A flat side, as a straight line's, has nothing to scale along it.
  const scaleX = originalWidth > 0 ? width / originalWidth : 1
  const scaleY = originalHeight > 0 ? height / originalHeight : 1
  if (scaleX === 1 && scaleY === 1) return null

  return {
    vertices: vectorNetwork.vertices.map((vertex) => ({
      ...vertex,
      x: vertex.x * scaleX,
      y: vertex.y * scaleY
    })),
    segments: vectorNetwork.segments.map((segment) => ({
      ...segment,
      tangentStart: {
        x: segment.tangentStart.x * scaleX,
        y: segment.tangentStart.y * scaleY
      },
      tangentEnd: {
        x: segment.tangentEnd.x * scaleX,
        y: segment.tangentEnd.y * scaleY
      }
    })),
    regions: vectorNetwork.regions
  }
}

/** Snapshot one node's resize-relevant state (rect + geometry that must scale with it). */
export function createResizeSnapshot(node: SceneNode): ResizeSnapshot {
  return {
    type: node.type,
    x: node.x,
    y: node.y,
    width: node.width,
    height: node.height,
    flipX: node.flipX,
    flipY: node.flipY,
    vectorNetwork: node.vectorNetwork ? cloneVectorNetwork(node.vectorNetwork) : null,
    fillGeometry: copyGeometryPaths(node.fillGeometry),
    strokeGeometry: copyGeometryPaths(node.strokeGeometry),
    derivedTextGlyphs: copyDerivedGlyphs(node.derivedTextGlyphs),
    strokes: copyStrokes(node.strokes),
    textPathData: node.textPathData ? structuredClone(node.textPathData) : null,
    textPathBox: node.textPathBox ? { ...node.textPathBox } : null
  }
}

function scaleDerivedGlyphs(
  glyphs: DerivedTextGlyph[] | null,
  sx: number,
  sy: number
): DerivedTextGlyph[] | null {
  if (!glyphs?.length) return glyphs
  return glyphs.map((g) => ({
    ...g,
    x: g.x * sx,
    y: g.y * sy,
    scaleX: (g.scaleX ?? 1) * sx,
    scaleY: (g.scaleY ?? 1) * sy,
    commandsBlob: new Uint8Array(g.commandsBlob)
  }))
}

function hasPath(orig: Pick<ResizeSnapshot, 'vectorNetwork'>): boolean {
  return (orig.vectorNetwork?.segments.length ?? 0) > 0
}

function scaleStrokes(strokes: Stroke[], sx: number, sy: number): Stroke[] {
  if (strokes.length === 0) return strokes
  // Weight is a scalar; average scale is the usual 2D → 1D compromise.
  const weightScale = (Math.abs(sx) + Math.abs(sy)) / 2
  return strokes.map((s) => ({ ...copyStroke(s), weight: s.weight * weightScale }))
}

/**
 * All geometry that must track a width/height change. Historically only
 * vectorNetwork + fillGeometry were updated — path-text strokeGeometry and
 * glyphs stayed at the pre-resize size, so shrinking a sticker made the white
 * OUTSIDE outlines look massively thick (DomeSticker resize bug).
 */
export function scaledGeometryChanges(
  orig: Pick<
    ResizeSnapshot,
    | 'type'
    | 'vectorNetwork'
    | 'fillGeometry'
    | 'strokeGeometry'
    | 'derivedTextGlyphs'
    | 'strokes'
    | 'textPathData'
    | 'textPathBox'
  >,
  origWidth: number,
  origHeight: number,
  width: number,
  height: number
): Partial<SceneNode> {
  if (origWidth <= 0 || origHeight <= 0) return {}
  const sx = width / origWidth
  const sy = height / origHeight
  if (sx === 1 && sy === 1) return {}

  const changes: Partial<SceneNode> = {}
  const resizedVN = scaleVectorNetworkForResize(
    orig.vectorNetwork,
    origWidth,
    origHeight,
    width,
    height
  )
  if (resizedVN) changes.vectorNetwork = resizedVN

  if (orig.fillGeometry.length > 0) {
    changes.fillGeometry = scaleGeometryPaths(orig.fillGeometry, sx, sy)
  }
  // A stroke keeps its weight through a resize, as in Figma, so a saved stroke outline goes where
  // the stroke can be drawn again at its weight: from a path, or from a shape's own outline.
  // Text and a vector with only its outline keep scaling the outline, which is all they have.
  const outlineOnly = orig.type === 'TEXT' || (orig.type === 'VECTOR' && !hasPath(orig))
  if (orig.strokeGeometry.length > 0) {
    changes.strokeGeometry = outlineOnly ? scaleGeometryPaths(orig.strokeGeometry, sx, sy) : []
  }
  Object.assign(changes, scaledPathTextChanges(orig, sx, sy))
  // Glyphs scaled as a picture take their strokes along; any other stroke keeps its weight, as
  // Figma reports it, even where only a scaled outline can draw it.
  if (orig.strokes.length > 0 && followsPath(orig)) {
    changes.strokes = scaleStrokes(orig.strokes, sx, sy)
  }
  return changes
}

/**
 * The saved outlines a size change invalidates on a layer drawn from its live box: its fill
 * outline follows the box, and its saved stroke outline goes, so the stroke is drawn again at its
 * weight through the live shape. A vector and text draw from outlines of their own, which scaling
 * keeps. Without this, a layer that came from a `.fig` with frame outlines keeps drawing the old
 * box after layout, the Plugin API or an instance sync resizes it.
 */
export function shapeGeometryChanges(
  node: SceneNode,
  width: number,
  height: number
): Pick<Partial<SceneNode>, 'fillGeometry' | 'strokeGeometry'> {
  if (node.type === 'VECTOR' || node.type === 'TEXT') return {}
  if (node.fillGeometry.length === 0 && node.strokeGeometry.length === 0) return {}
  // A box with no extent has no outline to scale from; the live shape draws both again.
  if (node.width <= 0 || node.height <= 0) return { fillGeometry: [], strokeGeometry: [] }
  const changes = scaledGeometryChanges(
    createResizeSnapshot(node),
    node.width,
    node.height,
    width,
    height
  )
  const geometry: Pick<Partial<SceneNode>, 'fillGeometry' | 'strokeGeometry'> = {}
  if (changes.fillGeometry) geometry.fillGeometry = changes.fillGeometry
  if (changes.strokeGeometry) geometry.strokeGeometry = changes.strokeGeometry
  return geometry
}

type PathTextFields = Pick<SceneNode, 'derivedTextGlyphs' | 'textPathData' | 'textPathBox'>

/** The baked glyphs and layout box of path text, scaled with the layer; nothing for other text. */
export function scaledPathTextChanges(
  orig: PathTextFields,
  sx: number,
  sy: number
): Pick<Partial<SceneNode>, 'derivedTextGlyphs' | 'textPathBox'> {
  if (!followsPath(orig)) return {}
  const changes: Pick<Partial<SceneNode>, 'derivedTextGlyphs' | 'textPathBox'> = {
    derivedTextGlyphs: scaleDerivedGlyphs(orig.derivedTextGlyphs, sx, sy)
  }
  // Keep the layout/selection box in sync with the scaled glyphs. reflow
  // overrides this when it applies; this covers the fallback where reflow
  // returns null (no path data) so the box doesn't carry a stale size.
  if (orig.textPathBox) {
    changes.textPathBox = {
      x: orig.textPathBox.x * sx,
      y: orig.textPathBox.y * sy,
      width: orig.textPathBox.width * sx,
      height: orig.textPathBox.height * sy
    }
  }
  return changes
}

export function collectResizeDescendants(
  graph: ResizeGraph,
  rootId: string
): Map<string, ResizeSnapshot> | null {
  const root = graph.getNode(rootId)
  if (!root || !CONSTRAINT_CONTAINER_TYPES.has(root.type)) return null
  const snapshots = new Map<string, ResizeSnapshot>()

  const collect = (parentId: string) => {
    const parent = graph.getNode(parentId)
    if (!parent) return
    for (const childId of parent.childIds) {
      const child = graph.getNode(childId)
      if (!child) continue
      snapshots.set(childId, createResizeSnapshot(child))
      collect(childId)
    }
  }

  collect(rootId)
  return snapshots.size > 0 ? snapshots : null
}

/**
 * The flips a child takes when its constraints place it from `from`, written only where they
 * differ from the ones it has now, so a drag that crosses back undoes its own turn.
 */
export function flipChanges(
  from: Pick<SceneNode, 'flipX' | 'flipY'>,
  current: Pick<SceneNode, 'flipX' | 'flipY'>,
  flipsX = false,
  flipsY = false
): Partial<Pick<SceneNode, 'flipX' | 'flipY'>> {
  const changes: Partial<Pick<SceneNode, 'flipX' | 'flipY'>> = {}
  const flipX = from.flipX !== flipsX
  const flipY = from.flipY !== flipsY
  if (flipX !== current.flipX) changes.flipX = flipX
  if (flipY !== current.flipY) changes.flipY = flipY
  return changes
}

export function computeConstrainedResizeChanges(
  graph: ResizeGraph,
  rootId: string,
  rootBefore: Pick<Rect, 'width' | 'height'>,
  rootAfter: Pick<Rect, 'width' | 'height'>,
  originals: ReadonlyMap<string, ResizeSnapshot>
): Map<string, Partial<SceneNode>> {
  const changes = new Map<string, Partial<SceneNode>>()

  const compute = (
    parentId: string,
    parentBefore: Pick<Rect, 'width' | 'height'>,
    parentAfter: Pick<Rect, 'width' | 'height'>
  ) => {
    const parent = graph.getNode(parentId)
    if (!parent) return
    const scalesChildren = parent.type === 'GROUP' || parent.type === 'BOOLEAN_OPERATION'
    for (const childId of parent.childIds) {
      const original = originals.get(childId)
      const child = graph.getNode(childId)
      if (!original || !child) continue
      const isInFlow = parent.layoutMode !== 'NONE' && child.layoutPositioning !== 'ABSOLUTE'
      if (isInFlow) {
        compute(childId, original, child)
        continue
      }
      const rect: ConstrainedRect = scalesChildren
        ? scaledChildRect(original, parentBefore, parentAfter)
        : constrainedChildRect(
            original,
            parentBefore,
            parentAfter,
            child.horizontalConstraint,
            child.verticalConstraint,
            enforcedAspectRatio(child),
            child
          )
      const { flipsX, flipsY, ...box } = rect
      const childChanges: Partial<SceneNode> = {
        ...box,
        ...flipChanges(original, child, flipsX, flipsY),
        ...scaledGeometryChanges(original, original.width, original.height, box.width, box.height)
      }
      changes.set(childId, childChanges)
      // The final pass sees layout containers after Yoga has resolved HUG/FILL sizing.
      compute(childId, original, child.layoutMode === 'NONE' ? box : child)
    }
  }

  compute(rootId, rootBefore, rootAfter)
  return changes
}
