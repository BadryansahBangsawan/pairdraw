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
  return { graph, node: graph.getNode(node.id)! }
}

describe('a grid frame that keeps its tracks in the archive', () => {
  test('writes the archive auto tracks back instead of NONE', () => {
    const { graph, node } = gridFrame({
      gridAutoTracks: 'ROW',
      // A child alignment the model does not carry: writing the tracks must not drop it either.
      gridChildVerticalAlign: 2
    })
    const [record] = sceneNodeToKiwi(node, { sessionID: 1, localID: 1 }, 0, { value: 2 }, graph, [])
    expect(record?.gridAutoTracks).toBe('ROW')
    expect((record as { gridChildVerticalAlign?: number } | undefined)?.gridChildVerticalAlign).toBe(2)
  })

  test('writes NONE for a frame the archive gave no auto tracks', () => {
    const { graph, node } = gridFrame({})
    const [record] = sceneNodeToKiwi(node, { sessionID: 1, localID: 1 }, 0, { value: 2 }, graph, [])
    expect(record?.gridAutoTracks).toBe('NONE')
  })
})
