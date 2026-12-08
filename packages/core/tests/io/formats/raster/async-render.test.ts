import { describe, expect, test } from 'bun:test'

import {
  comparePNGs,
  createCanvasKitRasterCodec,
  initCanvasKit,
  renderNodesToImage,
  renderNodesToImageAsync
} from '@pairdraw/core/io/formats/raster'
import { SceneGraph } from '@pairdraw/scene-graph'

import { SkiaRenderer } from '#core/canvas'

async function makeRenderer() {
  const ck = await initCanvasKit()
  const surface = ck.MakeSurface(1, 1)
  if (!surface) throw new Error('Failed to create CanvasKit surface')
  const renderer = new SkiaRenderer(ck, surface)
  await renderer.loadFonts()
  return { ck, surface, renderer }
}

describe('cooperative async raster export', () => {
  test('yields between horizontal strips and matches synchronous renderNodesToImage pixels', async () => {
    const { ck, renderer } = await makeRenderer()
    try {
      const graph = new SceneGraph()
      const pageId = graph.getPages()[0].id
      const frame = graph.createNode('FRAME', pageId, {
        name: 'TallCard',
        x: 0,
        y: 0,
        width: 200,
        height: 400,
        fills: [
          { type: 'SOLID', visible: true, opacity: 1, color: { r: 0.95, g: 0.96, b: 0.98, a: 1 } }
        ]
      })
      // A rectangle with a drop shadow spanning across the y = 128 strip boundary.
      graph.createNode('RECTANGLE', frame.id, {
        name: 'Bridge',
        x: 20,
        y: 96,
        width: 160,
        height: 80,
        cornerRadius: 12,
        fills: [
          { type: 'SOLID', visible: true, opacity: 1, color: { r: 0.2, g: 0.45, b: 0.9, a: 1 } }
        ],
        effects: [
          {
            type: 'DROP_SHADOW',
            visible: true,
            radius: 12,
            offset: { x: 0, y: 6 },
            spread: 0,
            color: { r: 0, g: 0, b: 0, a: 0.25 }
          }
        ]
      })
      graph.createNode('ELLIPSE', frame.id, {
        name: 'Badge',
        x: 40,
        y: 260,
        width: 120,
        height: 100,
        fills: [
          { type: 'SOLID', visible: true, opacity: 1, color: { r: 0.9, g: 0.25, b: 0.3, a: 1 } }
        ]
      })

      const syncPng = renderNodesToImage(ck, renderer, graph, pageId, [frame.id], {
        scale: 1,
        format: 'PNG'
      })
      expect(syncPng).not.toBeNull()

      let yields = 0
      const asyncPng = await renderNodesToImageAsync(ck, renderer, graph, pageId, [frame.id], {
        scale: 1,
        format: 'PNG',
        tileThresholdPixels: 1,
        stripHeight: 128,
        yieldTurn: () => {
          yields += 1
          return Promise.resolve()
        }
      })
      expect(asyncPng).not.toBeNull()
      // 400px tall / 128px strip = 4 strips + pre-record/post-record yields.
      expect(yields).toBeGreaterThanOrEqual(4)

      if (syncPng && asyncPng) {
        const diff = comparePNGs(createCanvasKitRasterCodec(ck), syncPng, asyncPng)
        expect(diff).not.toBeNull()
        expect(diff?.changedPixels).toBe(0)
      }
    } finally {
      renderer.destroy()
    }
  })
})
