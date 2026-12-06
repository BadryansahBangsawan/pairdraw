import type {
  ColorProfile,
  Fill,
  SceneGraph,
  SceneNode,
  Stroke,
  VectorNetwork
} from '@pairdraw/scene-graph'
import type { RenderColorSpace } from '@pairdraw/scene-graph/color'
import {
  getNodeLocalMatrix,
  getNodeRotationOrigin,
  getWorldMatrix,
  localTransformFromWorld
} from '@pairdraw/scene-graph/coordinate'
import type { VisualBounds } from '@pairdraw/scene-graph/geometry'
import Matrix, { type Mat3 } from '@pairdraw/scene-graph/matrix'

import { normalizeDashPattern } from '#core/canvas/strokes'
import { lineStrokePath } from '#core/canvas/strokes/line'
import { fittedDashPattern } from '#core/canvas/strokes/sides'
import { computeContentBounds, sliceRegion } from '#core/io/formats/raster'

import {
  nextDefId,
  formatSolidColor,
  resolveFill,
  solidFillOpacity,
  SVG_STROKE_CAP,
  SVG_STROKE_JOIN,
  SVG_BLEND_MODE
} from './defs'
import { createFilterDef } from './effects'
import {
  round,
  geometryBlobToSVGPath,
  makePolygonPoints,
  roundedPolygonPath,
  hasRadius,
  hasSmoothCorners,
  boxOutlinePath,
  arcPath,
  shapeWithTextOutlinePath
} from './paths'

export { geometryBlobToSVGPath, nodeOutlinePath, type OutlineNode } from './paths'

import { looseSegments, regionSVGPaths } from '@pairdraw/scene-graph/vector-network'

import type { BooleanPathResolver } from '#core/io/formats/boolean-path'
import type { StrokeOutlineResolver } from '#core/io/formats/stroke-outline'

import { arrowHeadElements, openPathElements, vectorArrowHeads } from './arrows'
import type { SVGExportContext, SVGFontAlias } from './defs'
import { svg, renderSVGNode } from './node'
import type { SVGNode } from './node'
import { alignedStroke, alignedStrokeElement, shapeWithTextDetailElements } from './strokes'
import { renderTextNode } from './text/export'
import type { SVGTextLayout } from './text/lines'

// --- Node rendering ---

/**
 * A vector network's paths: its regions as they are traced, and its open segments as the canvas
 * strokes them, rounded and pulled back under their heads.
 */
function networkElements(
  node: SceneNode,
  network: VectorNetwork,
  common: Record<string, string | number | undefined>
): SVGNode[] {
  const regions = regionSVGPaths(network).map((d) => svg('path', { d, ...common }))
  if (looseSegments(network).length === 0) return regions
  return [...regions, ...openPathElements(node, network, common, looseSegments)]
}

/** Paints one path's fill stack; a blended fill draws its stroke as a separate path. */
function vectorFillElements(
  attrs: Record<string, string | number | undefined>,
  visibleFills: Fill[],
  strokeAttrs: Record<string, string | number | undefined>,
  common: Record<string, string | number | undefined>,
  node: SceneNode,
  ctx: SVGExportContext
): SVGNode[] {
  const elements: SVGNode[] = []
  for (const [index, fill] of visibleFills.entries()) {
    const fillAttr = resolveFill(fill, node, ctx)
    if (!fillAttr) continue
    const style = paintBlendStyle(fill)
    const last = index === visibleFills.length - 1
    const splitStroke = style !== undefined && last && common.stroke !== 'none'
    const stroke = last && !splitStroke ? common.stroke : 'none'
    elements.push(
      svg('path', {
        ...attrs,
        fill: fillAttr,
        'fill-opacity': solidFillOpacity(fill, ctx.colorSpace),
        style,
        stroke
      })
    )
    if (splitStroke) {
      elements.push(
        svg('path', {
          d: attrs.d,
          'fill-rule': attrs['fill-rule'],
          fill: 'none',
          ...strokeAttrs
        })
      )
    }
  }
  return elements
}

function vectorShapeElements(
  node: SceneNode,
  common: Record<string, string | number | undefined>,
  strokeAttrs: Record<string, string | number | undefined>,
  ctx: SVGExportContext,
  fallbackFills?: Fill[]
): SVGNode[] {
  const elements: SVGNode[] = []
  if (node.fillGeometry.length > 0) {
    for (const geo of node.fillGeometry) {
      const d = geometryBlobToSVGPath(geo.commandsBlob)
      if (!d) continue
      const attrs = {
        d,
        'fill-rule': geo.windingRule === 'EVENODD' ? 'evenodd' : undefined,
        ...common
      }
      const pathFills = geo.fills?.length ? geo.fills : fallbackFills
      if (!pathFills) {
        elements.push(svg('path', attrs))
        continue
      }
      const visibleFills = pathFills.filter((fill) => fill.visible)
      if (visibleFills.length === 0) {
        elements.push(svg('path', { ...attrs, fill: 'none' }))
        continue
      }
      elements.push(...vectorFillElements(attrs, visibleFills, strokeAttrs, common, node, ctx))
    }
  } else if (node.vectorNetwork) {
    elements.push(...networkElements(node, node.vectorNetwork, common))
  }
  elements.push(...vectorStrokeTail(node, strokeAttrs))
  return withVectorFallback(elements, node, common)
}

/** The empty vector's fallback shape, after both paints have contributed their elements. */
function withVectorFallback(
  elements: SVGNode[],
  node: SceneNode,
  common: Record<string, string | number | undefined>
): SVGNode[] {
  return elements.length > 0
    ? elements
    : [svg('rect', { width: round(node.width), height: round(node.height), ...common })]
}

/** The stored stroke geometry and arrowheads both vector paints share after their outlines. */
function vectorStrokeTail(
  node: SceneNode,
  strokeAttrs: Record<string, string | number | undefined>
): SVGNode[] {
  const elements: SVGNode[] = []
  if (node.strokeGeometry.length > 0 && strokeAttrs.stroke && strokeAttrs.stroke !== 'none') {
    for (const geo of node.strokeGeometry) {
      const d = geometryBlobToSVGPath(geo.commandsBlob)
      if (d) {
        elements.push(
          svg('path', {
            d,
            fill: strokeAttrs.stroke,
            'fill-opacity': strokeAttrs['stroke-opacity'],
            stroke: 'none'
          })
        )
      }
    }
  }
  if (node.vectorNetwork) elements.push(...vectorArrowHeads(node, node.vectorNetwork, strokeAttrs))
  return elements
}

