import { afterAll, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer, type RenderedPlayScene } from '@pairdraw/core/canvas'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { SceneGraph } from '@pairdraw/scene-graph'

import { createPlayScenes } from '#core/prototype/scenes'
import type { PlaySession } from '#core/prototype/session'

const SIZE = 40

const ck = await initCanvasKit()
const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(SIZE, SIZE), 'surface'))
afterAll(() => renderer.destroy())

const RED = { r: 1, g: 0, b: 0, a: 1 }
const GREEN = { r: 0, g: 0.8, b: 0, a: 1 }

/** A frame holding a rectangle whose fill colour a variable gives it. */
function document() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('State')
  const color = graph.createVariable('fill', 'COLOR', collection.id, RED)
  const frame = graph.createNode('FRAME', page.id, {
    name: 'A',
    x: 0,
    y: 0,
    width: SIZE,
    height: SIZE
  })
  graph.createNode('RECTANGLE', frame.id, {
    width: SIZE,
    height: SIZE,
    fills: [{ type: 'SOLID', color: RED, opacity: 1, visible: true, blendMode: 'NORMAL' }],
    boundVariables: { 'fills/0/color': color.id }
  })
  return { graph, frame, color }
}

/** The frame's centre as the playing canvas draws it, reusing whatever the renderer cached. */
function centerPixel(
  graph: SceneGraph,
  frameId: string,
  playScenes?: ReadonlyMap<string, RenderedPlayScene>
): number[] {
  const viewport = renderer.worldViewport
  renderer.worldViewport = { x: -SIZE, y: -SIZE, w: 3 * SIZE, h: 3 * SIZE }
  try {
    const canvas = renderer.surface.getCanvas()
    canvas.clear(ck.TRANSPARENT)
    renderer.renderNode(canvas, graph, frameId, { playing: true, playScenes })
    renderer.surface.flush()
    const image = renderer.surface.makeImageSnapshot()
    try {
      const pixels = expectDefined(
        image.readPixels(SIZE / 2, SIZE / 2, {
          width: 1,
          height: 1,
          colorType: ck.ColorType.RGBA_8888,
          alphaType: ck.AlphaType.Unpremul,
          colorSpace: ck.ColorSpace.SRGB
        })
      )
      return Array.from(pixels.subarray(0, 4))
    } finally {
      image.delete()
    }
  } finally {
    renderer.worldViewport = viewport
  }
}

const session = (frameId: string): PlaySession => ({
  frameId,
  startFrameId: frameId,
  history: [],
  overlays: []
})

test('a variable action repaints a bound fill in the playing canvas', () => {
  const { graph, frame, color } = document()
  const before = centerPixel(graph, frame.id)
  expect(before[0]).toBeGreaterThan(150)

  const play = createPlayScenes(() => graph)
  const step = play.run(session(frame.id), {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE', variableId: color.id, value: { kind: 'color', value: GREEN } },
    transition: null
  })
  expect(step.repaint).toBe(true)

  const after = centerPixel(graph, frame.id, play.views)
  expect(after[0]).toBeLessThan(100)
  expect(after[1]).toBeGreaterThan(150)
})
