import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { computeLayout } from '#core/layout'

test('a slice takes no part in auto layout', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Row',
    width: 200,
    height: 100,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 10
  })
  const slice = graph.createNode('SLICE', frame.id, { name: 'Cut', width: 40, height: 40 })
  const rect = graph.createNode('RECTANGLE', frame.id, { name: 'R', width: 30, height: 30 })
  computeLayout(graph, frame.id)
  expect(graph.getNode(rect.id)?.x).toBe(0)
  expect(graph.getNode(slice.id)?.x).toBe(0)
})