/** A vector layer's outlines as strokes alone, for a second stroke over the painted fills. */
function vectorStrokeElements(
  node: SceneNode,
  strokeAttrs: Record<string, string | number | undefined>
): SVGNode[] {
  const elements: SVGNode[] = []
  const common: Record<string, string | number | undefined> = { fill: 'none', ...strokeAttrs }
  if (node.fillGeometry.length > 0) {
    for (const geo of node.fillGeometry) {
      const d = geometryBlobToSVGPath(geo.commandsBlob)
      if (d) {
        elements.push(
          svg('path', {
            d,
            'fill-rule': geo.windingRule === 'EVENODD' ? 'evenodd' : undefined,
            ...common
          })
        )
      }
    }
  } else if (node.vectorNetwork) {
    elements.push(...networkElements(node, node.vectorNetwork, common))
  }
  elements.push(...vectorStrokeTail(node, strokeAttrs))
  return withVectorFallback(elements, node, common)
}

/** A line's dashes stretched along it as the canvas lays them, half a dash at each end. */
function lineDashAttrs(stroke: Stroke | undefined, length: number) {
  const fitted = fittedDashPattern(length, normalizeDashPattern(stroke?.dashPattern))
  if (!fitted) return {}
  return {
    'stroke-dasharray': fitted.intervals.map((size) => round(size)).join(' '),
    'stroke-dashoffset': round(fitted.offset)
  }
}

function nodeShapeElements(
  node: SceneNode,
  fillAttr: string | null,
  fillOpacity: number | undefined,
  strokeAttrs: Record<string, string | number | undefined>,
  ctx: SVGExportContext,
  stroke?: Stroke
): SVGNode[] {
  const common: Record<string, string | number | undefined> = {
    fill: fillAttr ?? 'none',
    'fill-opacity': fillOpacity,
    ...strokeAttrs
  }

  switch (node.type) {
    case 'ELLIPSE': {
      if (node.arcData) {
        return [svg('path', { d: arcPath(node), ...common })]
      }
      return [
        svg('ellipse', {
          cx: round(node.width / 2),
          cy: round(node.height / 2),
          rx: round(node.width / 2),
          ry: round(node.height / 2),
          ...common
        })
      ]
    }

    case 'LINE': {
      // Where the canvas strokes it: to one side of the line, with its caps inside its length.
      const lineStroke = stroke ?? node.strokes.find((item) => item.visible)
      const {
        network,
        from: start,
        to: end
      } = lineStrokePath(node, lineStroke?.weight ?? 0, lineStroke?.cap ?? node.strokeCap)
      return [
        svg('line', {
          x1: round(start.x),
          y1: round(start.y),
          x2: round(end.x),
          y2: round(end.y),
          fill: 'none',
          ...strokeAttrs,
          ...lineDashAttrs(lineStroke, Math.hypot(end.x - start.x, end.y - start.y))
        }),
        ...arrowHeadElements(node, network, lineStroke, strokeAttrs)
      ]
    }

    case 'STAR':
    case 'POLYGON':
      return node.cornerRadius > 0
        ? [svg('path', { d: roundedPolygonPath(node), ...common })]
        : [svg('polygon', { points: makePolygonPoints(node), ...common })]

    case 'VECTOR':
      return vectorShapeElements(node, common, strokeAttrs, ctx)

    case 'SHAPE_WITH_TEXT':
      return shapeWithTextElements(node, common, strokeAttrs, ctx)

    default:
      return [boxOutlineElement(node, common)]
  }
}

/**
 * A box layer's outline as one element: a rect, a rect with `rx`/`ry` for one radius, or the
 * shared box path for independent or smoothed corners, so fills and clips follow the same edge.
 */
function boxOutlineElement(
  node: SceneNode,
  attrs: Record<string, string | number | undefined>
): SVGNode {
  const width = round(node.width)
  const height = round(node.height)
  if (!hasRadius(node)) return svg('rect', { width, height, ...attrs })
  if (node.independentCorners || hasSmoothCorners(node)) {
    return svg('path', { d: boxOutlinePath(node), ...attrs })
  }
  // SVG clamps rx and ry to their own sides; the canvas keeps a too-large radius circular.
  const radius = round(Math.min(node.cornerRadius, node.width / 2, node.height / 2))
  return svg('rect', { width, height, rx: radius, ry: radius, ...attrs })
}

/**
 * A FigJam shape's outline, and its inner lines, such as a database's front rim, stroked as the
 * canvas strokes them: at the stroke's own weight, ending where the outline does.
 */
function shapeWithTextElements(
  node: SceneNode,
  common: Record<string, string | number | undefined>,
  strokeAttrs: Record<string, string | number | undefined>,
  ctx: SVGExportContext
): SVGNode[] {
  return [
    svg('path', { d: shapeWithTextOutlinePath(node), ...common }),
    ...shapeWithTextDetailElements(node, strokeAttrs, ctx)
  ]
}

// --- Main recursive renderer ---

function buildFlipTransform(node: SceneNode): string | undefined {
  if (!node.flipX && !node.flipY) return undefined
  const tx = node.flipX ? round(node.width) || 0 : 0
  const ty = node.flipY ? round(node.height) || 0 : 0
  return `translate(${tx}, ${ty}) scale(${node.flipX ? -1 : 1}, ${node.flipY ? -1 : 1})`
}

function buildRotateTransform(node: SceneNode): string | undefined {
  const rotation = round(node.rotation) || 0
  if (rotation === 0) return undefined
  const pivot = getNodeRotationOrigin(node)
  const px = round(pivot.x) || 0
  const py = round(pivot.y) || 0
  if (px === 0 && py === 0) return `rotate(${rotation})`
  if (node.flipX || node.flipY) {
    // svg2pdf wraps the accumulated matrix with the pivot instead of just rotate(), shifting
    // flipped+rotated layers by twice the pivot; expand the pivot around 1-arg rotate().
    return `translate(${px}, ${py}) rotate(${rotation}) translate(${-px}, ${-py})`
  }
  return `rotate(${rotation}, ${px}, ${py})`
}

