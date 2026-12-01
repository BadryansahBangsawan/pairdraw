import type { Canvas, Image, Paint, Shader } from 'canvaskit-wasm'

import type { SceneNode, SceneGraph, Fill, NoiseEffect, NoiseType } from '@pairdraw/scene-graph'
import { invertGradientTransform, isMeshFill } from '@pairdraw/scene-graph/gradient'
import { makeImageFillLocalMatrix } from '@pairdraw/scene-graph/images'
import type { Color, Rect, Vector } from '@pairdraw/scene-graph/primitives'

import { setPaintBlendMode } from './blend'
import { makeDiamondGradient } from './gradients/diamond'
import { adjustedImageShader, hasImageAdjustments } from './images/adjustments'
import { previewEdge } from './images/previews'
import { drawOffOutputGrid, landsOnOutputPixels, makeImageShader } from './images/sampling'
import { renderFigmaNoiseEffects } from './noise/render'
import type { SkiaRenderer } from './renderer'
import { drawUserShaderFill } from './shaders/draw'
import { drawOutline, withNodeOutline } from './shapes'

interface PaintFillsOptions {
  readonly bindToNodeFills?: boolean
  readonly patternStack?: Set<string>
  /** The canvas a noise fill grains; without it the fill stays its own colour. */
  readonly canvas?: Canvas
  /** Clips a noise fill's grain: the layer's shape unless the fill covers only one of its paths. */
  readonly clip?: (canvas: Canvas) => void
}

/** A noise paint as the grain shader reads it; a paint carries no seed, so grains repeat. */
function noiseEffectOf(fill: Fill, color: Color): NoiseEffect {
  const noiseType: NoiseType = fill.noiseType ?? 'MONOTONE'
  const noise: NoiseEffect['noise'] = {
    noiseType,
    noiseSize: fill.noiseSize ?? { x: 0.5, y: 0.5 },
    density: fill.density ?? 0.4
  }
  if (noiseType === 'MULTITONE') noise.opacity = 1
  // A paint carries one colour; a duotone's opposite tone shows as white.
  if (noiseType === 'DUOTONE') noise.secondaryColor = { r: 1, g: 1, b: 1, a: 1 }
  return { type: 'NOISE', color, visible: true, noise }
}

/**
 * Draws a noise paint as its grain and reports whether it did. The flat colour is not drawn
 * under it: a monotone grain is its own colour at varying alpha, so a solid base of that colour
 * would leave nothing to see. Text draws glyphs and a line draws no fill, so both keep their flat
 * colour; a runtime without the shader falls back to it too.
 */
function drawNoiseFillGrain(
  r: SkiaRenderer,
  fill: Fill,
  color: Color,
  node: SceneNode,
  options: PaintFillsOptions
): boolean {
  if (fill.type !== 'NOISE' || !options.canvas) return false
  if (node.type === 'TEXT' || node.type === 'LINE') return false
  const clip = options.clip ?? ((target: Canvas) => r.clipNodeShape(target, node))
  return renderFigmaNoiseEffects(r, options.canvas, node, clip, [noiseEffectOf(fill, color)], {
    opacity: fill.opacity,
    blendMode: fill.blendMode
  })
}

export function paintFills(
  r: SkiaRenderer,
  fills: readonly Fill[],
  node: SceneNode,
  graph: SceneGraph,
  draw: (fill: Fill) => void,
  options: PaintFillsOptions = {}
): void {
  for (let index = 0; index < fills.length; index++) {
    const fill = fills[index]
    if (!fill.visible) continue
    const fillIndex = options.bindToNodeFills === false ? -1 : index
    // A noise paint's only flat use is the fallback below, so resolve its document-space colour
    // once here and hand it to the grain; the drawn-space colour is resolved only if the shader
    // cannot draw. `applyFill` would resolve the paint again just to set that fallback colour.
    if (fill.type === 'NOISE') {
      const canGrain = options.canvas !== undefined && node.type !== 'TEXT' && node.type !== 'LINE'
      if (canGrain) {
        const color = r.resolveFillColorInDocumentSpace(fill, fillIndex, node, graph)
        if (drawNoiseFillGrain(r, fill, color, node, options)) {
          r.fillPaint.setShader(null)
          r.fillPaint.setBlendMode(r.ck.BlendMode.SrcOver)
          continue
        }
      }
      const drawn = r.resolveFillColor(fill, fillIndex, node, graph)
      r.fillPaint.setShader(null)
      r.fillPaint.setColor(r.ck.Color4f(drawn.r, drawn.g, drawn.b, drawn.a))
      r.fillPaint.setAlphaf(fill.opacity)
      setPaintBlendMode(r, r.fillPaint, fill.blendMode)
      draw(fill)
      r.fillPaint.setShader(null)
      r.fillPaint.setBlendMode(r.ck.BlendMode.SrcOver)
      continue
    }
    const applied = options.patternStack
      ? applyFill(r, fill, node, graph, fillIndex, options.patternStack)
      : r.applyFill(fill, node, graph, fillIndex)
    if (!applied) continue
    if (!drawNoiseFillGrain(r, fill, fill.color, node, options)) {
      r.fillPaint.setAlphaf(fill.opacity)
      setPaintBlendMode(r, r.fillPaint, fill.blendMode)
      draw(fill)
    }
    r.fillPaint.setShader(null)
    r.fillPaint.setBlendMode(r.ck.BlendMode.SrcOver)
  }
}

