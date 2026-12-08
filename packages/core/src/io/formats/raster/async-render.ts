import type { AlphaType, Canvas, CanvasKit, SkPicture } from 'canvaskit-wasm'

import type { SceneGraph } from '@pairdraw/scene-graph'
import type { RenderColorSpace } from '@pairdraw/scene-graph/color'
import Matrix from '@pairdraw/scene-graph/matrix'
import { yieldTask } from '@pairdraw/scene-graph/yield'

import type { SkiaRenderer } from '#core/canvas'
import { skColorSpace } from '#core/canvas/renderer/colors'
import { findPageId } from '#core/io/subgraph'

import {
  encodeImage,
  exportRenderScale,
  renderNodesToImage,
  sizedSelection,
  sliceRegion,
  type ExportFormat
} from './render'

/** Output pixel count above which async raster export splits into cooperative strips. */
const ASYNC_TILE_THRESHOLD_PIXELS = 2_000_000
/** Output pixels per horizontal strip during cooperative rasterization. */
const ASYNC_STRIP_HEIGHT = 256
/** Vertical overlap so blurs and shadows crossing strip boundaries render without seams. */
const ASYNC_STRIP_BLEED = 32

export interface AsyncRenderOptions {
  scale: number
  format: ExportFormat
  quality?: number
  colorSpace?: RenderColorSpace
  trimTransparent?: boolean
  /** Yields to the event loop between raster strips. Defaults to `yieldTask`. */
  yieldTurn?: () => Promise<void>
  /** Output pixel count above which rendering splits into cooperative strips. */
  tileThresholdPixels?: number
  /** Height of each cooperative horizontal strip in output pixels. */
  stripHeight?: number
}

function offscreenMimeType(format: ExportFormat): string {
  switch (format) {
    case 'JPG':
      return 'image/jpeg'
    case 'WEBP':
      return 'image/webp'
    default:
      return 'image/png'
  }
}

function createOffscreenOutput(
  width: number,
  height: number,
  colorSpace: RenderColorSpace
): { canvas: OffscreenCanvas; ctx: OffscreenCanvasRenderingContext2D } | null {
  if (typeof OffscreenCanvas === 'undefined' || typeof ImageData === 'undefined') return null
  if (colorSpace === 'display-p3') {
    // Keep Display P3 exports on CanvasKit so the embedded ICC profile stays intact.
    return null
  }
  const canvas = new OffscreenCanvas(width, height)
  if (typeof canvas.convertToBlob !== 'function') return null
  const ctx = canvas.getContext('2d')
  if (!ctx) return null
  return { canvas, ctx }
}

function recordExportPicture(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  renderGraph: SceneGraph,
  pageId: string,
  renderWidth: number,
  renderHeight: number,
  renderScale: number,
  setup: (canvas: Canvas) => void
): SkPicture {
  renderer.useDocumentColorSpace(renderGraph.documentColorSpace)
  const recorder = new ck.PictureRecorder()
  const drawnFor = renderer.supersampledOutput
  try {
    const recCanvas = recorder.beginRecording(ck.LTRBRect(0, 0, renderWidth, renderHeight))
    recCanvas.scale(renderScale, renderScale)
    setup(recCanvas)
    renderer.supersampledOutput =
      renderScale > 1
        ? {
            outputFromWorld: Matrix.multiply(
              Matrix.scaled(1 / renderScale, 1 / renderScale),
              recCanvas.getTotalMatrix()
            )
          }
        : null
    renderer.renderSceneToCanvas(recCanvas, renderGraph, pageId)
    return recorder.finishRecordingAsPicture()
  } finally {
    renderer.supersampledOutput = drawnFor
    recorder.delete()
  }
}