function buildTransformAttr(node: SceneNode): string | undefined {
  const transforms: string[] = []
  const x = round(node.x) || 0
  const y = round(node.y) || 0
  if (x !== 0 || y !== 0) transforms.push(`translate(${x}, ${y})`)
  const flip = buildFlipTransform(node)
  if (flip) transforms.push(flip)
  const rotate = buildRotateTransform(node)
  if (rotate) transforms.push(rotate)
  return transforms.length > 0 ? transforms.join(' ') : undefined
}

function buildGroupAttrs(
  node: SceneNode,
  ctx: SVGExportContext
): { attrs: Record<string, string | number | undefined>; clipId?: string } {
  const attrs: Record<string, string | number | undefined> = {}

  const transform = buildTransformAttr(node)
  if (transform) attrs.transform = transform

  if (node.opacity < 1) attrs.opacity = round(node.opacity)

  const blend = SVG_BLEND_MODE[node.blendMode]
  if (blend && blend !== 'normal' && node.blendMode !== 'PASS_THROUGH') {
    attrs.style = `mix-blend-mode: ${blend}`
  }

  const filterDef = createFilterDef(node, ctx)
  if (filterDef) {
    ctx.defs.push(filterDef.node)
    attrs.filter = `url(#${filterDef.id})`
  }

  let clipId: string | undefined
  if (node.clipsContent && node.childIds.length > 0) {
    clipId = nextDefId(ctx, 'clip')
    ctx.defs.push(svg('clipPath', { id: clipId }, boxOutlineElement(node, {})))
  }

  return { attrs, clipId }
}

function buildSVGStrokeAttrs(
  stroke: Stroke,
  node: SceneNode,
  ctx: SVGExportContext
): Record<string, string | number | undefined> {
  const cap = stroke.cap ?? node.strokeCap
  const attrs: Record<string, string | number | undefined> = {
    // Opacity 1 keeps the color opaque. Display P3 must not also keep color alpha here, or a
    // viewer multiplies it by stroke-opacity; the canvas paints stroke.opacity alone.
    stroke:
      stroke.type === 'SOLID'
        ? formatSolidColor(stroke.color, 1, ctx.colorSpace, ctx.documentColorSpace)
        : (resolveFill(stroke, node, ctx) ??
          formatSolidColor(stroke.color, 1, ctx.colorSpace, ctx.documentColorSpace)),
    'stroke-width': round(stroke.weight)
  }
  if (stroke.opacity < 1) attrs['stroke-opacity'] = round(stroke.opacity)
  if (cap !== 'NONE') attrs['stroke-linecap'] = SVG_STROKE_CAP[cap] ?? 'butt'
  if (stroke.join && stroke.join !== 'MITER') {
    attrs['stroke-linejoin'] = SVG_STROKE_JOIN[stroke.join] ?? 'miter'
  }
  if (stroke.dashPattern && stroke.dashPattern.length > 0) {
    attrs['stroke-dasharray'] = stroke.dashPattern.map((n) => round(n)).join(' ')
  }
  return attrs
}

/** The blend CSS a paint adds, when the canvas would not composite it source-over. */
function paintBlendStyle(fill: Fill | undefined): string | undefined {
  const blend = fill?.blendMode ? SVG_BLEND_MODE[fill.blendMode] : undefined
  return blend && blend !== 'normal' ? `mix-blend-mode: ${blend}` : undefined
}

/** Adds a paint's blend mode to the elements that draw it. */
function withPaintBlend(elements: SVGNode[], fill: Fill | undefined): SVGNode[] {
  const style = paintBlendStyle(fill)
  if (style) for (const element of elements) element.attrs.style = style
  return elements
}

/**
 * Draws the fill and the stroke as separate elements when the fill blends, so the stroke keeps the
 * source-over canvas gives it instead of inheriting the fill's blend mode.
 */
function shapeWithPaint(
  node: SceneNode,
  fillAttr: string | null,
  fillOpacity: number | undefined,
  strokeAttrs: Record<string, string | number | undefined>,
  fill: Fill | undefined,
  ctx: SVGExportContext
): SVGNode[] {
  const blends = paintBlendStyle(fill) !== undefined
  if (!blends || !strokeAttrs.stroke) {
    return withPaintBlend(nodeShapeElements(node, fillAttr, fillOpacity, strokeAttrs, ctx), fill)
  }
  return [
    ...withPaintBlend(nodeShapeElements(node, fillAttr, fillOpacity, {}, ctx), fill),
    ...nodeShapeElements(node, null, undefined, strokeAttrs, ctx)
  ]
}

function hasPathLevelFills(node: SceneNode): boolean {
  return node.type === 'VECTOR' && node.fillGeometry.some((geometry) => geometry.fills?.length)
}

/** One stroke at its own weight over the fills: a centred one on the outline, an aligned one around it. */
function strokeElements(
  node: SceneNode,
  stroke: Stroke,
  strokeAttrs: Record<string, string | number | undefined>,
  ctx: SVGExportContext
): SVGNode[] {
  const aligned = hasPathLevelFills(node) ? null : alignedStroke(node, stroke)
  if (aligned) {
    return [
      ...alignedStrokeElement(node, aligned, strokeAttrs, ctx),
      ...(node.type === 'SHAPE_WITH_TEXT'
        ? shapeWithTextDetailElements(node, strokeAttrs, ctx)
        : [])
    ]
  }
  if (node.type === 'VECTOR') return vectorStrokeElements(node, strokeAttrs)
  return nodeShapeElements(node, null, undefined, strokeAttrs, ctx, stroke)
}

/**
 * The fills and the strokes over them. The first stroke joins the fill's own element as before;
 * every later visible stroke is drawn in layer order, without painting the fill again.
 */
