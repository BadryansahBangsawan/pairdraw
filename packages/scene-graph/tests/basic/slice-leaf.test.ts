import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

test('a slice takes no children through create, move, or a second parent', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const slice = graph.createNode('SLICE', page.id, { name: 'Cut', width: 10, height: 10 })
  const rect = graph.createNode('RECTANGLE', page.id, { name: 'R', width: 10, height: 10 })
  expect(() => graph.createNode('RECTANGLE', slice.id, { name: 'Child' })).toThrow(
    /Cannot add a layer to a slice/
  )
  expect(() => graph.reparentNode(rect.id, slice.id)).toThrow(/Cannot add a layer to a slice/)
  expect(graph.getChildren(slice.id)).toEqual([])
})
