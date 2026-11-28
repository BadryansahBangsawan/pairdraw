import { describe, expect, test } from 'bun:test'

import { sceneNodeToKiwi } from '#fig/node-change/index'

import { SceneGraph } from '@pairdraw/scene-graph'

/** A grid frame carrying the archive's raw fields, with its tracks edited. */
function gridFrame(rawNodeFields: Record<string, unknown>) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const node = graph.createNode('FRAME', page.id, {
    width: 200,
    height: 100,
    layoutMode: 'GRID',
    gridTemplateColumns: [
      { sizing: 'FIXED', value: 40 },
      { sizing: 'FR', value: 1 }
    ],
    gridTemplateRows: [{ sizing: 'AUTO', value: 0 }]
  })
  graph.updateNode(node.id, {
    source: {
      ...node.source,
      id: '1:2',
      editedFields: ['gridTemplateColumns'],
      fig: { ...node.source.fig, rawNodeFields }
    }
  })
  const created = graph.getNode(node.id)
  if (!created) throw new Error('grid frame vanished')
  return { graph, node: created }
}

describe('a grid frame that keeps its tracks in the archive', () => {
  test('writes the archive auto tracks back instead of NONE', () => {
    const { graph, node } = gridFrame({
      gridAutoTracks: 'ROWS',
      // Child alignment the model now writes too; the archive's own value must not be lost.
      gridChildVerticalAlign: 2
    })
    const [record] = sceneNodeToKiwi(node, { sessionID: 1, localID: 1 }, 0, { value: 2 }, graph, [])
    expect(record?.gridAutoTracks).toBe('ROWS')
    expect(
      (record as { gridChildVerticalAlign?: number } | undefined)?.gridChildVerticalAlign
    ).toBe(2)
  })

  test('writes NONE for a frame the archive gave no auto tracks', () => {
    const { graph, node } = gridFrame({})
    const [record] = sceneNodeToKiwi(node, { sessionID: 1, localID: 1 }, 0, { value: 2 }, graph, [])
    expect(record?.gridAutoTracks).toBe('NONE')
  })
})

describe('a grid child with no alignment', () => {
  test('adds no alignment fields to the record', () => {
    const graph = new SceneGraph()
    const frame = graph.createNode('FRAME', graph.getPages()[0].id, {
      width: 200,
      height: 100,
      layoutMode: 'GRID',
      gridTemplateColumns: [{ sizing: 'FIXED', value: 100 }],
      gridTemplateRows: [{ sizing: 'FIXED', value: 100 }]
    })
    const child = graph.createNode('RECTANGLE', frame.id, { width: 20, height: 20 })
    const [record] = sceneNodeToKiwi(
      child,
      { sessionID: 1, localID: 1 },
      0,
      { value: 2 },
      graph,
      []
    )
    expect(record).not.toHaveProperty('gridChildHorizontalAlign')
    expect(record).not.toHaveProperty('gridChildVerticalAlign')
  })
})