function buildShapeChildren(
  node: SceneNode,
  visibleFills: Fill[],
  fillAttr: string | null,
  fillOpacity: number | undefined,
  strokeAttrs: Record<string, string | number | undefined>[],
  visibleStrokes: Stroke[],
  ctx: SVGExportContext
): SVGNode[] {
  if (visibleStrokes.length === 0) {
    return fillAndStrokeElements(node, visibleFills, fillAttr, fillOpacity, {}, 0, ctx)
  }
  const first = visibleStrokes[0]
  const firstAttrs = strokeAttrs[0]
  const elements = alignedStroke(node, first)
    ? // The fill goes as it is, and the stroke over it inside or outside the outline.
      [
        ...fillAndStrokeElements(node, visibleFills, fillAttr, fillOpacity, {}, 0, ctx),
        ...strokeElements(node, first, firstAttrs, ctx)
      ]
    : fillAndStrokeElements(
        node,
        visibleFills,
        fillAttr,
        fillOpacity,
        firstAttrs,
        visibleStrokes.length,
        ctx
      )
  for (let index = 1; index < visibleStrokes.length; index++) {
    elements.push(...strokeElements(node, visibleStrokes[index], strokeAttrs[index], ctx))
  }
  return elements
}

function fillAndStrokeElements(
  node: SceneNode,
  visibleFills: Fill[],
  fillAttr: string | null,
  fillOpacity: number | undefined,
  strokeAttrs: Record<string, string | number | undefined>,
  visibleStrokeCount: number,
  ctx: SVGExportContext
): SVGNode[] {
  if (hasPathLevelFills(node)) {
    return vectorShapeElements(
      node,
      { fill: fillAttr ?? 'none', 'fill-opacity': fillOpacity, ...strokeAttrs },
      strokeAttrs,
      ctx,
      visibleFills
    )
  }

  if (visibleFills.length > 1) {
    const elements: SVGNode[] = []
    for (const fill of visibleFills) {
      const ref = resolveFill(fill, node, ctx)
      if (ref) {
        elements.push(
          ...shapeWithPaint(
            node,
            ref,
            solidFillOpacity(fill, ctx.colorSpace),
            fill === visibleFills[visibleFills.length - 1] ? strokeAttrs : {},
            fill,
            ctx
          )
        )
      }
    }
    return elements
  }

  const hasFillOrStroke = fillAttr || visibleStrokeCount > 0
  if (hasFillOrStroke && !isGroupLike(node)) {
    return shapeWithPaint(
      node,
      fillAttr,
      fillOpacity,
      strokeAttrs,
      visibleFills.length === 1 ? visibleFills[0] : undefined,
      ctx
    )
  }

  return []
}

/** The paint CSS `color` sets, for a tinted icon path. */
const CURRENT_COLOR = 'currentColor'

/** A paint's SVG color and, for an sRGB solid, the `fill-opacity` beside it. */
function exportedFill(
  fill: Fill | undefined,
  node: SceneNode,
  ctx: SVGExportContext
): { color: string | null; opacity: number | undefined } {
  if (!fill) return { color: null, opacity: undefined }
  return {
    color: resolveFill(fill, node, ctx),
    opacity: solidFillOpacity(fill, ctx.colorSpace)
  }
}

interface ClipLayer {
  elements: SVGNode[]
  matrix: Mat3
}

function combineTransform(
  outer: string | undefined,
  inner: string | number | undefined
): string | undefined {
  if (outer === undefined || outer === '') {
    return inner === undefined || inner === '' ? undefined : String(inner)
  }
  if (inner === undefined || inner === '') return outer
  return `${outer} ${inner}`
}

function matrixAttr(matrix: Mat3): string | undefined {
  const [a, c, e, b, d, f] = matrix.map((v) => round(v, 6))
  if (a === 1 && b === 0 && c === 0 && d === 1 && e === 0 && f === 0) return undefined
  return `matrix(${a} ${b} ${c} ${d} ${e} ${f})`
}

function toClipPathElement(
  element: SVGNode,
  transform: string | undefined,
  clipPathId?: string
): SVGNode {
  const attrs: Record<string, string | number> = { ...element.attrs }
  const combined = combineTransform(transform, attrs.transform)
  if (combined !== undefined) attrs.transform = combined
  if (attrs['fill-rule'] === 'evenodd') attrs['clip-rule'] = 'evenodd'
  if (clipPathId !== undefined) attrs['clip-path'] = `url(#${clipPathId})`
  delete attrs.style
  return { ...element, attrs }
}

function resolveClipPathId(clips: readonly ClipLayer[], ctx: SVGExportContext): string | undefined {
  let currentClipId: string | undefined
  for (let i = 0; i < clips.length; i++) {
    const clip = clips[i]
    const inverse = Matrix.invert(clip.matrix)
    if (!inverse) continue
    const nextMatrix = i + 1 < clips.length ? clips[i + 1].matrix : Matrix.identity()
    const transform = matrixAttr(Matrix.multiply(nextMatrix, inverse))
    const id = nextDefId(ctx, 'clip')
    const children: SVGNode[] = []
    for (const el of clip.elements) children.push(toClipPathElement(el, transform, currentClipId))
    ctx.defs.push(svg('clipPath', { id, clipPathUnits: 'userSpaceOnUse' }, ...children))
    currentClipId = id
  }
  return currentClipId
}

function vectorMaskFillAttr(
  visibleFills: readonly Fill[],
  node: SceneNode,
  ctx: SVGExportContext
): { fillAttr: string | null; fillOpacity: number | undefined } {
  if (visibleFills.length === 0) return { fillAttr: null, fillOpacity: undefined }
  const solid = visibleFills.find((fill) => fill.type === 'SOLID')
  if (!solid) return { fillAttr: '#000000', fillOpacity: undefined }
  const fill = exportedFill(solid, node, ctx)
  return { fillAttr: fill.color ?? '#000000', fillOpacity: fill.opacity }
}

function vectorMaskFillGeometryPaths(
  node: SceneNode,
  visibleFills: readonly Fill[],
  hasVisibleStrokes: boolean,
  fillAttr: string | null
): SVGNode[] {
  const elements: SVGNode[] = []
  for (const geo of node.fillGeometry) {
    const d = geometryBlobToSVGPath(geo.commandsBlob)
    if (!d) continue
    const pathFills = geo.fills?.length ? geo.fills : visibleFills
    if (!hasVisibleStrokes && pathFills.every((f) => !f.visible)) continue
    elements.push(
      svg('path', {
        d,
        'fill-rule': geo.windingRule === 'EVENODD' ? 'evenodd' : undefined,
        fill: fillAttr ?? 'none'
      })
    )
  }
  return elements
}

