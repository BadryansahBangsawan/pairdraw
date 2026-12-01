import { expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import { jpgFormat, pngFormat, webpFormat } from '@pairdraw/core/io/formats'
import {
  headlessRenderNodes,
  initCanvasKit,
  renderNodesToImage
} from '@pairdraw/core/io/formats/raster'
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

async function exportBytes(
  format: typeof pngFormat | typeof jpgFormat | typeof webpFormat,
  graph: SceneGraph,
  nodeId: string,
  options: { scale: number; quality?: number }
): Promise<Uint8Array> {
  const result = expectDefined(
    await format.exportContent?.({ graph, target: { scope: 'node', nodeId } }, options),
    'export'
  )
  if (!(result.data instanceof Uint8Array)) throw new Error('expected bytes')
  return result.data
}

test('exporting a slice renders the layers under its box', async () => {
  const { graph, page, slice } = pageWithSlice()
  const bytes = await exportBytes(pngFormat, graph, slice.id, { scale: 1 })
  const image = expectDefined(ck.MakeImageFromEncoded(bytes), 'image')
  expect([image.width(), image.height()]).toEqual([10, 10])
  image.delete()
  expect(pixelAt(bytes, 5, 5).slice(0, 3)).toEqual([255, 0, 0])
  void page
})

test('exporting a parent skips the slice itself', async () => {
  const { graph, frame } = pageWithSlice()
  const bytes = await exportBytes(pngFormat, graph, frame.id, { scale: 1 })
  // The slice's blue paint would show if the renderer drew it.
  expect(pixelAt(bytes, 10, 10).slice(0, 3)).toEqual([255, 0, 0])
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

  const bytes = await exportBytes(pngFormat, graph, slice.id, { scale: 1 })
  // The blue rectangle lives in a sibling frame, above the slice's holder.
  expect(pixelAt(bytes, 5, 5).slice(0, 3)).toEqual([0, 0, 255])
  for (const format of [jpgFormat, webpFormat]) {
    const encoded = expectDefined(
      await format.exportContent?.(
        { graph, target: { scope: 'node', nodeId: slice.id } },
        { scale: 1, quality: 90 }
      ),
      'encoded slice'
    )
    if (!(encoded.data instanceof Uint8Array)) throw new Error('expected bytes')
    if (format === jpgFormat) {
      expect(Array.from(encoded.data.slice(0, 3))).toEqual([0xff, 0xd8, 0xff])
    } else {
      expect(Array.from(encoded.data.slice(0, 4))).toEqual([0x52, 0x49, 0x46, 0x46])
      expect(new TextDecoder().decode(encoded.data.slice(8, 12))).toBe('WEBP')
    }
    const [r, g, b] = pixelAt(encoded.data, 5, 5)
    expect(r).toBeLessThan(15)
    expect(g).toBeLessThan(15)
    expect(b).toBeGreaterThan(240)
  }
})

test('overhanging child slice does not expand parent export bounds', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 0,
    y: 0,
    width: 40,
    height: 40,
    fills: solid(1, 0, 0)
  })
  graph.createNode('SLICE', frame.id, { name: 'Cut', x: -20, y: 0, width: 100, height: 40 })
  const result = expectDefined(
    await pngFormat.exportContent?.(
      { graph, target: { scope: 'node', nodeId: frame.id } },
      { scale: 1 }
    ),
    'frame png'
  )
  if (!(result.data instanceof Uint8Array)) throw new Error('expected bytes')
  const image = expectDefined(ck.MakeImageFromEncoded(result.data), 'image')
  try {
    expect([image.width(), image.height()]).toEqual([40, 40])
  } finally {
    image.delete()
  }
})

test('headlessRenderNodes and renderNodesToImage render a single slice region and enforce size limits', async () => {
  const { graph, page, slice } = pageWithSlice()
  const headless = expectDefined(
    await headlessRenderNodes(graph, page.id, [slice.id], { scale: 1, format: 'PNG' }, ck),
    'headless png'
  )
  expect(pixelAt(headless, 5, 5)).toEqual([255, 0, 0, 255])

  const surface = expectDefined(ck.MakeSurface(1, 1), 'surface')
  const renderer = new SkiaRenderer(ck, surface)
  try {
    await renderer.prepareForExport(graph, page.id, page.childIds)
    const live = expectDefined(
      renderNodesToImage(ck, renderer, graph, page.id, [slice.id], { scale: 1, format: 'PNG' }),
      'live png'
    )
    expect(pixelAt(live, 5, 5)).toEqual([255, 0, 0, 255])
  } finally {
    renderer.destroy()
  }

  await expect(exportBytes(pngFormat, graph, slice.id, { scale: 5000 })).rejects.toThrow(
    /Export is too large/i
  )
})

test('slice export leaves empty PNG pixels transparent and empty JPG pixels white', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const slice = graph.createNode('SLICE', page.id, {
    name: 'Empty',
    x: 0,
    y: 0,
    width: 10,
    height: 10
  })

  const png = await exportBytes(pngFormat, graph, slice.id, { scale: 1 })
  expect(pixelAt(png, 5, 5)).toEqual([0, 0, 0, 0])

  const jpg = await exportBytes(jpgFormat, graph, slice.id, { scale: 1, quality: 90 })
  expect(pixelAt(jpg, 5, 5)).toEqual([255, 255, 255, 255])
})
