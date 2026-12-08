import type { CanvasKit, Canvas, Image as CanvasImage } from 'canvaskit-wasm'

import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import type { RenderColorSpace } from '@pairdraw/scene-graph/color'
import { getWorldMatrix, localTransformFromWorld } from '@pairdraw/scene-graph/coordinate'
import { computeDescendantVisualBounds, type VisualBounds } from '@pairdraw/scene-graph/geometry'
import Matrix, { type Mat3 } from '@pairdraw/scene-graph/matrix'
import { resolvedVariableModes } from '@pairdraw/scene-graph/variables'

import type { SkiaRenderer } from '#core/canvas'
import { skColorSpace } from '#core/canvas/renderer/colors'
import { getPageColor } from '#core/figma-api/page-backgrounds'
import { extractExportGraph, findPageId } from '#core/io/subgraph'

export type RasterExportFormat = 'PNG' | 'JPG' | 'WEBP'
export type ExportFormat = RasterExportFormat | 'SVG'

export interface RenderOptions {
  scale: number
  format: ExportFormat
  quality?: number
  colorSpace?: RenderColorSpace
  trimTransparent?: boolean
}

/** Pixels an export may hold before it is refused, keeping a large scale from aborting CanvasKit. */
export const MAX_EXPORT_PIXELS = 150_000_000
/** Intermediate pixels above which the 2× supersampling that sharpens small exports is dropped. */
const SUPERSAMPLE_PIXELS = 150_000_000

/** Throws when an export of `width`×`height` pixels is larger than the renderer may allocate. */
export function assertExportSize(width: number, height: number): void {
  if (width * height > MAX_EXPORT_PIXELS) {
    throw new Error(
      `Export is too large: ${width}×${height} pixels (limit ${MAX_EXPORT_PIXELS}). Reduce the scale.`
    )
  }
}

/** The scale an export renders at before downsampling: 2× while it stays within the budget. */
export function exportRenderScale(width: number, height: number): number {
  return width * height * 4 <= SUPERSAMPLE_PIXELS ? 2 : 1
}

function ensureSinglePageSelection(graph: SceneGraph, pageId: string, nodeIds: string[]): boolean {
  return nodeIds.every((nodeId) => findPageId(graph, nodeId) === pageId)
}

export function computeContentBounds(graph: SceneGraph, nodeIds: string[]) {
  return computeDescendantVisualBounds(
    nodeIds,
    (id) => graph.getNode(id),
    (id) => graph.getAbsolutePosition(id)
  )
}

function ckImageFormat(ck: CanvasKit, format: ExportFormat) {
  switch (format) {
    case 'JPG':
      return ck.ImageFormat.JPEG
    case 'WEBP':
      return ck.ImageFormat.WEBP
    default:
      return ck.ImageFormat.PNG
  }
}

function findAlphaBounds(ck: CanvasKit, canvas: Canvas, width: number, height: number) {
  const pixels = canvas.readPixels(0, 0, {
    alphaType: ck.AlphaType.Unpremul,
    colorType: ck.ColorType.RGBA_8888,
    colorSpace: ck.ColorSpace.SRGB,
    width,
    height
  })
  if (!pixels) return null

  let minX = width
  let minY = height
  let maxX = -1
  let maxY = -1

  for (let y = 0; y < height; y++) {
    const row = y * width * 4
    for (let x = 0; x < width; x++) {
      if (pixels[row + x * 4 + 3] === 0) continue
      minX = Math.min(minX, x)
      minY = Math.min(minY, y)
      maxX = Math.max(maxX, x + 1)
      maxY = Math.max(maxY, y + 1)
    }
  }

  if (maxX < minX || maxY < minY) return null
  return { minX, minY, maxX, maxY }
}

const MIN_TRANSPARENT_TRIM_INSET = 2

function shouldTrimAlphaBounds(
  alphaBounds: NonNullable<ReturnType<typeof findAlphaBounds>>,
  width: number,
  height: number
): boolean {
  return (
    Math.max(
      alphaBounds.minX,
      alphaBounds.minY,
      width - alphaBounds.maxX,
      height - alphaBounds.maxY
    ) >= MIN_TRANSPARENT_TRIM_INSET
  )
}