function renderStripPixels(
  ck: CanvasKit,
  picture: SkPicture,
  width: number,
  renderScale: number,
  y: number,
  h: number,
  padTop: number,
  paddedH: number,
  documentSpace: ReturnType<typeof skColorSpace>,
  stripPixels: ReturnType<CanvasKit['Malloc']>,
  downsamplePixels: ReturnType<CanvasKit['Malloc']> | null,
  alphaType: AlphaType
): Uint8Array | null {
  const renderWidth = width * renderScale
  const renderPaddedH = paddedH * renderScale
  const stripSurface = ck.MakeRasterDirectSurface(
    {
      alphaType: ck.AlphaType.Premul,
      colorType: ck.ColorType.RGBA_8888,
      colorSpace: documentSpace,
      width: renderWidth,
      height: renderPaddedH
    },
    stripPixels,
    renderWidth * 4
  )
  if (!stripSurface) {
    throw new Error(`Could not allocate a ${renderWidth}×${renderPaddedH} export strip surface.`)
  }
  try {
    const stripCanvas = stripSurface.getCanvas()
    stripCanvas.clear(ck.TRANSPARENT)
    stripCanvas.translate(0, -(y - padTop) * renderScale)
    stripCanvas.drawPicture(picture)
    stripSurface.flush()

    if (renderScale === 1) {
      const raw = stripCanvas.readPixels(0, padTop, {
        alphaType,
        colorType: ck.ColorType.RGBA_8888,
        colorSpace: documentSpace,
        width,
        height: h
      })
      return raw instanceof Uint8Array ? raw : null
    }

    if (!downsamplePixels) return null
    const snapshot = stripSurface.makeImageSnapshot()
    const downSurface = ck.MakeRasterDirectSurface(
      {
        alphaType: ck.AlphaType.Premul,
        colorType: ck.ColorType.RGBA_8888,
        colorSpace: documentSpace,
        width,
        height: paddedH
      },
      downsamplePixels,
      width * 4
    )
    if (!downSurface) {
      snapshot.delete()
      throw new Error(`Could not allocate a ${width}×${paddedH} export downsample surface.`)
    }
    try {
      const downCanvas = downSurface.getCanvas()
      downCanvas.clear(ck.TRANSPARENT)
      downCanvas.drawImageRectOptions(
        snapshot,
        ck.LTRBRect(0, 0, renderWidth, renderPaddedH),
        ck.LTRBRect(0, 0, width, paddedH),
        ck.FilterMode.Linear,
        ck.MipmapMode.None,
        null
      )
      downSurface.flush()
      const raw = downCanvas.readPixels(0, padTop, {
        alphaType,
        colorType: ck.ColorType.RGBA_8888,
        colorSpace: documentSpace,
        width,
        height: h
      })
      return raw instanceof Uint8Array ? raw : null
    } finally {
      snapshot.delete()
      downSurface.delete()
    }
  } finally {
    stripSurface.delete()
  }
}

/** Puts a rendered strip into the output, the offscreen canvas or the CanvasKit pixels. */
function writeStrip(
  raw: Uint8Array,
  offscreen: ReturnType<typeof createOffscreenOutput>,
  fallbackPixels: ReturnType<CanvasKit['Malloc']> | null,
  width: number,
  h: number,
  y: number
): void {
  if (offscreen) {
    const clamped = new Uint8ClampedArray(width * h * 4)
    clamped.set(raw)
    offscreen.ctx.putImageData(new ImageData(clamped, width, h), 0, y)
  } else if (fallbackPixels) {
    fallbackPixels.toTypedArray().set(raw, y * width * 4)
  }
}

/** Encodes the assembled strips, off the main thread when the offscreen canvas holds them. */
async function encodeStrips(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  offscreen: ReturnType<typeof createOffscreenOutput>,
  fallbackPixels: ReturnType<CanvasKit['Malloc']> | null,
  documentSpace: ReturnType<typeof skColorSpace>,
  width: number,
  height: number,
  { format, quality }: { format: AsyncRenderOptions['format']; quality: number }
): Promise<Uint8Array<ArrayBuffer> | null> {
  if (offscreen) {
    const blob = await offscreen.canvas.convertToBlob({
      type: offscreenMimeType(format),
      ...(format === 'PNG' ? {} : { quality: quality / 100 })
    })
    return new Uint8Array(await blob.arrayBuffer())
  }

  if (!fallbackPixels) return null
  const outSurface = ck.MakeRasterDirectSurface(
    {
      alphaType: ck.AlphaType.Premul,
      colorType: ck.ColorType.RGBA_8888,
      colorSpace: documentSpace,
      width,
      height
    },
    fallbackPixels,
    width * 4
  )
  if (!outSurface) {
    throw new Error(`Could not allocate a ${width}×${height} export surface.`)
  }
  const image = outSurface.makeImageSnapshot()
  try {
    return encodeImage(ck, renderer, image, width, height, format, quality)
  } finally {
    image.delete()
    outSurface.delete()
  }
}