export function drawVectorMultiStyleFills(
  r: SkiaRenderer,
  canvas: Canvas,
  node: SceneNode,
  graph: SceneGraph,
  patternStack?: Set<string>
): boolean {
  if (node.type !== 'VECTOR' || !node.fillGeometry.some((geometry) => geometry.fills?.length)) {
    return false
  }
  const paths = r.getFillGeometry(node)
  if (!paths) return false

  for (let index = 0; index < node.fillGeometry.length; index++) {
    const geometry = node.fillGeometry[index]
    const path = paths[index]
    const usesPathFills = Boolean(geometry.fills?.length)
    paintFills(
      r,
      usesPathFills ? (geometry.fills ?? []) : node.fills,
      node,
      graph,
      () => canvas.drawPath(path, r.fillPaint),
      {
        bindToNodeFills: !usesPathFills,
        patternStack,
        canvas,
        clip: (target) => target.clipPath(path, r.ck.ClipOp.Intersect, true)
      }
    )
  }
  return true
}

export function drawNodeFill(r: SkiaRenderer, canvas: Canvas, node: SceneNode, fill?: Fill): void {
  if (node.type === 'TEXT') r.renderText(canvas, node, fill)
  else if (node.type !== 'LINE') {
    withNodeOutline(r, node, (outline) => drawOutline(canvas, outline, r.fillPaint))
  }
}

export function applyFill(
  r: SkiaRenderer,
  fill: Fill,
  node: SceneNode,
  graph: SceneGraph,
  fillIndex = 0,
  patternStack = new Set<string>()
): boolean {
  r.fillPaint.setShader(null)

  if (fill.type === 'SOLID') {
    const c = r.resolveFillColor(fill, fillIndex, node, graph)
    r.fillPaint.setColor(r.ck.Color4f(c.r, c.g, c.b, c.a))
    return true
  }

  if (fill.type.startsWith('GRADIENT') && fill.gradientStops && fill.gradientTransform) {
    return r.applyGradientFill(fill, node, graph)
  }

  if (fill.type === 'IMAGE' && fill.imageHash) {
    if (drawUserShaderFill(r, fill, node, graph)) return true
    return r.applyImageFill(fill, node, graph)
  }

  if (fill.type === 'PATTERN' && applyPatternFill(r, fill, node, graph, patternStack)) return true

  if (fill.type === 'MESH') return applyMeshFill(r, fill, node, graph)

  if (fill.type === 'PATTERN' || fill.type === 'NOISE' || fill.type === 'CUSTOM') {
    const c = r.resolveFillColor(fill, fillIndex, node, graph)
    r.fillPaint.setColor(r.ck.Color4f(c.r, c.g, c.b, c.a))
    return true
  }

  return false
}

interface PatternTileLayout {
  /**
   * The tile in the layer's space. Its own offset carries the alignment: a picture's content is
   * clipped to the picture's bounds, so shifting the content instead would cut it away.
   */
  rect: Rect
  scale: number
  /** Copies of the source inside one tile, for a hexagonal tile that needs two. */
  positions: Vector[]
}

/**
 * Where the tile grid starts on one axis: the alignment anchors it in the layer, so CENTER pulls
 * it back half a tile and END a whole one. A whole tile is a period of the repeat, which puts END
 * and START on the same phase. The alignment oracle in
 * `tests/fixtures/figma-oracles/pattern-noise-custom-paints.json` measures that anchoring against
 * Figma: START rows align (delta 0), CENTER sits half a row period off (3 px), END a whole one
 * (6.67 px).
 */