/** Encodes `image`, whose pixels are `width`×`height`, falling back to the host's encoder. */
function encodeImage(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  image: CanvasImage,
  width: number,
  height: number,
  format: ExportFormat,
  quality: number
): Uint8Array<ArrayBuffer> | null {
  const encoded = image.encodeToBytes(ckImageFormat(ck, format), quality)
  if (encoded) return new Uint8Array(encoded)
  if (format !== 'JPG' && format !== 'WEBP') return null
  const raw = image.readPixels(0, 0, {
    alphaType: ck.AlphaType.Unpremul,
    colorType: ck.ColorType.RGBA_8888,
    colorSpace: ck.ColorSpace.SRGB,
    width,
    height
  })
  return raw instanceof Uint8Array
    ? renderer.encodeRasterFallback(raw, width, height, format, quality)
    : null
}

/**
 * An export surface's work around drawing the scene: the first `next()` opens the surface and
 * stops at the canvas the scene is drawn on, the second encodes it, and `return()` frees it when
 * the drawing failed or was abandoned.
 */
export type SurfaceSteps = Generator<Canvas, Uint8Array<ArrayBuffer> | null, void>

export function* surfaceSteps(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  renderGraph: SceneGraph,
  width: number,
  height: number,
  format: ExportFormat,
  quality: number,
  setup: (canvas: Canvas) => void,
  trimTransparent: boolean
): SurfaceSteps {
  renderer.useDocumentColorSpace(renderGraph.documentColorSpace)
  const documentSpace = skColorSpace(ck, renderGraph.documentColorSpace)
  const renderScale = exportRenderScale(width, height)
  const renderWidth = width * renderScale
  const renderHeight = height * renderScale
  const pixels = ck.Malloc(Uint8Array, renderWidth * renderHeight * 4)
  const surface = ck.MakeRasterDirectSurface(
    {
      alphaType: ck.AlphaType.Premul,
      colorType: ck.ColorType.RGBA_8888,
      colorSpace: documentSpace,
      width: renderWidth,
      height: renderHeight
    },
    pixels,
    renderWidth * 4
  )
  if (!surface) {
    ck.Free(pixels)
    throw new Error(`Could not allocate a ${renderWidth}×${renderHeight} export surface.`)
  }

  const drawnFor = renderer.supersampledOutput
  try {
    const canvas = surface.getCanvas()
    canvas.scale(renderScale, renderScale)
    setup(canvas)
    renderer.supersampledOutput =
      renderScale > 1
        ? {
            outputFromWorld: Matrix.multiply(
              Matrix.scaled(1 / renderScale, 1 / renderScale),
              canvas.getTotalMatrix()
            )
          }
        : null
    yield canvas
    surface.flush()

    const highResImage = surface.makeImageSnapshot()
    // At the export's own scale the snapshot is already the output: encode it without a second
    // full-size surface, which a large export would not have room for.
    if (renderScale === 1 && !trimTransparent) {
      const directBytes = encodeImage(ck, renderer, highResImage, width, height, format, quality)
      highResImage.delete()
      return directBytes
    }
    const downsamplePixels = ck.Malloc(Uint8Array, width * height * 4)
    const downsampleSurface = ck.MakeRasterDirectSurface(
      {
        alphaType: ck.AlphaType.Premul,
        colorType: ck.ColorType.RGBA_8888,
        colorSpace: documentSpace,
        width,
        height
      },
      downsamplePixels,
      width * 4
    )
    if (!downsampleSurface) {
      ck.Free(downsamplePixels)
      highResImage.delete()
      throw new Error(`Could not allocate a ${width}×${height} export surface.`)
    }
    const downsampleCanvas = downsampleSurface.getCanvas()
    downsampleCanvas.clear(ck.TRANSPARENT)
    downsampleCanvas.drawImageRectOptions(
      highResImage,
      ck.LTRBRect(0, 0, renderWidth, renderHeight),
      ck.LTRBRect(0, 0, width, height),
      ck.FilterMode.Linear,
      ck.MipmapMode.None,
      null
    )
    downsampleSurface.flush()
    highResImage.delete()

    const foundAlphaBounds = trimTransparent
      ? findAlphaBounds(ck, downsampleCanvas, width, height)
      : null
    const alphaBounds =
      foundAlphaBounds && shouldTrimAlphaBounds(foundAlphaBounds, width, height)
        ? foundAlphaBounds
        : null
    const image = alphaBounds
      ? downsampleSurface.makeImageSnapshot([
          alphaBounds.minX,
          alphaBounds.minY,
          alphaBounds.maxX,
          alphaBounds.maxY
        ])
      : downsampleSurface.makeImageSnapshot()
    const encoded = image.encodeToBytes(ckImageFormat(ck, format), quality)
    let resultBytes: Uint8Array<ArrayBuffer> | null = encoded ? new Uint8Array(encoded) : null

    // CanvasKit's `encodeToBytes` returns null for JPEG/WEBP in this build, so
    // fall back to encoding the raw pixels through the browser canvas.
    if (!resultBytes && (format === 'JPG' || format === 'WEBP')) {
      const exportWidth = alphaBounds ? alphaBounds.maxX - alphaBounds.minX : width
      const exportHeight = alphaBounds ? alphaBounds.maxY - alphaBounds.minY : height
      const exportMinX = alphaBounds ? alphaBounds.minX : 0
      const exportMinY = alphaBounds ? alphaBounds.minY : 0

      const rawPixels = downsampleCanvas.readPixels(exportMinX, exportMinY, {
        alphaType: ck.AlphaType.Unpremul,
        colorType: ck.ColorType.RGBA_8888,
        colorSpace: ck.ColorSpace.SRGB,
        width: exportWidth,
        height: exportHeight
      })

      if (rawPixels instanceof Uint8Array) {
        resultBytes = renderer.encodeRasterFallback(
          rawPixels,
          exportWidth,
          exportHeight,
          format,
          quality
        )
      }
    }

    image.delete()
    downsampleSurface.delete()
    ck.Free(downsamplePixels)
    return resultBytes
  } finally {
    renderer.supersampledOutput = drawnFor
    surface.dispose()
    ck.Free(pixels)
  }
}

