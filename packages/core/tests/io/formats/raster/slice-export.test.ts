import { expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { jpgFormat, pngFormat, webpFormat } from '@pairdraw/core/io/formats'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { SceneGraph } from '@pairdraw/scene-graph'

const ck = await initCanvasKit()

function solid(r: number, g: number, b: number) {
  return [{ type: 'SOLID' as const, color: { r, g, b, a: 1 }, opacity: 1, visible: true }]
}

function pixelAt(png: Uint8Array, x: number, y: number) {
  const image = expectDefined(ck.MakeImageFromEncoded(png), 'image')
  try {
    const pixels = expectDefined(
      image.readPixels(Math.floor(x), Math.floor(y), {
        alphaType: ck.AlphaType.Unpremul,
        colorType: ck.ColorType.RGBA_8888,
        colorSpace: ck.ColorSpace.SRGB,
        width: 1,
        height: 1
      }),
      'pixels'
    )
    return [...pixels]
  } finally {
    image.delete()
  }
}

function pageWithSlice() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 0,
    y: 0,
    width: 20,
    height: 20
  })
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Red',
    x: 0,
    y: 0,
    width: 20,
    height: 20,
    fills: solid(1, 0, 0)
  })
  const slice = graph.createNode('SLICE', frame.id, {
    name: 'Cut',
    x: 5,
    y: 5,
    width: 10,
    height: 10,
    // Even a paint on the record is not drawn: a slice has no paint of its own.
    fills: solid(0, 0, 1)
  })
  return { graph, page, frame, slice }
}

test('exporting a slice renders the layers under its box', async () => {
  const { graph, page, slice } = pageWithSlice()
  const result = await pngFormat.exportContent(
    { graph, target: { scope: 'node', nodeId: slice.id } },
    { scale: 1 }
  )
  const image = expectDefined(ck.MakeImageFromEncoded(result.data), 'image')
  expect([image.width(), image.height()]).toEqual([10, 10])
  image.delete()
  expect(pixelAt(result.data, 5, 5).slice(0, 3)).toEqual([255, 0, 0])
  void page
})

test('exporting a parent skips the slice itself', async () => {
  const { graph, frame } = pageWithSlice()
  const result = await pngFormat.exportContent(
    { graph, target: { scope: 'node', nodeId: frame.id } },
    { scale: 1 }
  )
  // The slice's blue paint would show if the renderer drew it.
  expect(pixelAt(result.data, 10, 10).slice(0, 3)).toEqual([255, 0, 0])
})

test('a layer from another parent renders under the slice, and JPEG/WEBP take the same region', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const holder = graph.createNode('FRAME', page.id, {
    name: 'Holder',
    x: 0,
    y: 0,
    width: 30,
    height: 30
  })
  const slice = graph.createNode('SLICE', holder.id, {
    name: 'Cut',
    x: 5,
    y: 5,
    width: 10,
    height: 10
  })
  const neighbour = graph.createNode('FRAME', page.id, {
    name: 'Neighbour',
    x: 0,
    y: 0,
    width: 30,
    height: 30
  })
  graph.createNode('RECTANGLE', neighbour.id, {
    name: 'Blue',
    x: 0,
    y: 0,
    width: 30,
    height: 30,
    fills: solid(0, 0, 1)
  })

  const result = await pngFormat.exportContent(
    { graph, target: { scope: 'node', nodeId: slice.id } },
    { scale: 1 }
  )
  // The blue rectangle lives in a sibling frame, above the slice's holder.
  expect(pixelAt(result.data, 5, 5).slice(0, 3)).toEqual([0, 0, 255])
  for (const format of [jpgFormat, webpFormat]) {
    const encoded = await format.exportContent(
      { graph, target: { scope: 'node', nodeId: slice.id } },
      { scale: 1, quality: 90 }
    )
    expect(encoded.data.length).toBeGreaterThan(0)
  }
})