function patternAlignmentOffset(alignment: Fill['horizontalAlignment'], tile: number): number {
  if (alignment === 'CENTER') return -tile / 2
  if (alignment === 'END') return -tile
  return 0
}

export function patternTileLayout(source: SceneNode, fill: Fill): PatternTileLayout {
  const scale = fill.scale && fill.scale > 0 ? fill.scale : 1
  const spacing = fill.patternSpacing ?? { x: 0, y: 0 }
  const scaledWidth = source.width * scale
  const scaledHeight = source.height * scale
  const gapX = scaledWidth * spacing.x
  const gapY = scaledHeight * spacing.y
  const width = scaledWidth + gapX
  const height = scaledHeight + gapY
  const x = patternAlignmentOffset(fill.horizontalAlignment, width)
  const y = patternAlignmentOffset(fill.verticalAlignment, height)
  const positions = [{ x: 0, y: 0 }]

  if (fill.patternTileType === 'HORIZONTAL_HEXAGONAL') {
    positions.push({ x: width / 2, y: height / 2 })
  } else if (fill.patternTileType === 'VERTICAL_HEXAGONAL') {
    positions.push({ x: width / 2, y: -height / 2 })
  }

  return { rect: { x, y, width, height }, scale, positions }
}

function recordPatternSource(
  r: SkiaRenderer,
  source: SceneNode,
  graph: SceneGraph,
  layout: PatternTileLayout,
  patternStack: Set<string>
) {
  const width = layout.rect.width
  const height = layout.rect.height
  const bounds = r.ck.LTRBRect(0, 0, width, height)
  const recorder = new r.ck.PictureRecorder()
  const canvas = recorder.beginRecording(bounds)
  // A picture clips what it records, so the tile's own offset is spent by moving the source inside
  // the tile and drawing the copies that wrap across its edges.
  const wrap = (value: number, size: number) => ((value % size) + size) % size
  const originX = wrap(layout.rect.x, width)
  const originY = wrap(layout.rect.y, height)
  const sourceWidth = source.width * layout.scale
  const sourceHeight = source.height * layout.scale

  for (const position of layout.positions) {
    for (const turnX of [-1, 0, 1]) {
      for (const turnY of [-1, 0, 1]) {
        const x = originX + position.x + turnX * width
        const y = originY + position.y + turnY * height
        if (x + sourceWidth <= 0 || x >= width || y + sourceHeight <= 0 || y >= height) continue
        canvas.save()
        canvas.translate(x, y)
        canvas.scale(layout.scale, layout.scale)
        if (!drawVectorMultiStyleFills(r, canvas, source, graph, patternStack)) {
          paintFills(
            r,
            source.fills,
            source,
            graph,
            (sourceFill) => drawNodeFill(r, canvas, source, sourceFill),
            { patternStack, canvas }
          )
        }
        canvas.restore()
      }
    }
  }

  const picture = recorder.finishRecordingAsPicture()
  recorder.delete()
  return picture
}

function resolvePatternSource(graph: SceneGraph, sourceId: string): SceneNode | null {
  const direct = graph.getNode(sourceId)
  if (direct) return direct
  for (const node of graph.getAllNodes()) {
    if (node.source.id === sourceId) return node
  }
  return null
}
/**
 * Draws a `MESH` fill: its grid triangulated into vertex colors, recorded as a picture the
 * layer's outline then draws. A picture keeps this inside `applyFill`'s paint contract, so every
 * existing call site draws a mesh without changing how other fills draw.
 */