function vectorMaskNetworkPaths(
  node: SceneNode,
  network: VectorNetwork,
  fillAttr: string | null,
  strokeAttrs: Record<string, string | number | undefined>,
  hasVisibleStrokes: boolean
): SVGNode[] {
  const elements: SVGNode[] = []
  for (const [index, d] of regionSVGPaths(network).entries()) {
    if (!d) continue
    elements.push(
      svg('path', {
        d,
        'fill-rule': network.regions[index]?.windingRule === 'EVENODD' ? 'evenodd' : undefined,
        fill: fillAttr ?? 'none'
      })
    )
  }
  if (hasVisibleStrokes && looseSegments(network).length > 0) {
    elements.push(
      ...openPathElements(node, network, { fill: 'none', ...strokeAttrs }, looseSegments)
    )
  }
  return elements
}

function vectorMaskForVectorNode(
  node: SceneNode,
  visibleFills: readonly Fill[],
  visibleStrokes: readonly Stroke[],
  fillAttr: string | null,
  allowFallback = true
): SVGNode[] {
  const hasVisibleStrokes = visibleStrokes.length > 0
  const strokeAttrs = hasVisibleStrokes
    ? { stroke: '#000000', 'stroke-width': round(visibleStrokes[0].weight) }
    : {}
  const drawFillGeometry = visibleFills.length > 0 || node.strokeGeometry.length === 0
  let elements: SVGNode[] = []

  if (drawFillGeometry && node.fillGeometry.length > 0) {
    elements = vectorMaskFillGeometryPaths(node, visibleFills, hasVisibleStrokes, fillAttr)
  } else if (drawFillGeometry && node.vectorNetwork) {
    elements = vectorMaskNetworkPaths(
      node,
      node.vectorNetwork,
      fillAttr,
      strokeAttrs,
      hasVisibleStrokes
    )
  }

  elements.push(...vectorStrokeTail(node, strokeAttrs))
  if (
    allowFallback &&
    elements.length === 0 &&
    node.fillGeometry.length === 0 &&
    !node.vectorNetwork
  ) {
    return withVectorFallback(elements, node, { fill: fillAttr ?? 'none' })
  }
  return elements
}

/** A mask's stored stroke band as filled paths; the canvas paints this geometry when a layer saves it. */
function storedStrokeGeometryPaths(node: SceneNode): SVGNode[] {
  const elements: SVGNode[] = []
  for (const geo of node.strokeGeometry) {
    const d = geometryBlobToSVGPath(geo.commandsBlob)
    if (!d) continue
    elements.push(
      svg('path', {
        d,
        'fill-rule': geo.windingRule === 'EVENODD' ? 'evenodd' : undefined,
        fill: '#000000'
      })
    )
  }
  return elements
}

/** A mask's stroke band as a filled path, because a clip path ignores the stroke it would paint. */
function strokeOutlineShapes(
  node: SceneNode,
  visibleStrokes: readonly Stroke[],
  ctx: SVGExportContext
): SVGNode[] {
  if (visibleStrokes.length === 0 || isGroupLike(node) || !ctx.strokeOutline) return []
  // A saved band is the geometry the canvas paints; the outline only stands in for a live shape.
  const stored = storedStrokeGeometryPaths(node)
  if (stored.length > 0) return stored
  const outline = ctx.strokeOutline(ctx.graph, node)
  return outline
    ? [
        svg('path', {
          d: outline.d,
          'fill-rule': outline.evenOdd ? 'evenodd' : undefined,
          fill: '#000000'
        })
      ]
    : []
}

function vectorMaskOwnShapes(node: SceneNode, ctx: SVGExportContext): SVGNode[] {
  const visibleFills = node.fills.filter((f) => f.visible)
  // A stroke that paints nothing contributes no band to the clip.
  const visibleStrokes = node.strokes.filter((s) => s.visible && s.weight > 0 && s.opacity > 0)
  if (visibleFills.length === 0 && visibleStrokes.length === 0) return []

  const { fillAttr, fillOpacity } = vectorMaskFillAttr(visibleFills, node, ctx)
  // The resolver paints the stroke band as a filled path, so the clip keeps only fill geometry:
  // a shape with no fill would otherwise add all of its area through its stroke-less outline.
  const strokeOutlined =
    visibleStrokes.length > 0 && !isGroupLike(node) && ctx.strokeOutline !== undefined
  let shapes: SVGNode[]

  if (visibleFills.length === 0 && strokeOutlined) {
    shapes = []
  } else if (node.type === 'TEXT') {
    shapes = [renderTextNode(node, fillAttr, ctx, fillOpacity)]
  } else if (
    node.type === 'BOOLEAN_OPERATION' &&
    node.fillGeometry.length === 0 &&
    ctx.booleanPath
  ) {
    const d = ctx.booleanPath(ctx.graph, node)
    shapes = d ? [svg('path', { d, 'fill-rule': 'evenodd', fill: fillAttr ?? 'none' })] : []
  } else if (isGroupLike(node)) {
    shapes = []
  } else if (node.type === 'VECTOR') {
    shapes = vectorMaskForVectorNode(
      node,
      visibleFills,
      strokeOutlined ? [] : visibleStrokes,
      fillAttr,
      !strokeOutlined
    )
  } else {
    const strokeAttrs =
      visibleStrokes.length > 0 && !strokeOutlined
        ? { stroke: '#000000', 'stroke-width': round(visibleStrokes[0].weight) }
        : {}
    shapes = nodeShapeElements(
      node,
      fillAttr,
      undefined,
      strokeAttrs,
      ctx,
      strokeOutlined ? undefined : visibleStrokes[0]
    )
  }

  return [...shapes, ...strokeOutlineShapes(node, visibleStrokes, ctx)]
}

