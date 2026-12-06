import type { CanvasKit } from 'canvaskit-wasm'

import type { SceneGraph } from '@pairdraw/scene-graph'

import type { SkiaRenderer } from '#core/canvas/renderer'
import { withPDFTextLayout } from '#core/io/formats/pdf/prepare'
import { sliceRegion } from '#core/io/formats/raster'
import { bakeAdjustedImages, hasAdjustedImagePaints } from '#core/io/formats/raster/adjusted-images'
import type { StrokeOutlineResolver } from '#core/io/formats/stroke-outline'
import { renderNodesToSVG, type SVGExportOptions } from '#core/io/formats/svg/export'
import { resolveFontReadiness } from '#core/text/prepare'

/**
 * Layers as SVG with their text set as the canvas sets it: the fonts it draws with loaded, each
 * line on the baseline the canvas gives it, and wrapped paragraphs kept wrapped, as PDF export
 * sets them. An image paint with adjustments is baked to the PNG the raster pipeline draws, so
 * the pattern embeds the adjusted pixels.
 */
export async function renderNodesToLaidOutSVG(
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  options: SVGExportOptions = {},
  canvasKit?: CanvasKit,
  renderer?: SkiaRenderer
): Promise<string | null> {
  const prepareIds = sliceRegion(graph, nodeIds) ? (graph.getNode(pageId)?.childIds ?? []) : nodeIds
  await resolveFontReadiness(graph, prepareIds)
  const baked = hasAdjustedImagePaints(graph, prepareIds)
    ? await bakeAdjustedImages(graph, prepareIds, canvasKit, renderer)
    : graph
  const strokeOutline =
    options.strokeOutline ?? (await strokeOutlineFor(baked, prepareIds, canvasKit, renderer))
  return withPDFTextLayout(async (textLayout) =>
    renderNodesToSVG(baked, pageId, nodeIds, { textLayout, ...options, strokeOutline })
  )
}

/**
 * A mask's stroke band resolver, loaded only for an export that has a stroked vector mask, so a
 * plain export does not carry the offscreen renderer.
 */
async function strokeOutlineFor(
  graph: SceneGraph,
  nodeIds: readonly string[],
  canvasKit?: CanvasKit,
  renderer?: SkiaRenderer
): Promise<StrokeOutlineResolver | undefined> {
  const { needsStrokeOutlines, strokeOutlineResolver } =
    await import('#core/io/formats/stroke-outline')
  return needsStrokeOutlines(graph, nodeIds)
    ? strokeOutlineResolver(canvasKit, renderer)
    : undefined
}