/**
 * Cooperative version of `renderNodesToImage` that yields to the event loop between horizontal
 * raster strips and encodes off the main thread via `OffscreenCanvas.convertToBlob` when available.
 */
export async function renderNodesToImageAsync(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  options: AsyncRenderOptions
): Promise<Uint8Array<ArrayBuffer> | null> {
  if (!nodeIds.every((nodeId) => findPageId(graph, nodeId) === pageId)) {
    throw new Error('Raster export selection must stay on a single page')
  }
  const yieldTurn = options.yieldTurn ?? yieldTask
  if (sliceRegion(graph, nodeIds) || options.trimTransparent) {
    await yieldTurn()
    return renderNodesToImage(ck, renderer, graph, pageId, nodeIds, options)
  }

  const sized = sizedSelection(graph, nodeIds, options.scale)
  if (!sized) return null
  const { extracted, extractedPageId, bounds, width, height } = sized

  const threshold = options.tileThresholdPixels ?? ASYNC_TILE_THRESHOLD_PIXELS
  if (width * height <= threshold) {
    await yieldTurn()
    return renderNodesToImage(ck, renderer, graph, pageId, nodeIds, options)
  }

  const quality = options.quality ?? (options.format === 'PNG' ? 100 : 90)
  const renderScale = exportRenderScale(width, height)
  const renderWidth = width * renderScale
  const renderHeight = height * renderScale
  const stripHeight = Math.max(1, Math.min(options.stripHeight ?? ASYNC_STRIP_HEIGHT, height))
  const documentSpace = skColorSpace(ck, extracted.graph.documentColorSpace)

  await yieldTurn()
  const picture = recordExportPicture(
    ck,
    renderer,
    extracted.graph,
    extractedPageId,
    renderWidth,
    renderHeight,
    renderScale,
    (canvas) => {
      canvas.clear(options.format === 'JPG' ? ck.WHITE : ck.TRANSPARENT)
      canvas.scale(options.scale, options.scale)
      canvas.translate(-bounds.minX, -bounds.minY)
    }
  )
  await yieldTurn()

  const maxPaddedH = Math.min(height, stripHeight + ASYNC_STRIP_BLEED * 2)
  const stripPixels = ck.Malloc(Uint8Array, renderWidth * maxPaddedH * renderScale * 4)
  const downsamplePixels = renderScale > 1 ? ck.Malloc(Uint8Array, width * maxPaddedH * 4) : null
  const offscreen = createOffscreenOutput(width, height, extracted.graph.documentColorSpace)
  const fallbackPixels = offscreen ? null : ck.Malloc(Uint8Array, width * height * 4)

  try {
    const alphaType = offscreen ? ck.AlphaType.Unpremul : ck.AlphaType.Premul
    for (let y = 0; y < height; y += stripHeight) {
      const h = Math.min(stripHeight, height - y)
      const padTop = Math.min(ASYNC_STRIP_BLEED, y)
      const padBottom = Math.min(ASYNC_STRIP_BLEED, height - (y + h))
      const paddedH = h + padTop + padBottom
      const raw = renderStripPixels(
        ck,
        picture,
        width,
        renderScale,
        y,
        h,
        padTop,
        paddedH,
        documentSpace,
        stripPixels,
        downsamplePixels,
        alphaType
      )
      if (!raw) return null
      writeStrip(raw, offscreen, fallbackPixels, width, h, y)
      await yieldTurn()
    }

    return await encodeStrips(
      ck,
      renderer,
      offscreen,
      fallbackPixels,
      documentSpace,
      width,
      height,
      {
        format: options.format,
        quality
      }
    )
  } finally {
    picture.delete()
    ck.Free(stripPixels)
    if (downsamplePixels) ck.Free(downsamplePixels)
    if (fallbackPixels) ck.Free(fallbackPixels)
  }
}
