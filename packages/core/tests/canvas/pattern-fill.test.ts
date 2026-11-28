import { afterAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { SceneGraph, type Fill } from '@pairdraw/scene-graph'

const SIZE = 40

const ck = await initCanvasKit()
const surfaces: SkiaRenderer[] = []
afterAll(() => {
  for (const renderer of surfaces) renderer.destroy()
})

function patternFill(sourceNodeId: string, alignment: 'START' | 'END'): Fill {
  return {
    type: 'PATTERN',
    sourceNodeId,
    scale: 1,
    patternSpacing: { x: 0.5, y: 0.5 },
    patternTileType: 'RECTANGULAR',
    horizontalAlignment: alignment,
    verticalAlignment: alignment,
    color: { r: 0, g: 0, b: 0, a: 1 },
    opacity: 1,
    visible: true
  }
}

/** The target with a solid source (8 x 8 unless given), drawn into a 40 x 40 tile of 12 px. */
function render(
  alignment: 'START' | 'END' | 'CENTER',
  sourceSize: { width: number; height: number } = { width: 8, height: 8 }
): (x: number, y: number) => number[] {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const source = graph.createNode('RECTANGLE', page.id, {
    name: 'Pattern source',
    width: sourceSize.width,
    height: sourceSize.height,
    visible: false,
    fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
  })
  graph.createNode('RECTANGLE', page.id, {
    name: 'Pattern target',
    width: SIZE,
    height: SIZE,
    fills: [patternFill(source.id, alignment === 'CENTER' ? 'START' : alignment) as Fill]
  })
  const fill = graph.getChildren(page.id)[1].fills[0] as Fill
  if (alignment === 'CENTER') {
    fill.horizontalAlignment = 'CENTER'
    fill.verticalAlignment = 'CENTER'
  }
  // A fresh renderer per scene: one keeps pictures keyed by node id, and both scenes use the ids a
  // new graph hands out.
  const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(SIZE, SIZE), 'surface'))
  surfaces.push(renderer)
  renderer.pageId = page.id
  const canvas = renderer.surface.getCanvas()
  canvas.clear(ck.TRANSPARENT)
  renderer.renderSceneToCanvas(canvas, graph, page.id)
  renderer.surface.flush()
  const image = renderer.surface.makeImageSnapshot()
  return (x, y) => {
    const pixels = expectDefined(
      image.readPixels(x, y, {
        width: 1,
        height: 1,
        colorType: ck.ColorType.RGBA_8888,
        alphaType: ck.AlphaType.Unpremul,
        colorSpace: ck.ColorSpace.SRGB
      }),
      'pixels'
    )
    return Array.from(pixels.subarray(0, 4))
  }
}

describe('a pattern fill on the canvas', () => {
  test('starts the tile grid at the layer origin for START', () => {
    const pixel = render('START')
    expect(pixel(0, 0)).toEqual([255, 0, 0, 255])
    // The 8 px source ends at 8 and the 4 px gap it shares with the next tile follows.
    expect(pixel(9, 9)[3]).toBe(0)
    expect(pixel(13, 13)).toEqual([255, 0, 0, 255])
  })

  test('puts END on the same phase as START, since a tile is the repeat period', () => {
    const start = render('START')
    const end = render('END')
    for (let y = 0; y < SIZE; y += 3) {
      for (let x = 0; x < SIZE; x += 3) expect(end(x, y)).toEqual(start(x, y))
    }
  })

  test('falls back to the fill colour for a source with no size', () => {
    const pixel = render('START', { width: 0, height: 8 })
    // The same result as a missing source: the pattern paint falls back to its solid colour.
    expect(pixel(SIZE / 2, SIZE / 2)).toEqual([0, 0, 0, 255])
  })

  test('pulls the grid back half a tile for CENTER', () => {
    const pixel = render('CENTER')
    // The source spans -6..2, so (0, 0) is inside it and (3, 3) already in the gap.
    expect(pixel(0, 0)).toEqual([255, 0, 0, 255])
    expect(pixel(3, 3)[3]).toBe(0)
    expect(pixel(6, 6)).toEqual([255, 0, 0, 255])
  })
})