function vectorMaskChildren(
  node: SceneNode,
  ctx: SVGExportContext,
  parentTransform: string | undefined,
  clips: readonly ClipLayer[]
): SVGNode[] {
  const elements: SVGNode[] = []
  let activeMasks: ClipLayer[] = []
  let afterMask = false
  let afterVectorMask = false

  for (const child of ctx.graph.getChildren(node.id)) {
    if (child.visible && child.isMask) {
      if (child.maskType === 'VECTOR') {
        const maskElements = vectorMaskElements(child, ctx)
        const last = activeMasks.at(-1)
        if (afterVectorMask && last) {
          // The canvas draws a run of masks into one layer, so their areas add up, and a clip
          // path unions the shapes of one clip. A nested clip per mask would intersect them.
          activeMasks = [
            ...activeMasks.slice(0, -1),
            { ...last, elements: [...last.elements, ...maskElements] }
          ]
        } else {
          const maskClip: ClipLayer = { elements: maskElements, matrix: Matrix.identity() }
          activeMasks = afterMask ? [...activeMasks, maskClip] : [maskClip]
        }
        afterVectorMask = true
      } else {
        afterVectorMask = false
      }
      afterMask = true
      continue
    }
    afterMask = false
    afterVectorMask = false
    const combinedClips = [...clips, ...activeMasks]
    const childMatrix = combinedClips.length > 0 ? getNodeLocalMatrix(child) : null
    const nextClips =
      childMatrix === null
        ? []
        : combinedClips.map((clip) => ({
            ...clip,
            matrix: Matrix.multiply(clip.matrix, childMatrix)
          }))
    elements.push(...vectorMaskElements(child, ctx, parentTransform, nextClips))
  }
  return elements
}

/**
 * Direct shape, path, or text elements for a `VECTOR` mask's `<clipPath>`, flattening any
 * container transforms onto the shapes themselves because `<clipPath>` does not allow `<g>`.
 */
function vectorMaskElements(
  node: SceneNode,
  ctx: SVGExportContext,
  parentTransform?: string,
  clips: readonly ClipLayer[] = []
): SVGNode[] {
  if (!node.visible || node.type === 'SLICE' || node.opacity <= 0) return []
  const transform = combineTransform(parentTransform, buildTransformAttr(node))
  const ownClipId = resolveClipPathId(clips, ctx)
  const own = vectorMaskOwnShapes(node, ctx).map((el) =>
    toClipPathElement(el, transform, ownClipId)
  )
  // A boolean's own result path stands for its operands; a stroke-only boolean has no fill, so
  // the operands' fills must not stand in for it and fill the hollow band solid.
  const ownsItsGeometry =
    node.type === 'BOOLEAN_OPERATION' &&
    node.fillGeometry.length === 0 &&
    (ctx.booleanPath !== undefined || node.fills.every((fill) => !fill.visible))
  if (ownsItsGeometry) return own
  const childClips =
    node.clipsContent && node.childIds.length > 0
      ? [...clips, { elements: [boxOutlineElement(node, {})], matrix: Matrix.identity() }]
      : clips
  return [...own, ...vectorMaskChildren(node, ctx, transform, childClips)]
}

/** A `<mask>` or `<clipPath>` definition, and the attribute a masked element names it by. */
interface MaskWire {
  attribute: 'mask' | 'clip-path'
  id: string
}

/**
 * A mask layer's definition: an alpha or luminance `<mask>`, or a `<clipPath>` for an outline
 * mask. The rendered layer carries its own position, opacity, and filters into the mask.
 */
function maskWire(mask: SceneNode, ctx: SVGExportContext): MaskWire {
  if (mask.maskType === 'VECTOR') {
    const id = nextDefId(ctx, 'clip')
    ctx.defs.push(
      svg('clipPath', { id, clipPathUnits: 'userSpaceOnUse' }, ...vectorMaskElements(mask, ctx))
    )
    return { attribute: 'clip-path', id }
  }
  const content = renderNode(mask, ctx)
  const id = nextDefId(ctx, 'mask')
  const attrs: Record<string, string | number | undefined> = {
    id,
    maskContentUnits: 'userSpaceOnUse'
  }
  if (mask.maskType === 'ALPHA') attrs['mask-type'] = 'alpha'
  ctx.defs.push(svg('mask', attrs, content ?? undefined))
  return { attribute: 'mask', id }
}

/**
 * The clips for a run of consecutive masks. The canvas draws every mask of a run into one layer,
 * so their areas add up: a run of vector masks is one `<clipPath>` holding all their shapes, whose
 * children a clip path unions. A run holding an alpha or luminance mask keeps a wire per mask,
 * as those cannot be folded into a clip path.
 */
function maskRunWires(masks: readonly SceneNode[], ctx: SVGExportContext): MaskWire[] {
  if (!masks.every((mask) => mask.maskType === 'VECTOR')) {
    return masks.map((mask) => maskWire(mask, ctx))
  }
  const id = nextDefId(ctx, 'clip')
  const shapes = masks.flatMap((mask) => vectorMaskElements(mask, ctx))
  ctx.defs.push(svg('clipPath', { id, clipPathUnits: 'userSpaceOnUse' }, ...shapes))
  return [{ attribute: 'clip-path', id }]
}

/**
 * The children as the canvas draws them: a run of visible masks masks the siblings that follow
 * it, until the next mask, and the mask layers themselves never draw on their own.
 */
function maskedChildNodes(childNodes: SceneNode[], ctx: SVGExportContext): SVGNode[] {
  const content: SVGNode[] = []
  let masks: MaskWire[] = []
  for (let index = 0; index < childNodes.length; index++) {
    const child = childNodes[index]
    if (child.visible && child.isMask) {
      const run = [child]
      while (index + 1 < childNodes.length) {
        const next = childNodes[index + 1]
        if (!next.visible || !next.isMask) break
        run.push(next)
        index++
      }
      masks = maskRunWires(run, ctx)
      continue
    }
    const rendered = renderNode(child, ctx)
    if (!rendered) continue
    let wrapped = rendered
    for (const wire of masks) wrapped = svg('g', { [wire.attribute]: `url(#${wire.id})` }, wrapped)
    content.push(wrapped)
  }
  return content
}