export function applyMeshFill(
  r: SkiaRenderer,
  fill: Fill,
  node: SceneNode,
  graph: SceneGraph,
  paint: Paint = r.fillPaint,
  resolvePoint: ResolveGradientStop = (color) =>
    r.resolveFillColorInfo(
      { ...fill, type: 'SOLID', color, opacity: color.a, visible: true },
      -1,
      node,
      graph
    ).color
): boolean {
  if (!isMeshFill(fill)) return false
  const columns = fill.meshColumns ?? 0
  const rows = fill.meshRows ?? 0
  const points = fill.meshPoints ?? []
  const w = node.width
  const h = node.height
  if (!(w > 0 && h > 0)) return false
  const vertexCount = points.length
  const positions = Array.from({ length: vertexCount * 2 }, () => 0)
  const colors = new Float32Array(vertexCount * 4)
  for (const [index, point] of points.entries()) {
    positions[index * 2] = Math.min(1, Math.max(0, point.position.x)) * w
    positions[index * 2 + 1] = Math.min(1, Math.max(0, point.position.y)) * h
    const c = resolvePoint(point.color, index)
    colors[index * 4] = c.r
    colors[index * 4 + 1] = c.g
    colors[index * 4 + 2] = c.b
    colors[index * 4 + 3] = c.a
  }
  const stride = columns + 1
  const indices: number[] = []
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const topLeft = row * stride + column
      const topRight = topLeft + 1
      const bottomLeft = topLeft + stride
      const bottomRight = bottomLeft + 1
      indices.push(topLeft, bottomLeft, topRight, topRight, bottomLeft, bottomRight)
    }
  }
  const bounds = r.ck.LTRBRect(0, 0, w, h)
  const recorder = new r.ck.PictureRecorder()
  const canvas = recorder.beginRecording(bounds)
  const verts = r.ck.MakeVertices(r.ck.VertexMode.Triangles, positions, null, colors, indices)
  const vertexPaint = new r.ck.Paint()
  vertexPaint.setColor(r.ck.Color4f(1, 1, 1, 1))
  // This CanvasKit build ignores vertex colors under SrcOver and draws the paint instead; Modulate
  // multiplies them with the white paint, which keeps the colors as resolved.
  canvas.drawVertices(verts, r.ck.BlendMode.Modulate, vertexPaint)
  vertexPaint.delete()
  verts.delete()
  const picture = recorder.finishRecordingAsPicture()
  recorder.delete()
  const shader = picture.makeShader(
    r.ck.TileMode.Clamp,
    r.ck.TileMode.Clamp,
    r.ck.FilterMode.Linear,
    undefined,
    bounds
  )
  try {
    paint.setShader(shader)
  } finally {
    shader.delete()
  }
  picture.delete()
  return true
}

function applyPatternFill(
  r: SkiaRenderer,
  fill: Fill,
  node: SceneNode,
  graph: SceneGraph,
  patternStack: Set<string>
): boolean {
  const sourceId = fill.sourceNodeId
  if (!sourceId || sourceId === node.id || sourceId === node.source.id) return false
  const source = resolvePatternSource(graph, sourceId)
  if (!source || source.width <= 0 || source.height <= 0) return false
  if (patternStack.has(source.id)) return false

  patternStack.add(source.id)
  const layout = patternTileLayout(source, fill)
  let picture
  try {
    picture = drawOffOutputGrid(r, () =>
      recordPatternSource(r, source, graph, layout, patternStack)
    )
  } finally {
    patternStack.delete(source.id)
  }
  const tile = layout.rect
  const tileRect = r.ck.LTRBRect(0, 0, tile.width, tile.height)
  const shader = picture.makeShader(
    r.ck.TileMode.Repeat,
    r.ck.TileMode.Repeat,
    r.ck.FilterMode.Linear,
    undefined,
    tileRect
  )
  r.fillPaint.setShader(shader)
  shader.delete()
  picture.delete()
  return true
}

/**
 * Gradient space to the layer's pixels: Figma's transform maps the other way, so it is inverted.
 * A side with no length counts as one pixel, so a straight line still carries its gradient.
 */
function makeGradientLocalMatrix(
  r: SkiaRenderer,
  width: number,
  height: number,
  transform: NonNullable<Fill['gradientTransform']>
) {
  const t = invertGradientTransform(transform)
  return r.ck.Matrix.multiply(r.ck.Matrix.scaled(width || 1, height || 1), [
    t.m00,
    t.m01,
    t.m02,
    t.m10,
    t.m11,
    t.m12,
    0,
    0,
    1
  ])
}

/** Resolves one gradient stop's color, so a stroke resolves its own bindings, not a fill's. */
export type ResolveGradientStop = (color: Color, stopIndex: number) => Color

/**
 * Sets `paint`'s shader to `fill`'s gradient on `node` and returns whether it did. CanvasKit
 * builds no shader when the local matrix cannot be inverted, as for a transform that holds no
 * numbers; the paint then keeps no shader, and the caller draws nothing rather than its color.
 */
