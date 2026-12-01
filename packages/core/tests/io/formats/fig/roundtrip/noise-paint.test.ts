import { describe, expect, setDefaultTimeout, test } from 'bun:test'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { parseFigBuffer } from '@pairdraw/fig'
import { SceneGraph, type Fill } from '@pairdraw/scene-graph'

setDefaultTimeout(60_000)

function paint(body: Partial<Fill>): Fill {
  return {
    type: 'NOISE',
    color: { r: 0, g: 0, b: 0, a: 1 },
    opacity: 1,
    visible: true,
    blendMode: 'NORMAL',
    ...body
  } as Fill
}

function document() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const frame = graph.createNode('FRAME', page.id, { width: 200, height: 120 })
  const add = (name: string, fill: Fill) =>
    graph.createNode('RECTANGLE', frame.id, { name, width: 80, height: 50, fills: [fill] })
  add('noise', paint({ noiseType: 'DUOTONE', density: 0.35, noiseSize: { x: 1.5, y: 2 } }))
  add(
    'custom',
    paint({ type: 'CUSTOM', customEffectId: '12:34', color: { r: 0.2, g: 0.4, b: 0.6, a: 1 } })
  )
  return graph
}

describe('noise and custom paints through the archive', () => {
  test('keeps a noise paint’s type and parameters', async () => {
    const bytes = await exportFigFile(document())
    const reopened = await parseFigFile(bytes.slice().buffer as ArrayBuffer)
    const nodes = [...reopened.nodes.values()]
    const noise = nodes.find((node) => node.name === 'noise')?.fills[0]

    expect(noise?.type).toBe('NOISE')
    expect(noise?.noiseType).toBe('DUOTONE')
    // A paint stores its density as a float, so it comes back at float32 precision.
    expect(noise?.density).toBeCloseTo(0.35, 5)
    expect(noise?.noiseSize).toEqual({ x: 1.5, y: 2 })
  })

  test('writes the noise parameters where Figma reads them', async () => {
    const bytes = await exportFigFile(document())
    const { nodeChanges } = parseFigBuffer(bytes.slice().buffer as ArrayBuffer)
    const paintOf = (name: string) =>
      nodeChanges.find((record) => record.name === name)?.fillPaints?.[0] as
        | {
            type?: string
            noiseType?: string
            density?: number
            noiseSize?: unknown
            customEffectId?: unknown
          }
        | undefined

    expect(paintOf('noise')?.noiseType).toBe('DUOTONE')
    expect(paintOf('noise')?.density).toBeCloseTo(0.35, 5)
    expect(paintOf('noise')?.noiseSize).toEqual({ x: 1.5, y: 2 })
  })

  test('keeps a custom paint’s type and effect id', async () => {
    const bytes = await exportFigFile(document())
    const reopened = await parseFigFile(bytes.slice().buffer as ArrayBuffer)
    const custom = [...reopened.nodes.values()].find((node) => node.name === 'custom')?.fills[0]

    expect(custom?.type).toBe('CUSTOM')
    expect(custom?.customEffectId).toBe('12:34')
  })
})
