import type { Canvas, SkPicture } from 'canvaskit-wasm'

import type { SceneGraph } from '@pairdraw/scene-graph'

import type { RenderOverlays, SkiaRenderer } from '#core/canvas/renderer'

/** Borrowed picture. The publisher owns disposal, including removal from every renderer. */
export interface TransientCanvasPreview {
  graph: SceneGraph
  pageId: string
  /** The settled preview; absent while every element enters for the first time. */
  picture?: SkPicture
  /** Substitute a whole page child, including its proposed descendant layout. */
  replaceId?: string
  /** Insert before this page-child index, or append when omitted. */
  insertIndex?: number
  /** New elements fading in over the picture, with how far their entrance has come (0 to 1). */
  entrance?: { pictures: SkPicture[]; progress: number }
  /** How opaque the whole preview is while a finished call hands off to the committed nodes. */
  fade?: number
}

function activePreviews(r: SkiaRenderer, graph: SceneGraph): TransientCanvasPreview[] {
  return [...r.transientPreviews.values()].filter(
    (preview) => preview.graph === graph && preview.pageId === r.pageId
  )
}

export function hasTransientPreviews(r: SkiaRenderer, graph: SceneGraph): boolean {
  return activePreviews(r, graph).length > 0
}

/** One preview picture, with new elements easing up 4 screen pixels while they fade in. */
function drawPreview(r: SkiaRenderer, canvas: Canvas, preview: TransientCanvasPreview): void {
  const fade = preview.fade ?? 1
  if (fade <= 0) return
  try {
    if (preview.picture) {
      r.auxFill.setAlphaf(fade)
      canvas.saveLayer(r.auxFill)
      canvas.drawPicture(preview.picture)
      canvas.restore()
    }
    const entrance = preview.entrance
    if (!entrance || entrance.progress <= 0) return
    r.auxFill.setAlphaf(fade * entrance.progress)
    canvas.save()
    canvas.translate(0, ((1 - entrance.progress) * 4) / (r.zoom || 1))
    canvas.saveLayer(r.auxFill)
    for (const picture of entrance.pictures) canvas.drawPicture(picture)
    canvas.restore()
    canvas.restore()
  } finally {
    r.auxFill.setAlphaf(1)
  }
}

/** Draw at the normal scene z-order, not over the top of unchanged originals. Never used for export. */
export function renderPageWithPreviews(
  r: SkiaRenderer,
  canvas: Canvas,
  graph: SceneGraph,
  overlays: RenderOverlays
): boolean {
  const previews = activePreviews(r, graph)
  if (previews.length === 0) return false
  const children = graph.getNode(r.pageId ?? graph.rootId)?.childIds ?? []
  const replacements = new Map<string, TransientCanvasPreview>()
  const insertions = new Map<number, TransientCanvasPreview[]>()
  for (const preview of previews) {
    if (preview.replaceId) {
      replacements.set(preview.replaceId, preview)
    } else {
      const index = Math.min(preview.insertIndex ?? children.length, children.length)
      const atIndex = insertions.get(index) ?? []
      atIndex.push(preview)
      insertions.set(index, atIndex)
    }
  }
  for (let index = 0; index <= children.length; index++) {
    for (const preview of insertions.get(index) ?? []) drawPreview(r, canvas, preview)
    const id = children[index]
    if (!id) continue
    const replacement = replacements.get(id)
    if (replacement) {
      // A fading replacement uncovers the committed node it replaced, so no frame is blank.
      if (replacement.fade !== undefined && replacement.fade < 1)
        r.renderNode(canvas, graph, id, overlays)
      drawPreview(r, canvas, replacement)
    } else r.renderNode(canvas, graph, id, overlays)
  }
  return true
}
