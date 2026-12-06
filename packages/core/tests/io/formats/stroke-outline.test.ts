import { expect, test } from 'bun:test'

import type { CanvasKit } from 'canvaskit-wasm'

import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { SceneGraph } from '@pairdraw/scene-graph'

import { needsStrokeOutlines, strokeOutlineResolver } from '#core/io/formats/stroke-outline'

const ck = await initCanvasKit()

test('a transient offscreen renderer failure does not stay cached', async () => {
  const original = ck.MakeSurface
  let surfaces = 0
  ck.MakeSurface = (...args: Parameters<CanvasKit['MakeSurface']>) => {
    surfaces++
    return surfaces === 1 ? null : original(...args)
  }
  try {
    await expect(strokeOutlineResolver(ck)).rejects.toThrow('Failed to create CanvasKit surface')
    // The failed load is not a verdict on the CanvasKit: the next export tries again.
    const resolve = await strokeOutlineResolver(ck)
    expect(typeof resolve).toBe('function')
  } finally {
    ck.MakeSurface = original
  }
})

test('only the exported nodes decide whether a stroke outline is needed', () => {
  const graph = new SceneGraph()
  const plainPage = graph.getPages()[0]
  const maskedPage = graph.addPage('Masked')
  if (!plainPage) throw new Error('expected a page')

  const plainFrame = graph.createNode('FRAME', plainPage.id, { width: 100, height: 100 })
  graph.createNode('RECTANGLE', plainFrame.id, { width: 50, height: 50 })

  const maskedFrame = graph.createNode('FRAME', maskedPage.id, { width: 100, height: 100 })
  graph.createNode('ELLIPSE', maskedFrame.id, {
    width: 50,
    height: 50,
    isMask: true,
    maskType: 'VECTOR',
    strokes: [
      {
        type: 'SOLID',
        color: { r: 0, g: 0, b: 0, a: 1 },
        weight: 4,
        opacity: 1,
        visible: true,
        align: 'CENTER'
      }
    ]
  })

  expect(needsStrokeOutlines(graph, [plainFrame.id])).toBe(false)
  expect(needsStrokeOutlines(graph, [maskedFrame.id])).toBe(true)
})
