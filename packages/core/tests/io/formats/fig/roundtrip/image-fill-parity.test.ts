import { describe, expect, setDefaultTimeout, test } from 'bun:test'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { parseFigBuffer } from '@pairdraw/fig'
import { SceneGraph, type Fill } from '@pairdraw/scene-graph'
import { computeImageHash } from '@pairdraw/scene-graph/images'

setDefaultTimeout(60_000)

const PHOTO = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10, 3, 1, 4])
const HASH = computeImageHash(PHOTO)

function image(body: Partial<Fill>): Fill {
  return {
    type: 'IMAGE',
    color: { r: 0, g: 0, b: 0, a: 1 },
    imageHash: HASH,
    opacity: 1,
    visible: true,
    blendMode: 'NORMAL',
    ...body
  } as Fill
}

function document() {
  const graph = new SceneGraph()
  graph.images.set(HASH, PHOTO)
  const page = graph.getPages()[0]
  const frame = graph.createNode('FRAME', page.id, { width: 300, height: 80 })
  const add = (name: string, fill: Fill) => graph.createNode('RECTANGLE', frame.id, { name, width: 80, height: 50, fills: [fill] })
  add('filled', image({ imageScaleMode: 'FILL', imageRotation: 90 }))
  add('tiled', image({ imageScaleMode: 'TILE', scale: 0.5, imageRotation: 90 }))
  add(
    'cropped',
    image({
      imageScaleMode: 'CROP',
      imageTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.5 }
    })
  )
  return graph
}

describe('image fill placement through the archive', () => {
  test('reads back the placement Figma understands', async () => {
    const graph = document()
    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(new Uint8Array(bytes))
    const fills = Object.fromEntries(
      [...reopened.nodes.values()]
        .filter((node) => node.name === 'filled' || node.name === 'tiled' || node.name === 'cropped')
        .map((node) => [node.name, node.fills[0]])
    )

    expect(fills.filled).toMatchObject({ imageScaleMode: 'FILL', imageRotation: 90 })
    expect(fills.tiled).toMatchObject({ imageScaleMode: 'TILE', scale: 0.5, imageRotation: 90 })
    expect(fills.cropped).toMatchObject({ imageScaleMode: 'CROP' })
    expect(fills.cropped.imageTransform).toEqual({
      m00: 0.5,
      m01: 0,
      m02: 0.25,
      m10: 0,
      m11: 0.5,
      m12: 0.5
    })
  })

  test('writes the crop transform, and no transform Figma would ignore', async () => {
    const graph = document()
    const bytes = await exportFigFile(graph)
    const { nodeChanges } = parseFigBuffer(bytes.slice().buffer as ArrayBuffer)
    const paintOf = (name: string) =>
      nodeChanges.find((record) => record.name === name)?.fillPaints?.[0] as
        | { imageScaleMode?: string; transform?: unknown; rotation?: number; scale?: number }
        | undefined

    expect(paintOf('cropped')?.imageScaleMode).toBe('STRETCH')
    expect(paintOf('cropped')?.transform).toBeDefined()
    expect(paintOf('cropped')?.rotation).toBeUndefined()
    expect(paintOf('filled')?.imageScaleMode).toBe('FILL')
    expect(paintOf('filled')?.transform).toBeUndefined()
    expect(paintOf('filled')?.rotation).toBe(90)
    expect(paintOf('tiled')?.imageScaleMode).toBe('TILE')
    expect(paintOf('tiled')?.transform).toBeUndefined()
    expect(paintOf('tiled')?.scale).toBe(0.5)
  })
})
