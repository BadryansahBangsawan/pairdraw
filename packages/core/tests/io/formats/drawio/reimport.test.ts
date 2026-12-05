import { describe, expect, test } from 'bun:test'

import { BUILTIN_IO_FORMATS, IORegistry } from '#core/io'

import { SceneGraph } from '@pairdraw/scene-graph'
import { createShapeWithText } from '@pairdraw/scene-graph/generated'

const io = new IORegistry(BUILTIN_IO_FORMATS)

async function roundTrip(graph: SceneGraph): Promise<SceneGraph> {
  const written = await io.writeDocument('drawio', graph)
  const text =
    typeof written.data === 'string' ? written.data : new TextDecoder().decode(written.data)
  const { graph: back } = await io.readDocument({
    name: 'roundtrip.drawio',
    data: new TextEncoder().encode(text)
  })
  return back
}

function topLayers(graph: SceneGraph) {
  return graph.getChildren(graph.getPages()[0].id)
}

describe('draw.io round trip keeps what Pairdraw wrote', () => {
  test('a group keeps its name', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const group = graph.createNode('GROUP', page.id, { name: 'Header', width: 100, height: 100 })
    graph.createNode('RECTANGLE', group.id, { name: 'Inside', width: 50, height: 50 })
    const [back] = topLayers(await roundTrip(graph))
    expect(back?.name).toBe('Header')
  })

  test('a FigJam shape keeps its layer name, not its label', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    createShapeWithText(
      graph,
      page.id,
      { name: 'Start node', width: 100, height: 50, shapeWithTextType: 'ELLIPSE' },
      { text: 'Begin' }
    )
    const [back] = topLayers(await roundTrip(graph))
    expect(back?.name).toBe('Start node')
  })

  test('an ellipse stays an ellipse with its name', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    graph.createNode('ELLIPSE', page.id, { name: 'Dot', width: 50, height: 50 })
    const [back] = topLayers(await roundTrip(graph))
    expect([back?.type, back?.name]).toEqual(['ELLIPSE', 'Dot'])
  })

  test('a half-transparent fill stays half transparent', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    graph.createNode('RECTANGLE', page.id, {
      name: 'Glass',
      width: 50,
      height: 50,
      fills: [
        {
          type: 'SOLID',
          color: { r: 1, g: 0, b: 0, a: 1 },
          opacity: 0.5,
          visible: true,
          blendMode: 'NORMAL'
        }
      ]
    })
    const [back] = topLayers(await roundTrip(graph))
    const fill = back?.fills[0]
    expect((fill?.opacity ?? 1) * (fill?.type === 'SOLID' ? fill.color.a : 1)).toBeCloseTo(0.5, 2)
  })

  test('a text layer keeps its repeated spaces', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    graph.createNode('TEXT', page.id, { name: 'Code', width: 200, height: 20, text: 'a   b' })
    const [back] = topLayers(await roundTrip(graph))
    expect(back?.text).toBe('a   b')
  })

  test('repeated spaces that cross a style run keep every space', async () => {
    for (const [text, start] of [
      ['a   b', 3],
      ['a  b', 2]
    ] as const) {
      const graph = new SceneGraph()
      const page = graph.getPages()[0]
      graph.createNode('TEXT', page.id, {
        name: 'Code',
        width: 200,
        height: 20,
        text,
        styleRuns: [{ start, length: text.length - start, style: { fontWeight: 700 } }]
      })
      const [back] = topLayers(await roundTrip(graph))
      expect(back?.text).toBe(text)
    }
  })
})