export function applyGradientFill(
  r: SkiaRenderer,
  fill: Fill,
  node: SceneNode,
  graph: SceneGraph,
  paint: Paint = r.fillPaint,
  resolveStop: ResolveGradientStop = (color, stopIndex) =>
    r.resolveFillColorInfo(
      { ...fill, type: 'SOLID', color, opacity: color.a, visible: true },
      stopIndex,
      node,
      graph
    ).color
): boolean {
  const stops = fill.gradientStops
  const t = fill.gradientTransform
  if (!stops || !t) return false
  const colors = stops.map((s, index) => {
    const c = resolveStop(s.color, index)
    return r.ck.Color4f(c.r, c.g, c.b, c.a)
  })
  const positions = stops.map((s) => s.position)

  const w = node.width
  const h = node.height

  /** The paint keeps its own reference, so the caller's handle has to go or WASM memory grows. */
  const setShader = (shader: Shader | null): boolean => {
    if (!shader) return false
    try {
      paint.setShader(shader)
    } finally {
      shader.delete()
    }
    return true
  }

  if (fill.type === 'GRADIENT_LINEAR') {
    // Drawn in gradient space, so its bands follow the transform's second axis as in Figma
    // rather than running square to the line on a stretched layer.
    const shader = r.ck.Shader.MakeLinearGradient(
      [0, 0.5],
      [1, 0.5],
      colors,
      positions,
      r.ck.TileMode.Clamp,
      makeGradientLocalMatrix(r, w, h, t)
    )
    return setShader(shader)
  } else if (fill.type === 'GRADIENT_DIAMOND') {
    return setShader(makeDiamondGradient(r, colors, positions, makeGradientLocalMatrix(r, w, h, t)))
  } else if (fill.type === 'GRADIENT_RADIAL') {
    // Gradient space is centred on (0.5, 0.5) with radius 0.5; the local matrix takes it to the
    // layer's pixels.
    const localMatrix = makeGradientLocalMatrix(r, w, h, t)
    const shader = r.ck.Shader.MakeRadialGradient(
      [0.5, 0.5],
      0.5,
      colors,
      positions,
      r.ck.TileMode.Clamp,
      localMatrix
    )
    return setShader(shader)
  } else if (fill.type === 'GRADIENT_ANGULAR') {
    const localMatrix = makeGradientLocalMatrix(r, w, h, t)
    const shader = r.ck.Shader.MakeSweepGradient(
      0.5,
      0.5,
      colors,
      positions,
      r.ck.TileMode.Clamp,
      localMatrix
    )
    return setShader(shader)
  }
  return false
}

/**
 * Sets `paint`'s shader to `img` laid out as `fill` places it on `node`; `preview`, when `img`
 * is a downscaled preview, keeps a tiled image at its original size.
 */
function setImageShader(
  r: SkiaRenderer,
  fill: Fill,
  node: SceneNode,
  graph: SceneGraph,
  img: Image,
  paint: Paint,
  preview?: { originalWidth: number; originalHeight: number }
): boolean {
  const imgW = img.width()
  const imgH = img.height()
  const scaleMode = fill.imageScaleMode ?? 'FILL'
  const localMatrix = makeImageFillLocalMatrix(
    fill,
    node,
    imgW,
    imgH,
    preview && { width: preview.originalWidth, height: preview.originalHeight }
  )
  const image = makeImageShader(
    r,
    img,
    scaleMode,
    localMatrix,
    landsOnOutputPixels(r, node, graph, localMatrix)
  )
  let shader = image
  try {
    if (hasImageAdjustments(fill.filters)) shader = adjustedImageShader(r, image, fill.filters)
    paint.setShader(shader)
  } finally {
    if (shader !== image) shader.delete()
    image.delete()
  }
  return true
}

export function applyImageFill(
  r: SkiaRenderer,
  fill: Fill,
  node: SceneNode,
  graph: SceneGraph,
  paint: Paint = r.fillPaint
): boolean {
  const hash = fill.imageHash
  if (!hash) return false
  const live = r.liveImages.get(hash)
  if (live?.surface === r.surface) return setImageShader(r, fill, node, graph, live.image, paint)
  const preview = r.viewportImageRendering
    ? // eslint-disable-next-line pairdraw/no-zoom-in-scene-drawing -- picks the preview resolution, not a size; preview mode draws the scene uncached on every frame.
      r.imagePreviews.get(graph, hash, previewEdge(node, r.zoom, r.dpr))
    : undefined
  if (r.viewportImageRendering && !preview) return false
  const key = preview?.key ?? hash
  let img = r.imageCache.get(key)
  let temporary = false
  if (!img) {
    const data = preview?.preview.bytes ?? graph.images.get(hash)
    if (!data) return false
    const decoded = r.ck.MakeImageFromEncoded(data)
    if (!decoded) return false
    try {
      img = decoded.makeCopyWithDefaultMipmaps()
    } finally {
      decoded.delete()
    }
    temporary = !r.imageCache.set(key, img)
  }

  try {
    return setImageShader(r, fill, node, graph, img, paint, preview?.preview)
  } finally {
    if (temporary) img.delete()
  }
}
