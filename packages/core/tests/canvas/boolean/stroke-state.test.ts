import { afterAll, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import {
  comparePNGs,
  createCanvasKitRasterCodec,
  initCanvasKit,
  renderNodesToImage
} from '@pairdraw/core/io/formats/raster'
import { SceneGraph } from '@pairdraw/scene-graph'

const ck = await initCanvasKit()
const rasterCodec = createCanvasKitRasterCodec(ck)
// One renderer across renders: the bug is paint state a previous node leaves behind.
const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(1, 1)))
afterAll(() => renderer.destroy())

const red = { type: 'SOLID' as const, color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
const black = {
  type: 'SOLID' as const,
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 1,
  visible: true
}

interface Scene {
  graph: SceneGraph
  page: string
  frameId: string
}

/** A frame holding a stroked SUBTRACT boolean ring, drawn on its own. */
function booleanScene(): Scene {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
  const ring = graph.createNode('BOOLEAN_OPERATION', frame.id, {
    booleanOperation: 'SUBTRACT',
    fills: [red],
    strokes: [{ ...black, weight: 16, align: 'CENTER' }]
  })
  graph.createNode('RECTANGLE', ring.id, {
    x: 40,
    y: 40,
    width: 120,
    height: 120,
    fills: [red]
  })
  graph.createNode('RECTANGLE', ring.id, {
    x: 75,
    y: 75,
    width: 50,
    height: 50,
    fills: [red]
  })
  return { graph, page, frameId: frame.id }
}

/** A frame holding a rectangle stroked with a round join. */
function roundJoinScene(): Scene {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
  graph.createNode('RECTANGLE', frame.id, {
    x: 50,
    y: 50,
    width: 100,
    height: 100,
    fills: [],
    strokes: [{ ...black, weight: 10, align: 'CENTER', join: 'ROUND' }]
  })
  return { graph, page, frameId: frame.id }
}

function render(scene: Scene): Uint8Array {
  return expectDefined(
    renderNodesToImage(ck, renderer, scene.graph, scene.page, [scene.frameId], {
      scale: 1,
      format: 'PNG',
      trimTransparent: false
    }),
    'canvas PNG'
  )
}

test('a boolean keeps its own stroke join whatever was painted before', () => {
  const first = render(booleanScene())
  render(roundJoinScene())
  const again = render(booleanScene())
  const comparison = expectDefined(comparePNGs(rasterCodec, first, again))
  expect(comparison.changedPixels).toBe(0)
})
