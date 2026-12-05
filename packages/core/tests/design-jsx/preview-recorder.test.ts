import { afterEach, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { createJSXPreviewRecorder, stageJSXPreview } from '@pairdraw/core/design-jsx'
import { computeContentBounds, initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { createStreamingJSXParser } from '@pairdraw/design-jsx'
import { SceneGraph } from '@pairdraw/scene-graph'

const cleanups: (() => void)[] = []

afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup()
})

/** A preview of `jsx` staged on its own new document. */
async function staged(jsx: string) {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const tree = expectDefined(createStreamingJSXParser().append(jsx).tree, 'tree')
  return expectDefined(await stageJSXPreview(graph, tree, {}, pageId), 'staged preview')
}

async function recorder() {
  const ck = await initCanvasKit()
  const created = createJSXPreviewRecorder(ck)
  cleanups.push(() => created.destroy())
  return created
}

function width(picture: { cullRect(): Float32Array }): number {
  const [left, , right] = picture.cullRect()
  return right - left
}

describe('JSX preview recorder', () => {
  test('records each preview at its own size while reusing one renderer', async () => {
    const record = await recorder()
    const signal = new AbortController().signal
    const short = await staged('<Text size={16}>Hi</Text>')
    const long = await staged('<Text size={16}>A much longer line of preview text</Text>')

    const first = expectDefined(await record.record(short, signal), 'short picture')
    const second = expectDefined(await record.record(long, signal), 'long picture')
    const again = expectDefined(await record.record(short, signal), 'short picture again')
    try {
      expect(width(second)).toBeGreaterThan(width(first) * 4)
      expect(width(again)).toBeCloseTo(width(first))
    } finally {
      for (const picture of [first, second, again]) picture.delete()
    }
  })

  test('records nothing once destroyed', async () => {
    const record = await recorder()
    record.destroy()
    const preview = await staged('<Frame w={40} h={40} bg="#FF0000" />')
    expect(await record.record(preview, new AbortController().signal)).toBeNull()
  })

  test('recordNode draws a nested layer at its parent rotation and flip inside world bounds', async () => {
    const ck = await initCanvasKit()
    const record = await recorder()
    const signal = new AbortController().signal

    for (const turn of [{ rotation: 90 }, { flipX: true }, { rotation: 90, flipX: true }]) {
      const graph = new SceneGraph()
      const pageId = graph.getPages()[0].id
      const frame = graph.createNode('FRAME', pageId, {
        x: 100,
        y: 100,
        width: 200,
        height: 100,
        fills: [],
        ...turn
      })
      const child = graph.createNode('RECTANGLE', frame.id, {
        x: 10,
        y: 20,
        width: 60,
        height: 30,
        fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
      })
      const bounds = expectDefined(computeContentBounds(graph, [child.id]), 'child bounds')
      const picture = expectDefined(
        await record.recordNode(graph, child.id, bounds, signal),
        'node picture'
      )

      const w = Math.ceil(bounds.maxX - bounds.minX)
      const h = Math.ceil(bounds.maxY - bounds.minY)
      const surface = expectDefined(ck.MakeSurface(w, h), 'surface')
      try {
        const canvas = surface.getCanvas()
        canvas.clear(ck.TRANSPARENT)
        canvas.translate(-bounds.minX, -bounds.minY)
        canvas.drawPicture(picture)
        surface.flush()
        const image = surface.makeImageSnapshot()
        const pixels = expectDefined(
          image.readPixels(0, 0, {
            alphaType: ck.AlphaType.Unpremul,
            colorType: ck.ColorType.RGBA_8888,
            colorSpace: ck.ColorSpace.SRGB,
            width: w,
            height: h
          }),
          'pixels'
        )
        image.delete()
        let redPixels = 0
        for (let i = 0; i < pixels.length; i += 4) {
          if ((pixels[i] ?? 0) > 200 && (pixels[i + 3] ?? 0) > 200) redPixels++
        }
        expect(redPixels).toBe(60 * 30)
      } finally {
        picture.delete()
        surface.delete()
      }
    }
  })
})
