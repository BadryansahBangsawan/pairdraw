import { afterAll, beforeAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import type { CanvasKit } from 'canvaskit-wasm'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import { initCanvasKit, renderNodesToImage } from '@pairdraw/core/io/formats/raster'
import { SceneGraph, type Fill } from '@pairdraw/scene-graph'

type Point = readonly [x: number, y: number]

function box(left: number, top: number, right: number, bottom: number): Point[] {
  return [
    [left, top],
    [right, top],
    [right, bottom],
    [left, bottom]
  ]
}

function contoursBlob(contours: Point[][]): Uint8Array {
  const commands = contours.flatMap((points) => [
    ...points.map(([x, y], index) => [index === 0 ? 1 : 2, x, y]),
    [0, 0, 0]
  ])
  const blob = new Uint8Array(commands.reduce((length, [command]) => length + (command ? 9 : 1), 0))
  const view = new DataView(blob.buffer)
  let offset = 0
  for (const [command, x, y] of commands) {
    blob[offset++] = command
    if (command) {
      view.setFloat32(offset, x, true)
      view.setFloat32(offset + 4, y, true)
      offset += 8
    }
  }
  return blob
}

function noiseFill(color: Fill['color'], body: Partial<Fill> = {}): Fill {
  return {
    type: 'NOISE',
    color,
    noiseType: 'MONOTONE',
    density: 0.5,
    noiseSize: { x: 4, y: 4 },
    opacity: 1,
    visible: true,
    blendMode: 'NORMAL',
    ...body
  }
}

const SIZE = 64

let ck: CanvasKit
let renderer: SkiaRenderer

beforeAll(async () => {
  ck = await initCanvasKit()
  renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(1, 1)))
  await renderer.loadFonts()
})

afterAll(() => renderer.destroy())

async function pixelsOf(graph: SceneGraph, frameId: string, pageId: string) {
  await renderer.prepareForExport(graph, pageId, [frameId])
  const png = expectDefined(
    await renderNodesToImage(ck, renderer, graph, pageId, [frameId], {
      scale: 1,
      format: 'PNG',
      trimTransparent: false
    })
  )
  const image = expectDefined(ck.MakeImageFromEncoded(png))
  try {
    return expectDefined(
      image.readPixels(0, 0, {
        width: image.width(),
        height: image.height(),
        colorType: ck.ColorType.RGBA_8888,
        alphaType: ck.AlphaType.Unpremul,
        colorSpace: ck.ColorSpace.SRGB
      })
    )
  } finally {
    image.delete()
  }
}

function textGraph(fill: Fill) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, { width: SIZE, height: SIZE, fills: [] })
  graph.createNode('TEXT', frame.id, {
    text: 'A',
    fontFamily: 'Inter',
    fontSize: 48,
    width: SIZE,
    height: SIZE,
    fills: [fill]
  })
  return { graph, page, frame }
}

function vectorGraph() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, { width: SIZE, height: SIZE, fills: [] })
  graph.createNode('VECTOR', frame.id, {
    width: SIZE,
    height: SIZE,
    fills: [],
    fillGeometry: [
      {
        windingRule: 'NONZERO',
        commandsBlob: contoursBlob([box(0, 0, 32, SIZE)]),
        fills: [noiseFill({ r: 1, g: 0, b: 0, a: 1 })]
      },
      {
        windingRule: 'NONZERO',
        commandsBlob: contoursBlob([box(32, 0, SIZE, SIZE)]),
        fills: [noiseFill({ r: 0, g: 0, b: 1, a: 1 })]
      }
    ]
  })
  return { graph, page, frame }
}

describe('noise paint fallbacks', () => {
  test('grains the colour a bound variable holds', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const collection = graph.createCollection('Brand')
    const brand = graph.createVariable('brand', 'COLOR', collection.id, { r: 0, g: 0, b: 1, a: 1 })
    const frame = graph.createNode('FRAME', page, { width: SIZE, height: SIZE, fills: [] })
    const node = graph.createNode('RECTANGLE', frame.id, {
      width: SIZE,
      height: SIZE,
      fills: [noiseFill({ r: 1, g: 0, b: 0, a: 1 })],
      boundVariables: { 'fills/0/color': brand.id }
    })
    const pixels = await pixelsOf(graph, frame.id, page)
    let red = 0
    let blue = 0
    for (let index = 0; index < pixels.length; index += 4) {
      if (pixels[index + 3] === 0) continue
      red += pixels[index]
      blue += pixels[index + 2]
    }
    expect(blue).toBeGreaterThan(red)
    expect(node.boundVariables['fills/0/color']).toBe(brand.id)
  })

  test('a noise text draws only its glyphs, like a solid text', async () => {
    const noise = textGraph(noiseFill({ r: 1, g: 0, b: 0, a: 1 }))
    const noisePixels = await pixelsOf(noise.graph, noise.frame.id, noise.page)
    const solid = textGraph({
      type: 'SOLID',
      color: { r: 1, g: 0, b: 0, a: 1 },
      opacity: 1,
      visible: true
    })
    const solidPixels = await pixelsOf(solid.graph, solid.frame.id, solid.page)
    const drawn = (pixels: ArrayLike<number>) => {
      let count = 0
      for (let index = 3; index < pixels.length; index += 4) if (pixels[index] > 10) count++
      return count
    }
    expect(drawn(noisePixels)).toBe(drawn(solidPixels))
  })

  test('a multi-style vector clips each path grain to its own path', async () => {
    const { graph, page, frame } = vectorGraph()
    const pixels = await pixelsOf(graph, frame.id, page)
    let redLeft = 0
    let blueLeft = 0
    let blueRight = 0
    for (let y = 0; y < SIZE; y++) {
      for (let x = 0; x < SIZE; x++) {
        const at = (y * SIZE + x) * 4
        if (x < 28) {
          redLeft += pixels[at]
          blueLeft += pixels[at + 2]
        } else if (x >= 36) blueRight += pixels[at + 2]
      }
    }
    // The first path draws its red grain, and the second path's blue grain stays off it.
    expect(redLeft).toBeGreaterThan(0)
    expect(blueLeft).toBe(0)
    expect(blueRight).toBeGreaterThan(0)
  })
})
