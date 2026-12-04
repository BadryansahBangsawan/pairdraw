import { describe, expect, test } from 'bun:test'

import type { Canvas, Paint, SkPicture } from 'canvaskit-wasm'

import type { SceneGraph } from '@pairdraw/scene-graph'

import type { SkiaRenderer } from '#core/canvas/renderer'
import {
  renderPageWithPreviews,
  type TransientCanvasPreview
} from '#core/canvas/renderer/transient-previews'

/** A single widening cast, the pattern package tests use instead of `as unknown as`. */
function asDouble<T>(double: object): T {
  return double as T
}

/** A renderer that records the order in which previews and committed nodes reach the canvas. */
function renderer(drawn: string[]) {
  const graph = asDouble<SceneGraph>({
    getNode: (id: string) =>
      id === 'page' ? { id, type: 'CANVAS', childIds: ['frame'] } : { id, type: 'FRAME' }
  })
  const canvas = asDouble<Canvas>({
    drawPicture: () => drawn.push('preview'),
    saveLayer: () => undefined,
    save: () => undefined,
    restore: () => undefined,
    translate: () => undefined
  })
  const paint = asDouble<Paint>({ setAlphaf: () => undefined })
  const r = asDouble<SkiaRenderer>({
    pageId: 'page',
    zoom: 1,
    panX: 0,
    panY: 0,
    auxFill: paint,
    transientPreviews: new Map<string, TransientCanvasPreview>(),
    renderNode: () => drawn.push('node:frame')
  })
  return { graph, canvas, r, preview: (fade?: number): TransientCanvasPreview => ({
    graph,
    pageId: 'page',
    picture: asDouble<SkPicture>({}),
    replaceId: 'frame',
    fade
  }) }
}

describe('a replacement preview handing off', () => {
  test('draws the committed node under the fading preview, so no frame is blank', () => {
    const drawn: string[] = []
    const { graph, canvas, r, preview } = renderer(drawn)
    r.transientPreviews.set('call', preview(0.4))

    expect(renderPageWithPreviews(r, canvas, graph, {})).toBe(true)
    expect(drawn).toEqual(['node:frame', 'preview'])
  })

  test('an opaque replacement hides the committed node, and an insertion draws alone', () => {
    const opaque: string[] = []
    const first = renderer(opaque)
    first.r.transientPreviews.set('call', first.preview(1))
    renderPageWithPreviews(first.r, first.canvas, first.graph, {})
    expect(opaque).toEqual(['preview'])

    const inserted: string[] = []
    const second = renderer(inserted)
    second.r.transientPreviews.set('call', {
      graph: second.graph,
      pageId: 'page',
      picture: asDouble<SkPicture>({}),
      insertIndex: 1
    })
    renderPageWithPreviews(second.r, second.canvas, second.graph, {})
    // The committed frame, then the preview appended after it.
    expect(inserted).toEqual(['node:frame', 'preview'])
  })
})
