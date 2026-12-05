import type { Canvas, SkPicture } from 'canvaskit-wasm'

import type { SceneGraph } from '@pairdraw/scene-graph'
import { getParentWorldMatrix, isTranslationOnly } from '@pairdraw/scene-graph/coordinate'
import type { VisualBounds } from '@pairdraw/scene-graph/geometry'

import type { SkiaRenderer } from '#core/canvas/renderer'

/** Run `draw` with the renderer's culling viewport set to world-space `bounds`. */
export function withWorldViewport<T>(r: SkiaRenderer, bounds: VisualBounds, draw: () => T): T {
  const previous = r.worldViewport
  r.worldViewport = {
    x: bounds.minX,
    y: bounds.minY,
    w: bounds.maxX - bounds.minX,
    h: bounds.maxY - bounds.minY
  }
  try {
    return draw()
  } finally {
    r.worldViewport = previous
  }
}

/** Record one node, its children included, into a picture of world-space `bounds`. */
export function recordNodePicture(
  r: SkiaRenderer,
  graph: SceneGraph,
  nodeId: string,
  bounds: VisualBounds,
  signal?: AbortSignal
): SkPicture {
  return recordWorldPicture(r, bounds, (canvas) => {
    signal?.throwIfAborted()
    const parentId = graph.getNode(nodeId)?.parentId
    const parent = parentId ? graph.getNode(parentId) : undefined
    const parentMatrix = getParentWorldMatrix(parent, graph)
    const parentAbs = parent ? graph.getAbsolutePosition(parent.id) : { x: 0, y: 0 }
    canvas.save()
    try {
      canvas.concat(parentMatrix)
      r.renderNode(
        canvas,
        graph,
        nodeId,
        {},
        parentAbs.x,
        parentAbs.y,
        !isTranslationOnly(parentMatrix)
      )
    } finally {
      canvas.restore()
    }
  })
}

/** Record `draw` into a picture of world-space `bounds`. The caller owns the picture. */
export function recordWorldPicture(
  r: SkiaRenderer,
  bounds: VisualBounds,
  draw: (canvas: Canvas) => void
): SkPicture {
  const recorder = new r.ck.PictureRecorder()
  try {
    const canvas = recorder.beginRecording(
      r.ck.LTRBRect(bounds.minX, bounds.minY, bounds.maxX, bounds.maxY)
    )
    withWorldViewport(r, bounds, () => draw(canvas))
    return recorder.finishRecordingAsPicture()
  } finally {
    recorder.delete()
  }
}
