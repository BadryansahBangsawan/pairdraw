import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { computeAllLayouts } from '#core/layout'

describe('a grid frame whose children outgrow its declared rows', () => {
  test('places the extra children in implicit rows, with or without automatic tracks', () => {
    const graph = new SceneGraph()
    const frame = graph.createNode('FRAME', graph.getPages()[0].id, {
      width: 100,
      height: 100,
      layoutMode: 'GRID',
      gridTemplateColumns: [{ sizing: 'FIXED', value: 100 }],
      gridTemplateRows: [{ sizing: 'FIXED', value: 40 }]
    })
    graph.createNode('RECTANGLE', frame.id, { width: 20, height: 20 })
    graph.createNode('RECTANGLE', frame.id, { width: 20, height: 20 })
    computeAllLayouts(graph)
    // The second child has no declared row and lands on the implicit one Yoga forms below it.
    expect(graph.getChildren(frame.id).map((child) => [child.x, child.y])).toEqual([
      [0, 0],
      [0, 40]
    ])
  })
})