/** Opens the surface `steps` draws on and returns its canvas. */
export function surfaceCanvas(steps: SurfaceSteps): Canvas {
  const step = steps.next()
  if (step.done) throw new Error('The export surface closed before it was drawn.')
  return step.value
}

/** Encodes the surface `steps` drew. */
export function surfaceBytes(steps: SurfaceSteps): Uint8Array<ArrayBuffer> | null {
  const step = steps.next()
  if (!step.done) throw new Error('The export surface was not encoded.')
  return step.value
}

function renderToSurface(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  renderGraph: SceneGraph,
  pageId: string,
  width: number,
  height: number,
  format: ExportFormat,
  quality: number,
  setup: (canvas: Canvas) => void,
  trimTransparent = false
): Uint8Array<ArrayBuffer> | null {
  const steps = surfaceSteps(
    ck,
    renderer,
    renderGraph,
    width,
    height,
    format,
    quality,
    setup,
    trimTransparent
  )
  try {
    renderer.renderSceneToCanvas(surfaceCanvas(steps), renderGraph, pageId)
    return surfaceBytes(steps)
  } finally {
    steps.return(null)
  }
}

/**
 * `nodeIds` in the order the source page paints them, bottom to top, whatever order they came in,
 * without those a selected ancestor already paints.
 */
function inPaintOrder(source: SceneGraph, pageId: string, nodeIds: readonly string[]): string[] {
  const selected = new Set(nodeIds)
  const ordered: string[] = []
  const visit = (id: string): void => {
    if (selected.has(id)) {
      ordered.push(id)
      return
    }
    for (const childId of source.getNode(id)?.childIds ?? []) visit(childId)
  }
  visit(pageId)
  return ordered
}

export function prepareSelectionRenderGraph(
  source: SceneGraph,
  renderGraph: SceneGraph,
  pageId: string,
  nodeIds: string[]
): void {
  const page = renderGraph.getNode(pageId)
  if (!page) return

  page.childIds = inPaintOrder(source, pageId, nodeIds).filter(
    (nodeId) => renderGraph.getNode(nodeId) !== undefined
  )
  for (const nodeId of page.childIds) {
    const node = renderGraph.getNode(nodeId)
    const sourceNode = source.getNode(nodeId)
    if (!node || !sourceNode) continue
    if (sourceNode.parentId === pageId) continue
    const world = getWorldMatrix(sourceNode, source)
    node.parentId = pageId
    // The page is now the parent, so the modes the ancestors set must stay on the node.
    node.variableModes = resolvedVariableModes(source, nodeId)
    applyWorldTransform(node, world)
  }
  renderGraph.clearAbsPosCache()
}