/** A boolean's live result path in the paints its fills and strokes give it. */
function booleanPathElements(
  node: SceneNode,
  d: string,
  visibleFills: Fill[],
  fillAttr: string | null,
  fillOpacity: number | undefined,
  strokeAttrs: Array<Record<string, string | number | undefined>>,
  visibleStrokes: Stroke[],
  ctx: SVGExportContext
): SVGNode[] {
  const common = { d, 'fill-rule': 'evenodd' as const }
  // A centred first stroke joins the fill element, as a shape's does; every later stroke, and
  // every inside or outside stroke, is drawn over the result outline on its own. An unset
  // alignment strokes the centred way, as `alignedStroke` treats it.
  const centered = (stroke: Stroke): boolean =>
    stroke.align !== 'INSIDE' && stroke.align !== 'OUTSIDE'
  const firstJoins = visibleStrokes.length > 0 && centered(visibleStrokes[0])
  const joined = firstJoins ? strokeAttrs[0] : {}
  const elements =
    visibleFills.length <= 1
      ? [
          svg('path', {
            ...common,
            fill: fillAttr ?? 'none',
            'fill-opacity': fillOpacity,
            ...joined
          })
        ]
      : visibleFills.map((fill, index) =>
          svg('path', {
            ...common,
            fill: resolveFill(fill, node, ctx) ?? 'none',
            'fill-opacity': solidFillOpacity(fill, ctx.colorSpace),
            ...(index === visibleFills.length - 1 ? joined : {})
          })
        )

  for (let index = firstJoins ? 1 : 0; index < visibleStrokes.length; index++) {
    const stroke = visibleStrokes[index]
    const attrs = strokeAttrs[index]
    elements.push(
      ...(centered(stroke)
        ? [svg('path', { d, fill: 'none', ...attrs })]
        : alignedStrokeElement(node, stroke, attrs, ctx, d))
    )
  }
  return elements
}

/** A boolean made in Pairdraw draws its computed result path instead of its operands. */
function renderBooleanNode(
  node: SceneNode,
  ctx: SVGExportContext,
  paint: {
    groupAttrs: Record<string, string | number | undefined>
    visibleFills: Fill[]
    fillAttr: string | null
    fillOpacity: number | undefined
    strokeAttrs: Array<Record<string, string | number | undefined>>
    visibleStrokes: Stroke[]
  }
): SVGNode | null {
  if (node.type !== 'BOOLEAN_OPERATION' || node.fillGeometry.length > 0 || !ctx.booleanPath) {
    return null
  }
  const d = ctx.booleanPath(ctx.graph, node)
  if (!d) return null
  return svg(
    'g',
    paint.groupAttrs,
    ...booleanPathElements(
      node,
      d,
      paint.visibleFills,
      paint.fillAttr,
      paint.fillOpacity,
      paint.strokeAttrs,
      paint.visibleStrokes,
      ctx
    )
  )
}

function renderNode(node: SceneNode, ctx: SVGExportContext): SVGNode | null {
  if (!node.visible || node.type === 'SLICE') return null

  const { attrs: groupAttrs, clipId } = buildGroupAttrs(node, ctx)

  if (node.type === 'TEXT') {
    const fill = exportedFill(
      node.fills.find((f) => f.visible),
      node,
      ctx
    )
    return svg('g', groupAttrs, renderTextNode(node, fill.color, ctx, fill.opacity))
  }

  const visibleFills = node.fills.filter((f) => f.visible)
  const visibleStrokes = node.strokes.filter((s) => s.visible)
  const tint = ctx.tint?.(node) ?? []
  const ownFill = visibleFills.length > 0 && !hasPathLevelFills(node) ? visibleFills[0] : undefined
  const fill = exportedFill(ownFill, node, ctx)
  const tintedFill = fill.color !== null && tint.includes('fill')
  const fillAttr = tintedFill ? CURRENT_COLOR : fill.color
  // `currentColor` has no alpha. Display P3 normally bakes solid opacity into the color, which a
  // tint throws away, so a tinted solid keeps `fill-opacity` in every color space.
  const fillOpacity = ownFill ? solidFillOpacity(ownFill, ctx.colorSpace, tintedFill) : fill.opacity
  const strokeAttrs = visibleStrokes.map((stroke) => {
    const attrs = buildSVGStrokeAttrs(stroke, node, ctx)
    return tint.includes('stroke') ? { ...attrs, stroke: CURRENT_COLOR } : attrs
  })

  const booleanDrawn = renderBooleanNode(node, ctx, {
    groupAttrs,
    visibleFills,
    fillAttr,
    fillOpacity,
    strokeAttrs,
    visibleStrokes
  })
  if (booleanDrawn) return booleanDrawn

  const children: (SVGNode | null)[] = buildShapeChildren(
    node,
    visibleFills,
    fillAttr,
    fillOpacity,
    strokeAttrs,
    visibleStrokes,
    ctx
  )

  const childContent = maskedChildNodes(ctx.graph.getChildren(node.id), ctx)

  if (clipId && childContent.length > 0) {
    children.push(svg('g', { 'clip-path': `url(#${clipId})` }, ...childContent))
  } else {
    children.push(...childContent)
  }

  const validChildren = children.filter((c): c is SVGNode => c !== null)

  if (validChildren.length === 0 && Object.keys(groupAttrs).length === 0) {
    return null
  }

  if (validChildren.length === 1 && Object.keys(groupAttrs).length === 0) {
    return validChildren[0]
  }

  return svg('g', groupAttrs, ...validChildren)
}

function isGroupLike(node: SceneNode): boolean {
  return node.type === 'GROUP'
}

// --- Public API ---

export interface SVGExportOptions {
  /** Include XML declaration (default: true) */
  xmlDeclaration?: boolean
  /** Target export color space (default: srgb) */
  colorSpace?: 'srgb' | 'display-p3'
  /** The document's color profile; colors stored in it convert into `colorSpace`. */
  documentColorSpace?: ColorProfile
  /**
   * Line breaks of text nodes as the editor laid them out, wraps included. Without them, only
   * explicit newlines start a new baseline, which renderers that do not wrap SVG text keep.
   */
  textLayout?: SVGTextLayout
  /**
   * A family to name a font face by instead of its own, such as the one a PDF embeds the face's
   * file under. Text in an aliased face is written in that family at normal weight and style.
   */
  fontAlias?: SVGFontAlias
  /**
   * The live result path of a boolean operation made in Pairdraw, which stores none. Left out,
   * such a boolean draws its box and its operands, as an archive-less reader sees it.
   */
  booleanPath?: BooleanPathResolver
  /**
   * A vector mask layer's stroke band as filled path data. Left out, a clip path keeps the fill
   * geometry only and drops the stroke.
   */
  strokeOutline?: StrokeOutlineResolver
}

