import { afterAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import { initCanvasKit, renderNodesToImage } from '@pairdraw/core/io/formats/raster'
import { SceneGraph, type Fill } from '@pairdraw/scene-graph'

const ck = await initCanvasKit()
const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(1, 1)))
afterAll(() => renderer.destroy())

function noiseFill(body: Partial<Fill>): Fill {
  return {
    type: 'NOISE',
    color: { r: 0.9, g: 0.1, b: 0.1, a: 1 },
    noiseType: 'DUOTONE',
    density: 0.5,
    noiseSize: { x: 4, y: 4 },
    opacity: 1,
    visible: true,
    blendMode: 'NORMAL',
    ...body
  }
}

async function render(fill: Fill) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const frame = graph.createNode('FRAME', page.id, { width: 64, height: 64 })
  graph.createNode('RECTANGLE', frame.id, { width: 64, height: 64, fills: [fill] })
  const png = expectDefined(
    await renderNodesToImage(ck, renderer, graph, page.id, [frame.id], {
      scale: 1,
      format: 'PNG',
      trimTransparent: false
    })
  )
  const image = expectDefined(ck.MakeImageFromEncoded(png))
  try {
    const pixels = expectDefined(
      image.readPixels(0, 0, {
        width: image.width(),
        height: image.height(),
        colorType: ck.ColorType.RGBA_8888,
        alphaType: ck.AlphaType.Unpremul,
        colorSpace: ck.ColorSpace.SRGB
      })
    )
    return Array.from(pixels)
  } finally {
    image.delete()
  }
}

describe('noise paints', () => {
  test('grains the shape instead of drawing one flat colour', async () => {
    const pixels = await render(noiseFill({}))
    const reds = new Set<string>()
    for (let i = 0; i < pixels.length; i += 4)
      reds.add(`${pixels[i]},${pixels[i + 1]},${pixels[i + 2]}`)

    expect(reds.size).toBeGreaterThan(1)
  })

  test('draws the same grain twice, since a paint carries no seed', async () => {
    expect(await render(noiseFill({}))).toEqual(await render(noiseFill({})))
  })

  test('draws a custom paint as its own colour', async () => {
    const pixels = await render(
      noiseFill({ type: 'CUSTOM', color: { r: 0.2, g: 0.4, b: 0.6, a: 1 } })
    )
    const first = [pixels[0], pixels[1], pixels[2]]
    for (let i = 4; i < pixels.length; i += 4) {
      expect([pixels[i], pixels[i + 1], pixels[i + 2]]).toEqual(first)
    }
  })

  test('grains a monotone fill, the type a paint carries by default', async () => {
    const pixels = await render(noiseFill({ noiseType: 'MONOTONE' }))
    const colours = new Set<string>()
    for (let i = 0; i < pixels.length; i += 4)
      colours.add(`${pixels[i]},${pixels[i + 1]},${pixels[i + 2]}`)
    expect(colours.size).toBeGreaterThan(1)
  })

  test("scales the grain by the fill's opacity", async () => {
    const pixels = await render(noiseFill({ noiseType: 'MONOTONE', opacity: 0.25 }))
    let maxAlpha = 0
    for (let i = 3; i < pixels.length; i += 4) maxAlpha = Math.max(maxAlpha, pixels[i])
    expect(maxAlpha).toBeLessThan(100)
  })
})