/**
 * The selection copied out for export, by itself without the page behind it as Figma exports a
 * layer even when it blends, with its bounds and its size in pixels; null when nothing shows.
 */
function sizedSelection(graph: SceneGraph, nodeIds: string[], scale: number) {
  const extracted = selectionRenderGraph(graph, nodeIds)
  if (!extracted?.pageId) return null
  const bounds = computeContentBounds(extracted.graph, nodeIds)
  if (!bounds) return null
  const contentW = bounds.maxX - bounds.minX
  const contentH = bounds.maxY - bounds.minY
  if (contentW <= 0 || contentH <= 0) return null
  const width = Math.ceil(contentW * scale)
  const height = Math.ceil(contentH * scale)
  if (width <= 0 || height <= 0) return null
  assertExportSize(width, height)
  return { extracted, extractedPageId: extracted.pageId, bounds, width, height }
}

/**
 * A copy of the graph holding only `nodeIds`, each moved onto the page with its ancestors' turns
 * and flips taken into its own transform, as `renderNodesToImage` draws them. Bounds measured in
 * it are where the nodes really are, also inside a turned or flipped parent.
 */
export function selectionRenderGraph(graph: SceneGraph, nodeIds: string[]) {
  const extracted = extractExportGraph(graph, { scope: 'selection', nodeIds })
  if (!extracted.pageId) return null
  prepareSelectionRenderGraph(graph, extracted.graph, extracted.pageId, nodeIds)
  return extracted
}

function applyWorldTransform(node: SceneNode, matrix: Mat3): void {
  const placed = localTransformFromWorld(node, matrix, Matrix.identity())
  if (!placed) return
  node.x = placed.x
  node.y = placed.y
  node.rotation = placed.rotation
  node.flipX = placed.flipX
  node.flipY = placed.flipY
}

/** A selection export, drawn from its own copy of the layers. */
export interface SelectionPlan {
  graph: SceneGraph
  pageId: string
  /** The export's size in pixels. */
  width: number
  height: number
  quality: number
  setup: (canvas: Canvas) => void
}

/**
 * Exports `nodeIds`: a slice draws the live page here; a selection is copied and handed to
 * `render`, which draws it now or later.
 */
export function exportNodes<T>(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  options: RenderOptions,
  render: (plan: SelectionPlan) => T
): T | Uint8Array<ArrayBuffer> | null {
  if (!ensureSinglePageSelection(graph, pageId, nodeIds)) {
    throw new Error('Raster export selection must stay on a single page')
  }

  const region = sliceRegion(graph, nodeIds)
  if (region) {
    return drawRegionToImage(ck, renderer, graph, pageId, region, options.scale, {
      format: options.format,
      quality: options.quality,
      background: options.format === 'JPG' ? 'white' : 'transparent'
    })
  }

  const sized = sizedSelection(graph, nodeIds, options.scale)
  if (!sized) return null
  const { extracted, extractedPageId, bounds, width: pixelW, height: pixelH } = sized

  return render({
    graph: extracted.graph,
    pageId: extractedPageId,
    width: pixelW,
    height: pixelH,
    quality: options.quality ?? (options.format === 'PNG' ? 100 : 90),
    setup: (canvas) => {
      // JPEG has no transparency; Figma fills whatever the layer leaves clear with white.
      canvas.clear(options.format === 'JPG' ? ck.WHITE : ck.TRANSPARENT)
      canvas.scale(options.scale, options.scale)
      canvas.translate(-bounds.minX, -bounds.minY)
    }
  })
}

/** Draws and encodes a selection export in one task. */
export function renderSelection(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  plan: SelectionPlan,
  options: RenderOptions
): Uint8Array<ArrayBuffer> | null {
  const { graph, pageId, width, height, quality, setup } = plan
  const trim = options.trimTransparent
  return renderToSurface(
    ck,
    renderer,
    graph,
    pageId,
    width,
    height,
    options.format,
    quality,
    setup,
    trim
  )
}

export function renderNodesToImage(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  options: RenderOptions
): Uint8Array<ArrayBuffer> | null {
  return exportNodes(ck, renderer, graph, pageId, nodeIds, options, (plan) =>
    renderSelection(ck, renderer, plan, options)
  )
}