function svgExportContext(graph: SceneGraph, options: SVGExportOptions): SVGExportContext {
  return {
    defs: [],
    defIdCounter: 0,
    graph,
    colorSpace: options.colorSpace ?? 'srgb',
    documentColorSpace: options.documentColorSpace ?? graph.documentColorSpace,
    textLayout: options.textLayout,
    fontAlias: options.fontAlias,
    booleanPath: options.booleanPath,
    strokeOutline: options.strokeOutline
  }
}

function placeNodeInViewport(
  node: SceneNode,
  graph: SceneGraph,
  minX: number,
  minY: number
): SceneNode {
  const placed = localTransformFromWorld(
    node,
    Matrix.multiply(Matrix.translated(-minX, -minY), getWorldMatrix(node, graph)),
    Matrix.identity()
  )
  if (!placed) return node
  const x = round(placed.x) || 0
  const y = round(placed.y) || 0
  const rotation = round(placed.rotation) || 0
  if (
    x === node.x &&
    y === node.y &&
    rotation === node.rotation &&
    placed.flipX === node.flipX &&
    placed.flipY === node.flipY
  ) {
    return node
  }
  return { ...node, x, y, rotation, flipX: placed.flipX, flipY: placed.flipY }
}

/** The slice's box, and the page content under it, clipped: a slice has no vector geometry of its own. */
export function renderRegionSVG(
  graph: SceneGraph,
  pageId: string,
  bounds: VisualBounds,
  options: SVGExportOptions = {}
): string | null {
  const page = graph.getNode(pageId)
  if (!page) return null
  const { minX, minY, maxX, maxY } = bounds
  const width = round(maxX - minX)
  const height = round(maxY - minY)
  if (width <= 0 || height <= 0) return null
  const ctx = svgExportContext(graph, options)
  const contentNodes: SVGNode[] = []
  for (const id of page.childIds) {
    const node = graph.getNode(id)
    if (!node?.visible || node.type === 'SLICE') continue
    const rendered = renderNode(placeNodeInViewport(node, graph, minX, minY), ctx)
    if (rendered) contentNodes.push(rendered)
  }
  if (contentNodes.length === 0) return null
  const clipId = nextDefId(ctx, 'slice')
  ctx.defs.push(
    svg(
      'clipPath',
      { id: clipId, clipPathUnits: 'userSpaceOnUse' },
      svg('rect', { x: 0, y: 0, width, height })
    )
  )
  const root = svg(
    'svg',
    {
      xmlns: 'http://www.w3.org/2000/svg',
      'xmlns:xlink': 'http://www.w3.org/1999/xlink',
      width,
      height,
      viewBox: `0 0 ${width} ${height}`
    },
    svg('defs', {}, ...ctx.defs),
    svg('g', { 'clip-path': `url(#${clipId})` }, ...contentNodes)
  )
  const svgStr = renderSVGNode(root)
  const xmlDecl = options.xmlDeclaration !== false ? '<?xml version="1.0" encoding="UTF-8"?>\n' : ''
  return xmlDecl + svgStr
}

export function renderNodesToSVG(
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  options: SVGExportOptions = {}
): string | null {
  const box = sliceRegion(graph, nodeIds)
  if (box) return renderRegionSVG(graph, pageId, box, options)
  const bounds = computeContentBounds(graph, nodeIds)
  if (!bounds) return null

  const { minX, minY, maxX, maxY } = bounds
  const width = round(maxX - minX)
  const height = round(maxY - minY)

  const ctx = svgExportContext(graph, options)

  const contentNodes: SVGNode[] = []

  for (const id of nodeIds) {
    const node = graph.getNode(id)
    if (!node?.visible) continue

    const rendered = renderNode(placeNodeInViewport(node, graph, minX, minY), ctx)
    if (rendered) contentNodes.push(rendered)
  }

  if (contentNodes.length === 0) return null

  const rootChildren: (SVGNode | string)[] = []
  if (ctx.defs.length > 0) {
    rootChildren.push(svg('defs', {}, ...ctx.defs))
  }
  rootChildren.push(...contentNodes)

  const root = svg(
    'svg',
    {
      xmlns: 'http://www.w3.org/2000/svg',
      'xmlns:xlink': 'http://www.w3.org/1999/xlink',
      width,
      height,
      viewBox: `0 0 ${width} ${height}`
    },
    ...(rootChildren as SVGNode[])
  )

  const svgStr = renderSVGNode(root)
  const xmlDecl = options.xmlDeclaration !== false ? '<?xml version="1.0" encoding="UTF-8"?>\n' : ''
  return xmlDecl + svgStr
}

/**
 * One layer as an `<svg>` element sized to its box, for inlining in HTML where the box already
 * places, rotates, and fades it: the drawing starts at the layer's origin without its rotation
 * or opacity, and keeps its flips.
 */
export function renderNodeSVGElement(
  graph: SceneGraph,
  node: SceneNode,
  {
    idPrefix,
    colorSpace = 'srgb',
    documentColorSpace,
    tint,
    booleanPath
  }: Pick<SVGExportContext, 'tint' | 'booleanPath'> & {
    idPrefix: string
    colorSpace?: RenderColorSpace
    documentColorSpace?: ColorProfile
  }
): SVGNode | null {
  const ctx: SVGExportContext = {
    defs: [],
    defIdCounter: 0,
    graph,
    colorSpace,
    documentColorSpace: documentColorSpace ?? graph.documentColorSpace,
    idPrefix,
    tint,
    booleanPath
  }
  const drawn = renderNode({ ...node, x: 0, y: 0, rotation: 0, opacity: 1 }, ctx)
  if (!drawn) return null
  // A straight line has no height or width, but its stroke still needs a viewport to draw in.
  const width = Math.max(1, round(node.width))
  const height = Math.max(1, round(node.height))
  return svg(
    'svg',
    { width, height, viewBox: `0 0 ${width} ${height}` },
    ctx.defs.length > 0 ? svg('defs', {}, ...ctx.defs) : null,
    drawn
  )
}