export interface ThumbnailFrame {
  /** The page content the thumbnail shows. */
  bounds: VisualBounds
  scale: number
  /** The thumbnail's size in pixels. */
  width: number
  height: number
}

/** The page region a thumbnail fitted into `width` by `height` pixels shows, and its size. */
export function thumbnailFrame(
  graph: SceneGraph,
  pageId: string,
  width: number,
  height: number
): ThumbnailFrame | null {
  const page = graph.getNode(pageId)
  if (!page) return null
  const contentIds = page.childIds.filter((id) => graph.getNode(id)?.type !== 'SLICE')
  if (contentIds.length === 0) return null

  const bounds = computeContentBounds(graph, contentIds)
  if (!bounds) return null

  const contentW = bounds.maxX - bounds.minX
  const contentH = bounds.maxY - bounds.minY
  if (contentW <= 0 || contentH <= 0) return null

  const scale = Math.min(width / contentW, height / contentH)
  return {
    bounds,
    scale,
    width: Math.max(1, Math.round(contentW * scale)),
    height: Math.max(1, Math.round(contentH * scale))
  }
}

export function renderThumbnail(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  width: number,
  height: number,
  format: RasterExportFormat = 'PNG',
  quality = 100
): Uint8Array<ArrayBuffer> | null {
  const frame = thumbnailFrame(graph, pageId, width, height)
  if (!frame) return null
  const { bounds, scale, width: pixelW, height: pixelH } = frame
  // The page's own background, which the editor's page colour matches only while it is open.
  const stored = getPageColor(graph.getNode(pageId))

  return renderToSurface(ck, renderer, graph, pageId, pixelW, pixelH, format, quality, (canvas) => {
    // The page's color is stored in the document's profile, and `renderToSurface` has just told
    // the renderer which that is; converting before that call would use the previous document's.
    const background = renderer.renderColor(stored)
    canvas.clear(ck.Color4f(background.r, background.g, background.b, 1))
    canvas.translate(-bounds.minX * scale, -bounds.minY * scale)
    canvas.scale(scale, scale)
  })
}

export interface RegionImageOptions {
  format?: ExportFormat
  quality?: number
  /** Page colour for canvas snapshots (`'page'`), or `'white'` / `'transparent'` for layer exports. */
  background?: 'page' | 'white' | 'transparent'
}

/** If `nodeIds` names one slice, returns that slice's page-space bounds; otherwise `null`. */
export function sliceRegion(graph: SceneGraph, nodeIds: string[]): VisualBounds | null {
  if (nodeIds.length !== 1) return null
  const node = graph.getNode(nodeIds[0] ?? '')
  if (node?.type !== 'SLICE') return null
  return computeContentBounds(graph, [node.id])
}

/** Draws a page region with `renderer`; `region.ts` gives it a renderer of its own. */
export function drawRegionToImage(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  bounds: VisualBounds,
  scale: number,
  options: RegionImageOptions = {}
): Uint8Array<ArrayBuffer> | null {
  const contentW = bounds.maxX - bounds.minX
  const contentH = bounds.maxY - bounds.minY
  if (contentW <= 0 || contentH <= 0) return null
  const pixelW = Math.max(1, Math.round(contentW * scale))
  const pixelH = Math.max(1, Math.round(contentH * scale))
  if (!graph.getNode(pageId) || !Number.isFinite(pixelW * pixelH)) return null
  assertExportSize(pixelW, pixelH)
  const format = options.format ?? 'PNG'
  const quality = options.quality ?? (format === 'PNG' ? 100 : 90)
  const background = options.background ?? 'page'
  return renderToSurface(ck, renderer, graph, pageId, pixelW, pixelH, format, quality, (canvas) => {
    if (background === 'transparent') {
      canvas.clear(ck.TRANSPARENT)
    } else if (background === 'white') {
      canvas.clear(ck.WHITE)
    } else {
      // `renderToSurface` has just set the renderer's profile, so the page color converts in it.
      const pageBackground = renderer.renderColor(renderer.pageColor)
      canvas.clear(ck.Color4f(pageBackground.r, pageBackground.g, pageBackground.b, 1))
    }
    canvas.scale(scale, scale)
    canvas.translate(-bounds.minX, -bounds.minY)
  })
}
